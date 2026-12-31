use super::*;

impl Operator {
    pub(crate) fn poll(&mut self, cx: &mut Context<Self>) {
        let mut changed = self.poll_library(cx)
            | self.poll_images()
            | self.take_next_logo()
            | self.poll_preflight()
            | self.poll_settings(cx)
            | self.poll_schedule_files()
            | self.poll_song_import()
            | self.poll_bundles()
            | self.poll_presentation()
            | self.poll_media_backend()
            | self.poll_scripture(cx)
            | self.poll_assistant(cx);
        changed |= self.poll_autosave(cx);
        changed |= self.poll_schedule_check();
        changed |= self.poll_videos(cx);
        changed |= self.poll_media_items();
        changed |= self.poll_cues();
        if let Some(output) = &mut self.output {
            changed |= output.poll(Instant::now());
            if let Status::Connected { extent, .. } = output.status()
                && self.output_extent != Some(extent)
            {
                self.output_extent = Some(extent);
                // Same session, new surface: rebuild the newest request, with
                // a video that was perhaps only refused for the old one.
                self.video.without_film = None;
                self.video.refused_film = None;
                self.refresh_live_request();
                changed = true;
            }
        }
        changed |= self.retry_without_film();
        self.prefetch_backgrounds();
        changed |= self.sync_show(Instant::now());
        changed |= self.poll_playlist(Instant::now());
        changed |= self.poll_item_edit(cx);
        changed |= self.poll_stage();
        changed |= self.poll_alerts();
        changed |= self.poll_waits(Instant::now());
        if changed {
            cx.notify();
        }
    }

    /// Test hook: pretend the settled surface extent changed, so the next
    /// `poll` takes the surface-refresh path.
    #[cfg(test)]
    pub(crate) fn resurface(&mut self) {
        self.output_extent = None;
    }

    pub(crate) fn poll_images(&mut self) -> bool {
        let mut changed = false;
        let mut retry = false;
        // Two replies are buffered at most; bound the loop anyway.
        for _ in 0..4 {
            let Some(reply) = self.image_worker.as_ref().and_then(images::Worker::poll) else {
                break;
            };
            changed = true;
            match reply {
                Err(error) => {
                    self.image_worker = None;
                    if matches!(self.media_files.importing, Some(MediaFile::Image(_))) {
                        let message = error.message();
                        self.import_ended(Err((message.clone(), message)), Vec::new());
                    } else {
                        self.media_message = Some(error.message());
                    }
                    // Waiting cues now substitute black instead.
                    self.background_job = None;
                    retry = true;
                    break;
                }
                Ok(images::Reply::Background(key, fitted)) => {
                    if self.background_job.as_ref() == Some(&key) {
                        self.background_job = None;
                    }
                    if key.2.width == images::TILE.width {
                        self.store_thumbnail(key, fitted);
                    } else {
                        self.backgrounds.insert(key, fitted);
                        retry = true;
                    }
                }
                Ok(images::Reply::Images(Ok(listed))) => {
                    // The folder changed: a missing image may be back.
                    self.backgrounds.forget_substitutes();
                    self.forget_pictures();
                    if self
                        .selected_image
                        .as_ref()
                        .is_some_and(|s| !listed.iter().any(|l| l.name == *s))
                    {
                        self.selected_image = None;
                    }
                    self.images = listed;
                    self.list_media();
                }
                Ok(images::Reply::Images(Err(error))) => {
                    self.media_message =
                        Some(t!(Msg::ImagesUnavailable, error = error.to_string()));
                }
                Ok(images::Reply::Imported(Ok(imported))) => {
                    let notes = assets::import_notes(&imported);
                    let message = t!(Msg::ImportedImage, name = imported.name);
                    self.selected_image = Some(imported.name);
                    self.import_ended(Ok(message), notes);
                }
                Ok(images::Reply::Imported(Err(error))) => {
                    let reason = error.message();
                    let message = if error == images::Error::Cancelled {
                        reason.clone()
                    } else {
                        t!(Msg::ImportFailed, error = reason)
                    };
                    self.import_ended(Err((reason, message)), Vec::new());
                }
                Ok(images::Reply::Deleted(name, result)) => {
                    let result = result.map_err(|e| e.message());
                    self.media_deleted(&MediaFile::Image(name), result);
                }
                Ok(images::Reply::Logo(Ok(logo))) => self.logo_landed(logo),
                // The previous logo, if any, stays in use.
                Ok(images::Reply::Logo(Err(error))) => {
                    self.logo_failed();
                    self.logo_error = Some(t!(Msg::LogoUnavailable, error = error.to_string()));
                }
            }
        }
        if retry {
            self.retry_deferred();
        }
        changed
    }

