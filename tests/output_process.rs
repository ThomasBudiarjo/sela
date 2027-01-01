//! Supervisor against an actual child process speaking the renderer protocol.
//! The child is this test binary in an ignored mode; no GPU or window is used.
use sela::{
    delivery::{DeliveryError, Epoch, LiveState, Outcome, Payload, RendererSession},
    masks::Layer,
    output::{
        ACKNOWLEDGMENT, Launch, Loss, Refusal, STARTUP, Status, Stream, Supervisor,
        previous::{self, Record},
    },
    output_place,
    playback::{Level, MediaAction, MediaStatus, PlayState},
    scene::{ContentVersion, Extent, PreparedCue, RendererCapabilities},
    transport::Frame,
};
use std::{
    process::Command,
    sync::Arc,
    time::{Duration, Instant},
};

const CAPS: RendererCapabilities = RendererCapabilities {
    max_texture_dimension: 2048,
};
const EXTENT: Extent = Extent {
    width: 640,
    height: 360,
};
const RESIZED: Extent = Extent {
    width: 800,
    height: 450,
};

#[test]
#[ignore = "subprocess fixture, run only by supervisor tests"]
fn fake_audience() {
    let mode = std::env::var("SELA_FAKE_AUDIENCE").unwrap();
    let epoch =
        Epoch(u128::from_str_radix(&std::env::var("SELA_FAKE_EPOCH").unwrap(), 16).unwrap());
    let out = || std::io::stderr();
    match mode.as_str() {
        "silent" => {
            std::thread::sleep(Duration::from_secs(30));
            std::process::exit(0);
        }
        "wrong-epoch" => Frame::ready(Epoch(epoch.0 ^ 1), 2048).write(out()).unwrap(),
        _ => Frame::ready(epoch, 2048).write(out()).unwrap(),
    }
    if mode.starts_with("shared") {
        Frame::front(epoch, false).write(out()).unwrap();
    }
    Frame::surface(epoch, EXTENT).write(out()).unwrap();
    if mode == "exit" {
        std::process::exit(0);
    }
    let mut session = RendererSession::new(epoch);
    let (mut applied, mut presented, mut logos) = (0, 0, 0);
    // "hold-media": the first transport command stays pending (Accepted, no
    // terminal receipt) until a slide or logo arrives, then everything
    // pending is presented in the renderer's order. A mask meanwhile is
    // presented on its own.
    let (mut holding, mut held) = (false, false);
    while let Ok(frame) = Frame::read(std::io::stdin()) {
        let now = Instant::now();
        if frame.is_front() {
            match mode.as_str() {
                "shared-hang" => {}
                "shared-stranger" => Frame::front(Epoch(epoch.0 ^ 1), true).write(out()).unwrap(),
                _ => frame.write(out()).unwrap(),
            }
            continue;
        }
        if frame.is_margins() {
            let (_, margins) = frame.into_margins().unwrap();
            let inside = output_place::inside(margins, EXTENT).1;
            Frame::surface(epoch, inside).write(out()).unwrap();
            continue;
        }
        let stamp = frame.command_stamp().unwrap();
        let lane = frame.command_lane().unwrap();
        let ack = match frame.into_command(now, CAPS) {
            Ok(command) => session.accept(command, now),
            Err(_) => session.reject_preparation(stamp, lane),
        };
        Frame::acknowledgment(ack).write(out()).unwrap();
        if ack.outcome != Outcome::Accepted || ["hang", "shared-busy"].contains(&mode.as_str()) {
            continue;
        }
        let mut release = false;
        if mode == "hold-media" {
            match session.pending().map(|c| c.payload()) {
                Some(Payload::Media(_)) if !held => {
                    (holding, held) = (true, true);
                    continue;
                }
                Some(Payload::Mask(_)) => {}
                _ => {
                    release = holding;
                    holding = false;
                }
            }
        }
        loop {
            // Slow presentation lets the controller queue newer intent meanwhile.
            std::thread::sleep(Duration::from_millis(150));
            let has_logo = session.logo().is_some();
            let has_scene = session.applied().is_some();
            let media = matches!(
                session.pending().map(|c| c.payload()),
                Some(Payload::Media(_))
            );
            let ack = session
                .present(Instant::now(), |payload| {
                    let reject = match payload {
                        Payload::Scene(_) => {
                            presented += 1;
                            mode == "reject" && presented == 2
                        }
                        Payload::Logo(_) => {
                            logos += 1;
                            mode == "logo-once" && logos == 2
                        }
                        // Mirrors the renderer: nothing to draw for a Logo mask.
                        Payload::Mask(layer) => *layer == Layer::Logo && !has_logo,
                        // Mirrors the renderer: no applied video to control.
                        Payload::Media(_) => !has_scene,
                        Payload::Alerts(_) | Payload::Level(_) | Payload::Transitions(_) => false,
                    };
                    if reject {
                        Err(DeliveryError::RenderFailed)
                    } else {
                        Ok(())
                    }
                })
                .unwrap();
            Frame::acknowledgment(ack).write(out()).unwrap();
            if media && ack.outcome == Outcome::Applied {
                // The renderer's report follows a transport command.
                let scene = session.applied().unwrap().version();
                Frame::status(
                    epoch,
                    MediaStatus {
                        scene,
                        state: PlayState::Paused,
                        position: Duration::from_millis(1500),
                        duration: Some(Duration::from_secs(10)),
                        audio: sela::playback::AudioState::None,
                    },
                )
                .write(out())
                .unwrap();
            } else if ack.outcome == Outcome::Applied {
                applied += 1;
                if mode == "resize" && applied == 1 {
                    Frame::surface(epoch, RESIZED).write(out()).unwrap();
                }
            }
            if !release || session.pending().is_none() {
                break;
            }
        }
    }
    std::process::exit(0);
}

