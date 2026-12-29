use super::*;

impl Operator {
    pub(crate) fn submit_image_job(&mut self, job: images::Job) {
        let Some(worker) = &self.image_worker else {
            self.media_message = Some(t!(Msg::NoProfileImages).into());
            return;
        };
        if let Err(error) = worker.submit(job) {
            self.media_message = Some(error.to_string());
        }
    }

    pub(crate) fn use_as_logo(&mut self) {
        match self.selected_image.clone() {
            Some(name) => {
                self.media_message = None;
                self.submit_image_job(images::Job::UseAsLogo(name));
            }
            None => self.media_message = Some(t!(Msg::SelectImageFirst).into()),
        }
    }

    pub(crate) fn image_list(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        while self.image_rows.len() < self.images.len() {
            let index = self.image_rows.len() as isize;
            self.image_rows.push(
                cx.focus_handle()
                    .tab_index(IMAGE_TAB_INDEX + index)
                    .tab_stop(true),
            );
        }
        if self.profile.is_none() {
            return empty_detail(t!(Msg::ImagesNoProfile), t!(Msg::ImagesNoProfileHint));
        }
        if self.images.is_empty() {
            return empty_detail(t!(Msg::ImagesEmptyTitle), t!(Msg::ImagesEmptyHint));
        }
        let logo = self.logo.as_ref().map(|logo| logo.name.as_str());
        div()
            .id("image-list")
            .role(Role::List)
            .aria_label(t!(Msg::ImagesEmptyTitle))
            .accessibility_id("image-list")
            .size_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .children(self.images.iter().enumerate().map(|(index, name)| {
                let selected = self.selected_image.as_ref() == Some(name);
                let row = self.image_rows[index].clone();
                let label = if logo == Some(name.as_str()) {
                    t!(Msg::ImageLogoSuffix, name = name)
                } else {
                    name.clone()
                };
                let drag = MediaDrag(MediaFile::Image(name.clone()));
                let select = move |this: &mut Self, to: MediaUse| {
                    this.selected_image = this.images.get(index).cloned();
                    if let Some(file) = this.selected_media() {
                        this.want_media(file, to);
                    }
                };
                div()
                    .id(("image", index))
                    .debug_selector(move || format!("image-{index}"))
                    .role(Role::ListItem)
                    .aria_label(label.clone())
                    .aria_selected(selected)
                    .accessibility_id(format!("image-{index}"))
                    .track_focus(&self.image_rows[index])
                    .key_context("SelaControl SelaMediaRow")
                    .flex_shrink_0()
                    .h(px(28.))
                    .px_3()
                    .flex()
                    .items_center()
                    .border_b_1()
                    .border_color(rgb(BORDER))
                    .cursor_pointer()
                    .bg(rgb(if selected { SELECTED_ROW } else { SURFACE }))
                    .hover(|d| d.bg(rgb(HOVER)))
                    .focus_visible(|d| d.bg(rgb(FOCUS_BG)))
                    .on_action(cx.listener(move |this, _: &ActivateControl, window, cx| {
                        window.prevent_default();
                        select(this, MediaUse::Preview);
                        cx.notify();
                    }))
                    .on_action(cx.listener(move |this, _: &DeleteMediaRow, window, cx| {
                        this.selected_image = this.images.get(index).cloned();
                        this.delete_media(window, cx);
                    }))
                    .on_click(
                        cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                            if matches!(event, gpui::ClickEvent::Keyboard(_))
                                || event.is_right_click()
                            {
                                return;
                            }
                            this.image_rows[index].focus(window, cx);
                            select(this, MediaUse::clicked(event));
                            cx.notify();
                        }),
                    )
                    .on_drag(drag, |drag, grabbed, _, cx| {
                        let text = drag.0.title().to_owned().into();
                        cx.new(|_| DragLabel { text, grabbed })
                    })
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                            select(this, MediaUse::Preview);
                            // The menu takes the keys and the focus, not the row
                            // (SC2-FOCUS-02).
                            window.prevent_default();
                            this.open_media_menu(row.clone(), event.position, window, cx);
                        }),
                    )
                    .child(div().truncate().child(label))
            }))
            .into_any_element()
    }
}