    /// Prepares the logo for the current surface off the UI thread and hands
    /// it to the supervisor. Returns true when visible state changed.
    pub(crate) fn sync_logo(&mut self, now: Instant) -> bool {
        let (Some(output), Some(logo)) = (&mut self.output, &self.logo) else {
            return false;
        };
        let Status::Connected { extent, caps } = output.status() else {
            return false;
        };
        let version = images::logo_version(logo.resource.version, extent);
        let mut changed = false;
        if self.logo_requested != Some(version) {
            if self.logo_preparer.as_ref().is_none_or(|(c, _)| *c != caps) {
                match Preparer::new(caps) {
                    Ok(preparer) => self.logo_preparer = Some((caps, preparer)),
                    Err(_) => {
                        self.logo_requested = Some(version);
                        self.logo_error = Some(t!(Msg::LogoPrepFailed).into());
                        return true;
                    }
                }
            }
            let (_, preparer) = self.logo_preparer.as_mut().expect("created above");
            match preparer.request(images::logo_spec(logo, extent), now, LOGO_TIMEOUT) {
                Ok(_) => self.logo_requested = Some(version),
                // Retried on the next poll.
                Err(PrepareError::Busy) => {}
                Err(error) => {
                    self.logo_requested = Some(version);
                    self.logo_error = Some(t!(Msg::LogoUnavailable, error = error.to_string()));
                    changed = true;
                }
            }
        }
        if let Some((_, preparer)) = &mut self.logo_preparer
            && let Some(event) = preparer.poll(now)
        {
            changed = true;
            match event {
                PreparationEvent::Ready { cue, .. } if cue.version() == version => {
                    // A refusal means the surface changed; the next poll re-requests.
                    if output.set_logo(cue, now).is_ok() {
                        self.logo_sent = Some(version);
                        self.logo_error = None;
                    }
                }
                PreparationEvent::Ready { .. } => {}
                PreparationEvent::Failed { error, .. } => {
                    self.logo_error = Some(t!(Msg::LogoUnavailable, error = error.to_string()));
                }
            }
        }
        changed
    }

    pub(crate) fn sync_show(&mut self, now: Instant) -> bool {
        let changed = self.sync_logo(now);
        self.views.settle(self.output.as_ref());
        // The double-clicked request lifts its mask only on the successful
        // Applied receipt carrying its own submission id. A rejection keeps
        // the mask over the retained scene and the intent dies; an older
        // confirmation of the same slide never counts.
        if let Some(submission) = self.unmask.armed() {
            let Some(output) = &self.output else {
                return changed;
            };
            if self.unmask.settle(output.submission(submission)) {
                self.masks.live_double_click();
            }
        }
        let layer = self.wire_layer();
        let Some(output) = &mut self.output else {
            return changed;
        };
        if self.sent_mask != Some(layer) && output.set_mask(layer, now).is_ok() {
            self.sent_mask = Some(layer);
            return true;
        }
        changed
    }