fn start(mode: &'static str) -> Supervisor {
    start_with(mode, None)
}

fn start_with(mode: &'static str, pid_file: Option<std::path::PathBuf>) -> Supervisor {
    Supervisor::start(
        move |epoch| {
            let mut command = Command::new(std::env::current_exe().unwrap());
            command
                .args(["--exact", "fake_audience", "--ignored", "--nocapture"])
                .env("SELA_FAKE_AUDIENCE", mode)
                .env("SELA_FAKE_EPOCH", format!("{:x}", epoch.0));
            Launch {
                command,
                frames: Stream::Stderr,
                pid_file,
            }
        },
        Instant::now(),
    )
}

/// Stands in for a renderer left behind by a crashed operator: this same
/// program, running on with nobody attached.
#[test]
#[ignore = "child process of a_renderer_left_behind_is_ended_once_the_new_one_is_up"]
fn left_behind() {
    std::thread::sleep(Duration::from_secs(60));
}

/// The token rides on the command line as `--audience EPOCH` does; to the test
/// harness it is one more name filter.
fn left_behind_process(token: &str) -> std::process::Child {
    Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "left_behind", token, "--ignored"])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap()
}

/// The stale-file case: this same program runs with that id, but it is not
/// the renderer the file meant, as when an id is recycled mid-service.
#[test]
fn the_same_program_under_another_session_is_left_alone() {
    let mut running = left_behind_process("livesession");
    let stale = Record {
        pid: running.id(),
        token: "oldsession".into(),
    };
    assert!(!previous::end(&stale));
    assert_eq!(
        running.try_wait().unwrap(),
        None,
        "the live renderer survives"
    );
    running.kill().unwrap();
    running.wait().unwrap();
}

#[test]
fn a_renderer_left_behind_is_ended_once_the_new_one_is_up() {
    let dir = tempfile::tempdir().unwrap();
    let pid_file = dir.path().join("audience.pid");
    let mut old = left_behind_process("oldsession");
    std::fs::write(&pid_file, format!("{} oldsession", old.id())).unwrap();

    let mut output = start_with("apply", Some(pid_file.clone()));
    assert_eq!(
        old.try_wait().unwrap(),
        None,
        "still up while the new one starts"
    );
    until(&mut output, "connection", |o| {
        matches!(o.status(), Status::Connected { .. })
    });
    let end = Instant::now() + Duration::from_secs(10);
    while old.try_wait().unwrap().is_none() {
        assert!(Instant::now() < end, "the old renderer ended");
        std::thread::sleep(Duration::from_millis(20));
    }
    let kept = previous::read(&pid_file).unwrap();
    assert_ne!(kept.pid, old.id(), "the file names the new renderer");
    assert_ne!(kept.token, "oldsession");
}

#[test]
fn a_new_renderer_that_dies_before_connecting_keeps_the_old_one_named() {
    let dir = tempfile::tempdir().unwrap();
    let pid_file = dir.path().join("audience.pid");
    let mut old = left_behind_process("oldsession");
    let record = format!("{} oldsession", old.id());
    std::fs::write(&pid_file, &record).unwrap();
    let mut output = Supervisor::start(
        {
            let pid_file = pid_file.clone();
            move |_| {
                let mut command = Command::new(std::env::current_exe().unwrap());
                command.args(["--exact", "no_such_test"]);
                Launch {
                    command,
                    frames: Stream::Stderr,
                    pid_file: Some(pid_file),
                }
            }
        },
        Instant::now(),
    );
    until(&mut output, "the early exit", |o| {
        !matches!(o.status(), Status::Starting)
    });
    assert_eq!(old.try_wait().unwrap(), None, "the scene stays on screen");
    assert_eq!(std::fs::read_to_string(&pid_file).unwrap(), record);
    old.kill().unwrap();
    old.wait().unwrap();
}

#[test]
fn a_new_renderer_that_fails_to_connect_leaves_the_old_one_showing() {
    let dir = tempfile::tempdir().unwrap();
    let pid_file = dir.path().join("audience.pid");
    let mut old = left_behind_process("oldsession");
    let record = format!("{} oldsession", old.id());
    std::fs::write(&pid_file, &record).unwrap();
    let mut output = Supervisor::start(
        {
            let pid_file = pid_file.clone();
            move |_| Launch {
                command: Command::new("sela-definitely-missing-audience-binary"),
                frames: Stream::Stdout,
                pid_file: Some(pid_file),
            }
        },
        Instant::now(),
    );
    until(&mut output, "the failed spawn", |o| {
        !matches!(o.status(), Status::Starting)
    });
    assert_eq!(old.try_wait().unwrap(), None, "the scene stays on screen");
    assert_eq!(std::fs::read_to_string(&pid_file).unwrap(), record);
    old.kill().unwrap();
    old.wait().unwrap();
}