    pub(crate) fn poll_library(&mut self, cx: &mut Context<Self>) -> bool {
        if self.worker.is_none() {
            return false;
        }
        let mut changed = false;
        let mut live_now = false;
        let mut resolve_now = false;
        let mut opened_songs = None;
        let mut to_write = None;
        let mut to_open = None;
        let mut scanned = None;
        let mut rescan = false;
        let mut deleted_at = None;
        let mut import_reply = None;
        let mut media_reply = None;
        if let Some(reply) = self.worker.as_mut().and_then(Worker::poll) {
            changed = true;
            if matches!((&self.request, &reply), (Some(Request::Song(_)), Ok(_)))
                && std::mem::take(&mut self.song_load_failed)
            {
                self.library_error = None;
            }
            match (self.request.take(), reply) {
                (Some(Request::Open), Ok(Reply::Opened)) => self.catalog_stale = true,
                (Some(Request::Catalog), Ok(Reply::Catalog(catalog))) => {
                    self.follow_selected(&catalog);
                    self.catalog = catalog;
                    self.collections.catalog_changed(&self.catalog);
                    self.library_error = None;
                    rescan = std::mem::take(&mut self.view.scan_wanted);
                }
                (Some(Request::Search), Ok(Reply::Search(results))) => {
                    // Same as `search_results`; `worker` still borrows self.
                    changed = self.search.apply(
                        results,
                        self.selected_entry.is_some(),
                        &mut self.selected_song,
                    );
                }
                (Some(Request::Search), Err(storage::Error::Canceled)) => {}
                (Some(Request::DeleteSong(version, title)), Ok(Reply::Deleted)) => {
                    let shown = self.songs().iter().position(|(v, _)| *v == version);
                    if self.selected_song == Some(version) && self.selected_entry.is_none() {
                        // Preview keeps the slides it already prepared
                        // (provisional); the selection moves to a neighbour.
                        self.selected_song = None;
                        deleted_at = shown;
                    }
                    self.catalog.retain(|(v, _)| *v != version);
                    self.search.forget(version);
                    self.collections.forget(version);
                    self.song_message =
                        Some((t!(Msg::DeletedSong, title = shown_title(&title)), false));
                    self.catalog_stale = true;
                }
                (Some(Request::DeleteSong(_, title)), Err(error)) => {
                    let title = shown_title(&title);
                    self.song_message = Some((
                        match error {
                            storage::Error::Conflict => t!(Msg::DeleteConflict, title = title),
                            error => t!(
                                Msg::DeleteStorageFailed,
                                title = title,
                                error = format!("{error:?}")
                            ),
                        },
                        true,
                    ));
                    self.catalog_stale = true;
                }
                (Some(Request::Song(version)), Ok(Reply::ThemedSong(song, wish)))
                    if self.selected_song == Some(version) =>
                {
                    // The song under its theme (M1-08): an entry's snapshot,
                    // else the library theme.
                    let item = self.themed_item(version, &song, wish);
                    // The same item with other words or another look keeps its place.
                    let before = self
                        .preview
                        .as_ref()
                        .filter(|shown| {
                            let same = shown.version.id == item.version.id && !shown.foreign;
                            shown.entry == item.entry && (shown.entry.is_some() || same)
                        })
                        .map(|shown| shown.slides.len());
                    let chosen = self.item_slides.choice(&item, self.preview_slide);
                    if before != Some(item.slides.len()) {
                        // The slide chosen for a waiting Go Live may be another
                        // one now, and nobody chose that.
                        let moved = before.is_some() && self.preview_slide > 0;
                        if moved && chosen.is_none() && self.waits_to_go_live() {
                            self.refuse_changed_slide();
                        }
                        self.preview_slide = 0;
                    }
                    if before.is_none() {
                        self.views.other_item();
                    }
                    match chosen {
                        Some(Some(slide)) => {
                            self.preview_slide = slide;
                            self.keep_chosen_slide();
                        }
                        Some(None) if self.waits_to_go_live() => self.refuse_changed_slide(),
                        _ => {}
                    }
                    self.preview = Some(item);
                    self.name_preview();
                    if self.live_on_load == Some(version) && self.selected_entry.is_none() {
                        self.live_on_load = None;
                        live_now = true;
                    }
                    if self.live_entry_on_load.is_some()
                        && self.live_entry_on_load == self.selected_entry
                    {
                        self.live_entry_on_load = None;
                        live_now = true;
                    }
                    // The item's faces resolve off the UI thread before any
                    // of its slides can go live (M1-05g2b).
                    resolve_now = true;
                }
                (Some(Request::Themes(job)), Ok(Reply::Themes(set))) => {
                    self.themes_replied(job, Ok(set));
                }
                (Some(Request::Themes(job)), Ok(Reply::ThemeGone(set))) => {
                    self.theme_gone(job, set);
                }
                (Some(Request::Themes(job)), Err(error)) => self.themes_replied(job, Err(error)),
                (Some(Request::Collections(job)), reply) => {
                    deleted_at = self.collections_replied(job, reply);
                }
                (Some(Request::AlertTemplates(job)), reply) => self.templates_replied(job, reply),
                (Some(Request::MediaBook(job)), reply) => self.media_book_replied(job, reply, cx),
                (Some(Request::Playlist(job)), reply) => self.playlist_replied(job, reply, cx),
                (Some(Request::SaveSchedule(job)), Ok(Reply::ThemedSongs(songs))) => {
                    to_write = Some((job, songs));
                }
                (Some(Request::ImportSchedule(path, own, to)), Ok(Reply::Imported(items))) => {
                    to_open = Some((path, items, own, to));
                }
                (Some(Request::BlankItem), Ok(Reply::Imported(songs))) => {
                    self.blank_stored(songs);
                }
                (Some(Request::RecoveryCheck(document)), Ok(Reply::Songs(songs))) => {
                    // A schedule replaced since the restore has its own check.
                    if document == self.schedule.document() {
                        let verses = self.schedule.entries().iter();
                        let verses = verses.filter(|entry| entry.scripture.is_some());
                        let looks = verses.filter_map(|e| {
                            schedule_files::looks_to_check(&e.title, e.theme.as_ref())
                        });
                        opened_songs = Some(songs.into_iter().chain(looks).collect());
                    }
                }
                (Some(Request::UpdateScan { pairs, versions }), Ok(Reply::Songs(songs))) => {
                    scanned = Some((pairs, versions, songs));
                }
                (
                    Some(
                        Request::SaveSchedule(_)
                        | Request::ImportSchedule(..)
                        | Request::BlankItem
                        | Request::UpdateScan { .. }
                        | Request::RecoveryCheck(_),
                    ),
                    Err(error),
                ) => {
                    self.schedule_message =
                        Some(t!(Msg::ScheduleStorageFailed, error = format!("{error:?}")));
                }
                (Some(Request::SongImport(job)), reply) => import_reply = Some((job, reply)),
                (Some(Request::Presentations), Ok(Reply::Catalog(list))) => {
                    self.follow_selected(&list);
                    self.presentations.set_list(list);
                    rescan = std::mem::take(&mut self.view.scan_wanted);
                }
                (Some(Request::SavePresentation), reply) => self.presentation_saved(reply),
                (Some(Request::ScheduleCheck(why, document)), reply) => {
                    self.schedule_checked(why, document, reply, cx);
                }
                (Some(Request::TakeOver), reply) => self.taken_over(reply, cx),
                (Some(Request::ResetSongs), Ok(Reply::Reset(reset))) => self.songs_reset(reset),
                (Some(Request::ResetSongs), Err(error)) => {
                    self.utility_done(Msg::BarResetSongs, Err(error));
                }
                (Some(Request::RebuildSearch), reply) => {
                    let done = reply.map(|reply| match reply {
                        Reply::SearchIndex(sela::search::IndexState::Rebuilt { songs }) => {
                            t!(Msg::SearchRebuilt, count = songs)
                        }
                        _ => String::new(),
                    });
                    self.catalog_stale = true;
                    self.utility_done(Msg::BarRebuildSearch, done);
                }
                (Some(Request::ItemSlides(id, version)), reply) => {
                    self.item_slides_replied(id, version, reply);
                }
                (Some(Request::MediaItem(file)), Ok(Reply::Imported(songs))) => {
                    media_reply = Some((file, Ok(songs)));
                }
                (Some(Request::MediaItem(file)), Err(error)) => {
                    media_reply = Some((file, Err(error)));
                }
                (Some(Request::MediaUsers(file)), Ok(Reply::MediaUsers(users))) => {
                    self.media_files.answered(&file, Ok(users));
                }
                (Some(Request::MediaUsers(file)), Err(error)) => {
                    self.media_files.answered(&file, Err(error));
                }
                (Some(Request::Song(version)), Err(error)) => {
                    self.drop_waiting_go_live(version);
                    // An earlier error of another kind still needs the list.
                    self.song_load_failed |= self.library_error.is_none();
                    self.library_error = Some(storage_message(error));
                }
                (_, Err(error)) => {
                    self.song_load_failed = false;
                    self.library_error = Some(storage_message(error));
                }
                _ => {}
            }
        }
        self.end_tried_theme();
        self.dress_verses();
        if self.request.is_none() {
            let wanted = self.selected_song.filter(|v| {
                self.preview.as_ref().is_none_or(|p| {
                    (p.version, p.entry, p.chosen)
                        != (
                            *v,
                            self.selected_entry,
                            schedule::entry_arrangement(&self.schedule, self.selected_entry),
                        )
                        || p.foreign
                        || p.theme_view() != self.wanted_theme(p)
                })
            });
            let request = if let Some(job) = self.followup.take() {
                Some(job)
            } else if let Some(job) = self.queued.take() {
                Some(job)
            } else if let Some((command, job)) = self.song_import.take_storage() {
                Some((command, Request::SongImport(job)))
            } else if let Some(job) = self.take_playlist_job() {
                Some(job)
            } else if let Some(version) = wanted {
                Some((
                    storage::Command::ThemedSong(version),
                    Request::Song(version),
                ))
            } else if let Some(job) = self.take_theme_job() {
                Some(job)
            } else if let Some(job) = self.take_check_job() {
                Some(job)
            } else if let Some(job) = self.take_slides_job(false) {
                Some(job)
            } else if let Some(job) = self.take_collection_job() {
                Some(job)
            } else if let Some(job) = self.take_template_job() {
                Some(job)
            } else if let Some(job) = self.take_media_job() {
                Some(job)
            } else if let Some(command) = self.search.take_command(self.collections.scope()) {
                Some((command, Request::Search))
            } else if let Some((file, song)) = self.media_items.take_read() {
                // No library song has this version: it is always its own.
                let none = Version {
                    id: storage::Id([0; 16]),
                    revision: 0,
                };
                Some((
                    storage::Command::ImportSongs(vec![(none, song)]),
                    Request::MediaItem(file),
                ))
            } else if let Some(file) = self.media_files.take_question() {
                let entries = self.schedule.entries().iter();
                let schedule = entries.map(|entry| entry.version).collect();
                Some((
                    storage::Command::MediaUsers(file.clone(), schedule),
                    Request::MediaUsers(file),
                ))
            } else if let Some(song) = self.presentations.take_save() {
                Some((
                    storage::Command::SavePresentation(song),
                    Request::SavePresentation,
                ))
            } else if self.presentations.take_stale() {
                Some((storage::Command::Presentations, Request::Presentations))
            } else if self.catalog_stale {
                self.catalog_stale = false;
                self.presentations.mark_stale();
                self.search.refresh();
                Some((storage::Command::Library(self.song_order), Request::Catalog))
            } else if self.is_contiguous() {
                // The rest of the Schedule, after everything somebody waits for.
                self.take_slides_job(true)
            } else {
                None
            };
            if let Some((command, request)) = request {
                let schedule = matches!(
                    request,
                    Request::SaveSchedule(_)
                        | Request::ImportSchedule(..)
                        | Request::BlankItem
                        | Request::UpdateScan { .. }
                        | Request::RecoveryCheck(_)
                );
                let theme = matches!(request, Request::Themes(_));
                let submitted = match self.worker.as_mut() {
                    Some(worker) => worker.submit(command),
                    None => Err(storage::Error::Closed),
                };
                match submitted {
                    Ok(cancel) => {
                        if matches!(request, Request::SongImport(_)) {
                            self.song_import.hold_cancel(cancel);
                        }
                        self.request = Some(request);
                    }
                    Err(error) if matches!(request, Request::SongImport(_)) => {
                        if let Request::SongImport(job) = request {
                            import_reply = Some((job, Err(error)));
                        }
                        changed = true;
                    }
                    Err(error) if matches!(request, Request::SavePresentation) => {
                        self.presentation_saved(Err(error));
                        changed = true;
                    }
                    Err(error) if matches!(request, Request::MediaItem(_)) => {
                        if let Request::MediaItem(file) = request {
                            media_reply = Some((file, Err(error)));
                        }
                        changed = true;
                    }
                    Err(error) if matches!(request, Request::ScheduleCheck(..)) => {
                        if let Request::ScheduleCheck(why, document) = request {
                            self.schedule_checked(why, document, Err(error), cx);
                        }
                        changed = true;
                    }
                    Err(error) if matches!(request, Request::TakeOver) => {
                        self.taken_over(Err(error), cx);
                        changed = true;
                    }
                    Err(error) if matches!(request, Request::ItemSlides(..)) => {
                        if let Request::ItemSlides(id, version) = request {
                            self.item_slides_replied(id, version, Err(error));
                        }
                        changed = true;
                    }
                    Err(error) if matches!(request, Request::MediaUsers(_)) => {
                        if let Request::MediaUsers(file) = request {
                            self.media_files.answered(&file, Err(error));
                        }
                        changed = true;
                    }
                    Err(error) if matches!(request, Request::DeleteSong(..)) => {
                        self.song_message =
                            Some((t!(Msg::DeleteQueueFull, error = format!("{error:?}")), true));
                        changed = true;
                    }
                    Err(error) if matches!(request, Request::Collections(_)) => {
                        if let Request::Collections(job) = request {
                            self.collections_replied(job, Err(error));
                        }
                        changed = true;
                    }
                    Err(error) if matches!(request, Request::MediaBook(_)) => {
                        if let Request::MediaBook(job) = request {
                            self.media_book_replied(job, Err(error), cx);
                        }
                        changed = true;
                    }
                    Err(error) if matches!(request, Request::Playlist(_)) => {
                        if let Request::Playlist(job) = request {
                            self.playlist_replied(job, Err(error), cx);
                        }
                        changed = true;
                    }
                    Err(error) if matches!(request, Request::AlertTemplates(_)) => {
                        if let Request::AlertTemplates(job) = request {
                            self.templates_replied(job, Err(error));
                        }
                        changed = true;
                    }
                    Err(error) if schedule => {
                        self.schedule_message =
                            Some(t!(Msg::ScheduleStorageFailed, error = format!("{error:?}")));
                        changed = true;
                    }
                    Err(error) if matches!(request, Request::Themes(resources::ThemeJob::Load)) => {
                        self.theme_load_failed(error);
                        changed = true;
                    }
                    Err(error) if theme => {
                        self.themes.message = Some((
                            t!(Msg::ThemeStorageFailed, error = format!("{error:?}")),
                            true,
                        ));
                        changed = true;
                    }
                    Err(error) => {
                        self.song_load_failed = false;
                        self.library_error = Some(storage_message(error));
                        changed = true;
                    }
                }
            }
        }
        if let Some((file, reply)) = media_reply {
            self.media_stored(file, reply);
        }
        if let Some((job, reply)) = import_reply {
            self.song_import_reply(job, reply);
        }
        if let Some(index) = deleted_at {
            let remaining = self.songs().len();
            if remaining > 0 {
                let neighbour = index.min(remaining - 1);
                self.select_song(neighbour, cx);
                // The confirmation returned focus to the deleted row; the
                // neighbour takes it over, which also covers a deleted last
                // row that is no longer rendered.
                self.reveal_song(neighbour);
            } else {
                self.song_selection.clear();
            }
        }
        if let Some((pairs, versions, songs)) = scanned {
            self.finish_update_scan(pairs, versions, songs);
            changed = true;
        }
        if rescan {
            self.begin_update_scan();
        }
        if let Some((job, songs)) = to_write {
            self.write_schedule(job, songs);
            changed = true;
        }
        if let Some((path, items, own, to)) = to_open {
            opened_songs = self.finish_open(path, items, own, to, cx);
            changed = true;
        }
        if let Some(songs) = opened_songs {
            self.start_schedule_check(songs);
        }
        if !live_now && self.awaited_is_previewed() {
            self.live_on_load = None;
            self.live_entry_on_load = None;
            live_now = true;
        }
        if live_now {
            self.go_live_requested();
        }
        self.settle_choice();
        if resolve_now {
            self.resolve_fonts(cx);
        }
        changed
    }