fn until(output: &mut Supervisor, what: &str, done: impl Fn(&Supervisor) -> bool) {
    let end = Instant::now() + Duration::from_secs(10);
    while !done(output) {
        assert!(Instant::now() < end, "bounded wait for {what}");
        output.poll(Instant::now());
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn connected(mode: &'static str) -> Supervisor {
    let mut output = start(mode);
    until(&mut output, "connection", |o| {
        o.status() != Status::Starting
    });
    assert_eq!(
        output.status(),
        Status::Connected {
            extent: EXTENT,
            caps: CAPS
        }
    );
    output
}

#[test]
fn an_output_on_the_operators_monitor_switches_and_a_silent_one_is_ended() {
    let mut output = connected("shared");
    assert_eq!(output.front(), Some(false));
    // The second press is about the one on its way, and the window is redrawn.
    output.switch_front(Instant::now());
    output.switch_front(Instant::now());
    for front in [true, false] {
        let end = Instant::now() + Duration::from_secs(10);
        while output.front() != Some(front) {
            assert!(Instant::now() < end, "front {front}");
            let before = output.front();
            let changed = output.poll(Instant::now());
            assert!(changed || output.front() == before);
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    // Neither a slide nor a mask on its way holds it back.
    let mut output = connected("shared-busy");
    output.present(cue(1, EXTENT), Instant::now()).unwrap();
    output.set_mask(Layer::Black, Instant::now()).unwrap();
    output.switch_front(Instant::now());
    until(&mut output, "in front", |o| o.front() == Some(true));
    assert!(output.in_flight().is_some() && output.mask_pending().is_some());

    let mut output = connected("shared-stranger");
    output.switch_front(Instant::now());
    until(&mut output, "another session's answer", |o| {
        o.status() == Status::Lost(Loss::Protocol)
    });

    let mut output = connected("shared-hang");
    let asked = Instant::now();
    output.switch_front(asked);
    output.poll(asked + ACKNOWLEDGMENT - Duration::from_millis(1));
    assert!(matches!(output.status(), Status::Connected { .. }));
    output.poll(asked + ACKNOWLEDGMENT);
    assert_eq!(
        output.status(),
        Status::Lost(Loss::Delivery(DeliveryError::TimedOut))
    );
    assert_eq!(output.front(), None);

    let mut output = connected("apply");
    output.switch_front(Instant::now());
    output.poll(Instant::now() + ACKNOWLEDGMENT);
    assert_eq!(output.front(), None, "a monitor of its own");
    assert!(matches!(output.status(), Status::Connected { .. }));
}

fn cue(revision: u64, extent: Extent) -> Arc<PreparedCue> {
    Arc::new(
        PreparedCue::diagnostic_color(
            ContentVersion { id: 5, revision },
            extent,
            [10, 20, 30, 255],
            CAPS,
        )
        .unwrap(),
    )
}

fn confirmed(revision: u64) -> LiveState {
    LiveState::Confirmed(ContentVersion { id: 5, revision })
}

#[test]
fn applied_cue_is_live_and_rapid_intent_coalesces_to_latest() {
    let mut output = connected("apply");
    assert_eq!(output.live(), LiveState::Unknown);
    output.present(cue(1, EXTENT), Instant::now()).unwrap();
    assert_eq!(output.in_flight(), Some(cue(1, EXTENT).version()));
    output.present(cue(2, EXTENT), Instant::now()).unwrap();
    output.present(cue(3, EXTENT), Instant::now()).unwrap();
    assert_eq!(output.wanted(), Some(cue(3, EXTENT).version()));
    assert_eq!(output.live(), LiveState::Unknown, "Accepted is not live");
    until(&mut output, "latest applied", |o| o.live() == confirmed(3));
    assert_eq!(output.in_flight(), None);
    assert_eq!(output.counters().submitted, 2, "superseded cue never sent");
    assert_eq!(output.counters().applied, 2);
}

#[test]
fn rejected_cue_keeps_prior_confirmed_scene() {
    let mut output = connected("reject");
    output.present(cue(1, EXTENT), Instant::now()).unwrap();
    until(&mut output, "first applied", |o| o.live() == confirmed(1));
    output.present(cue(2, EXTENT), Instant::now()).unwrap();
    until(&mut output, "rejection", |o| o.rejected().is_some());
    assert_eq!(
        output.rejected(),
        Some((cue(2, EXTENT).version(), DeliveryError::RenderFailed))
    );
    assert_eq!(output.live(), confirmed(1));
    assert!(matches!(output.status(), Status::Connected { .. }));
    output.present(cue(3, EXTENT), Instant::now()).unwrap();
    until(&mut output, "recovery", |o| o.live() == confirmed(3));
}

#[test]
fn surface_change_refuses_old_extent_cues() {
    let mut output = connected("resize");
    output.present(cue(1, EXTENT), Instant::now()).unwrap();
    until(
        &mut output,
        "resize report",
        |o| matches!(o.status(), Status::Connected { extent, .. } if extent == RESIZED),
    );
    assert_eq!(output.live(), confirmed(1));
    assert_eq!(
        output.present(cue(2, EXTENT), Instant::now()),
        Err(Refusal::WrongExtent)
    );
    output.present(cue(2, RESIZED), Instant::now()).unwrap();
    until(&mut output, "resized cue applied", |o| {
        o.live() == confirmed(2)
    });
}

#[test]
fn margins_reach_a_renderer_that_still_starts_and_one_with_a_cue_on_its_way() {
    let margins = |left| output_place::margins([left, 0, 0, 60]).unwrap();
    let inside = |left| output_place::inside(margins(left), EXTENT).1;
    let has = |wanted| move |o: &Supervisor| matches!(o.status(), Status::Connected { extent, .. } if extent == wanted);
    let mut output = start("apply");
    output.set_margins(margins(20));
    // The newest counts.
    output.set_margins(margins(40));
    until(&mut output, "the margins asked for before", has(inside(40)));
    output.present(cue(1, inside(40)), Instant::now()).unwrap();
    until(&mut output, "the first slide", |o| o.live() == confirmed(1));

    let mut output = connected("shared-busy");
    output.present(cue(1, EXTENT), Instant::now()).unwrap();
    output.set_margins(margins(100));
    until(&mut output, "ahead of the cue's receipt", has(inside(100)));
    assert!(output.in_flight().is_some());
}

#[test]
fn wrong_epoch_and_exit_lose_the_session() {
    let mut output = start("wrong-epoch");
    until(&mut output, "loss", |o| o.status() != Status::Starting);
    assert_eq!(output.status(), Status::Lost(Loss::Protocol));
    // Ready/surface and exit may be observed in the same poll.
    let mut output = start("exit");
    until(&mut output, "exit", |o| {
        matches!(o.status(), Status::Lost(_))
    });
    assert_eq!(output.status(), Status::Lost(Loss::Exited));
    assert_eq!(output.live(), LiveState::Unknown);
    assert_eq!(
        output.present(cue(1, EXTENT), Instant::now()),
        Err(Refusal::NotConnected)
    );
}

#[test]
fn startup_and_acknowledgment_deadlines_make_output_unknown() {
    let mut output = start("silent");
    output.poll(Instant::now());
    assert_eq!(output.status(), Status::Starting);
    output.poll(Instant::now() + STARTUP);
    assert_eq!(output.status(), Status::Lost(Loss::StartupTimedOut));

    let mut output = connected("hang");
    let sent = Instant::now();
    output.present(cue(1, EXTENT), sent).unwrap();
    until(&mut output, "acceptance", |o| o.counters().submitted == 1);
    output.poll(sent + ACKNOWLEDGMENT);
    assert_eq!(
        output.status(),
        Status::Lost(Loss::Delivery(DeliveryError::TimedOut))
    );
    assert_eq!(output.live(), LiveState::Unknown);
}

fn logo(revision: u64) -> Arc<PreparedCue> {
    Arc::new(
        PreparedCue::diagnostic_color(
            ContentVersion { id: 9, revision },
            EXTENT,
            [200, 10, 10, 255],
            CAPS,
        )
        .unwrap(),
    )
}

#[test]
fn mask_is_sent_while_a_cue_awaits_acknowledgment() {
    let mut output = connected("apply");
    assert_eq!(
        output.mask(),
        Some(Layer::None),
        "fresh session is unmasked"
    );
    output.present(cue(1, EXTENT), Instant::now()).unwrap();
    output.set_mask(Layer::Black, Instant::now()).unwrap();
    assert_eq!(output.counters().submitted, 2, "safety lane is not blocked");
    assert_eq!(output.mask(), Some(Layer::None), "sent is not acknowledged");
    assert_eq!(output.mask_pending(), Some(Layer::Black));
    until(&mut output, "mask and cue applied", |o| {
        o.mask() == Some(Layer::Black) && o.live() == confirmed(1)
    });
    assert_eq!(output.mask_pending(), None);
    // Rapid toggles coalesce like cues: only the latest unsent layer is sent.
    output.set_mask(Layer::Clear, Instant::now()).unwrap();
    output.set_mask(Layer::Logo, Instant::now()).unwrap();
    output.set_mask(Layer::None, Instant::now()).unwrap();
    until(&mut output, "unmasked", |o| {
        o.mask() == Some(Layer::None) && o.mask_pending().is_none()
    });
    assert_eq!(output.counters().submitted, 4);
    assert_eq!(output.mask_rejected(), None);
}

#[test]
fn logo_mask_needs_a_logo_and_a_failed_logo_keeps_the_previous_one() {
    let mut output = connected("logo-once");
    output.set_mask(Layer::Logo, Instant::now()).unwrap();
    until(&mut output, "logo mask rejection", |o| {
        o.mask_rejected().is_some()
    });
    assert_eq!(
        output.mask_rejected(),
        Some((Layer::Logo, DeliveryError::RenderFailed))
    );
    assert_eq!(output.mask(), Some(Layer::None));

    output.set_logo(logo(1), Instant::now()).unwrap();
    output.set_mask(Layer::Logo, Instant::now()).unwrap();
    assert_eq!(
        output.counters().submitted,
        2,
        "Logo mask waits for the logo"
    );
    until(&mut output, "logo shown", |o| o.mask() == Some(Layer::Logo));
    assert_eq!(output.logo(), Some(logo(1).version()));
    assert_eq!(
        output.mask_rejected(),
        None,
        "applied mask clears rejection"
    );

    output.set_logo(logo(2), Instant::now()).unwrap();
    assert_eq!(output.logo_pending(), Some(logo(2).version()));
    until(&mut output, "logo rejection", |o| {
        o.logo_rejected().is_some()
    });
    assert_eq!(
        output.logo_rejected(),
        Some((logo(2).version(), DeliveryError::RenderFailed))
    );
    assert_eq!(output.logo(), Some(logo(1).version()));
    assert_eq!(output.mask(), Some(Layer::Logo));
    assert_eq!(
        output.set_logo(cue(3, RESIZED), Instant::now()),
        Err(Refusal::WrongExtent)
    );
}

#[test]
fn lost_session_forgets_masks() {
    let mut output = start("exit");
    output.set_mask(Layer::Black, Instant::now()).unwrap();
    until(&mut output, "exit", |o| {
        matches!(o.status(), Status::Lost(_))
    });
    assert_eq!(output.mask(), None);
    assert_eq!(output.mask_pending(), None);
    assert_eq!(
        output.set_mask(Layer::Black, Instant::now()),
        Err(Refusal::NotConnected)
    );
}

#[test]
fn each_session_has_a_fresh_epoch() {
    let a = start("silent");
    let b = start("silent");
    assert_ne!(a.epoch(), b.epoch());
}

#[test]
fn media_commands_need_a_scene_and_the_status_follows_the_live_scene() {
    let mut output = connected("normal");
    // Nothing applied: the renderer has no video to control.
    output
        .set_media(MediaAction::Pause, Instant::now())
        .unwrap();
    assert_eq!(output.media_pending(), Some(MediaAction::Pause));
    until(&mut output, "media rejection", |o| {
        o.media_rejected().is_some()
    });
    assert_eq!(
        output.media_rejected(),
        Some((MediaAction::Pause, DeliveryError::RenderFailed))
    );
    assert_eq!(output.media_status(), None);
    output.present(cue(1, EXTENT), Instant::now()).unwrap();
    until(&mut output, "scene", |o| {
        o.live() == LiveState::Confirmed(cue(1, EXTENT).version())
    });
    // Transport has its own lane: it is sent while a mask is in flight.
    output.set_mask(Layer::Black, Instant::now()).unwrap();
    output
        .set_media(MediaAction::Pause, Instant::now())
        .unwrap();
    assert_eq!(output.media_rejected(), None, "a new command clears it");
    assert_eq!(output.counters().submitted, 4, "the mask and the Pause");
    until(&mut output, "status", |o| o.media_status().is_some());
    assert_eq!(output.mask(), Some(Layer::Black));
    let status = output.media_status().unwrap();
    assert_eq!(status.state, PlayState::Paused);
    assert_eq!(status.position, Duration::from_millis(1500));
    assert_eq!(output.media_pending(), None);
    // The report is about scene 1; once scene 2 is live it is not shown.
    output.present(cue(2, EXTENT), Instant::now()).unwrap();
    until(&mut output, "scene 2", |o| {
        o.live() == LiveState::Confirmed(cue(2, EXTENT).version())
    });
    assert_eq!(output.media_status(), None);
}

#[test]
fn a_new_volume_needs_no_video_and_never_replaces_a_transport_command() {
    let level = |percent| Level {
        percent,
        muted: false,
    };
    let mut output = start("normal");
    // Wanted before the renderer is up, like a mask.
    output.set_level(level(10), Instant::now()).unwrap();
    until(&mut output, "the level", |o| o.counters().applied == 1);
    output.present(cue(1, EXTENT), Instant::now()).unwrap();
    until(&mut output, "scene", |o| o.live() == confirmed(1));
    // The slider moves on and on around a Pause: one lane carries them all.
    let now = Instant::now();
    output.set_level(level(20), now).unwrap();
    output.set_media(MediaAction::Pause, now).unwrap();
    output.set_level(level(30), now).unwrap();
    output.set_level(level(40), now).unwrap();
    assert_eq!(output.counters().submitted, 3, "one at a time");
    until(&mut output, "both", |o| o.counters().applied == 5);
    assert_eq!(output.media_pending(), None);
    assert_eq!(output.media_rejected(), None);
    assert!(output.media_status().is_some(), "the Pause arrived");
}

#[test]
fn a_mask_is_applied_while_a_transport_command_awaits_its_receipt() {
    let mut output = connected("hold-media");
    output.present(cue(1, EXTENT), Instant::now()).unwrap();
    until(&mut output, "scene", |o| o.live() == confirmed(1));
    output
        .set_media(MediaAction::Pause, Instant::now())
        .unwrap();
    output.set_mask(Layer::Black, Instant::now()).unwrap();
    assert_eq!(
        output.counters().submitted,
        3,
        "Black is sent without waiting for the Pause receipt"
    );
    assert_eq!(output.mask_pending(), Some(Layer::Black));
    assert_eq!(output.mask(), Some(Layer::None), "sent is not acknowledged");
    // The renderer holds the Pause until a slide arrives, so Black can only
    // be lit by its own receipt.
    until(&mut output, "Black applied", |o| {
        o.mask() == Some(Layer::Black)
    });
    assert_eq!(output.media_pending(), Some(MediaAction::Pause));
    assert_eq!(
        output.media_status(),
        None,
        "no report before the Pause applies"
    );
    assert!(matches!(output.status(), Status::Connected { .. }));
    // A second transport command waits for the first one's slot.
    output.set_media(MediaAction::Play, Instant::now()).unwrap();
    assert_eq!(
        output.counters().submitted,
        3,
        "one transport command in flight"
    );
    assert_eq!(output.media_pending(), Some(MediaAction::Play));
    // A slide releases the held Pause: it applies to the video it was meant
    // for, before the new slide, then the queued Play goes out.
    output.present(cue(2, EXTENT), Instant::now()).unwrap();
    until(&mut output, "slide, Pause and Play settled", |o| {
        o.live() == confirmed(2) && o.media_pending().is_none()
    });
    assert_eq!(output.media_rejected(), None);
    assert_eq!(output.mask(), Some(Layer::Black), "the mask stays");
    assert_eq!(output.counters().submitted, 5);
    assert_eq!(output.counters().applied, 5);
}