    /// A Go Live whose song failed to load is over, and the operator has seen
    /// the error. The load itself is retried for Preview; without this the
    /// song would go on screen by itself whenever a retry succeeds.
    fn drop_waiting_go_live(&mut self, version: Version) {
        if self.live_on_load == Some(version) {
            self.live_on_load = None;
        }
        if self.selected_song == Some(version) && self.live_entry_on_load == self.selected_entry {
            self.live_entry_on_load = None;
        }
    }

    /// A search reply from the storage worker. A stale generation (an older
    /// query answered after a newer one was typed) changes nothing and is not
    /// shown. Returns true when the shown results changed. Test entry for
    /// replies that arrive later than the worker's single slot allows.
    #[cfg(test)]
    pub(crate) fn search_results(&mut self, results: sela::search::Results) -> bool {
        self.search.apply(
            results,
            self.selected_entry.is_some(),
            &mut self.selected_song,
        )
    }

    /// A library selection follows its song or presentation to a revision saved
    /// since, so Preview shows the edit; Live keeps its item.
    fn follow_selected(&mut self, heads: &[(Version, String)]) {
        if self.selected_entry.is_none()
            && let Some(selected) = self.selected_song
            && let Some((head, _)) = heads
                .iter()
                .find(|(v, _)| v.id == selected.id && *v != selected)
        {
            self.selected_song = Some(*head);
            // A Go Live waiting for it means the new one too.
            if self.live_on_load == Some(selected) {
                self.live_on_load = Some(*head);
            }
        }
    }

    /// The lists of songs and presentations are to be read again.
    pub(crate) fn library_loading(&self) -> bool {
        let reads = matches!(
            self.request,
            Some(Request::Catalog | Request::Presentations)
        );
        self.catalog_stale || self.presentations.is_stale() || reads
    }

    /// A Songs reload is wanted or in flight.
    #[cfg(test)]
    pub(crate) fn catalog_refresh_pending(&self) -> bool {
        self.catalog_stale || matches!(self.request, Some(Request::Catalog))
    }
}
