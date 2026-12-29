use super::*;
use crate::{
    preparation::{PreparationEvent, Preparer},
    scene::{self, BackgroundSpec, Extent, RendererCapabilities, SceneSpec},
};
use std::{sync::atomic::AtomicBool, time::Duration};

const EPOCH: Epoch = Epoch(813);
const CAPS: RendererCapabilities = RendererCapabilities {
    max_texture_dimension: 4096,
};

fn spec(revision: u64) -> SceneSpec {
    SceneSpec {
        version: ContentVersion { id: 37, revision },
        extent: Extent {
            width: 1920,
            height: 1080,
        },
        background: BackgroundSpec::Color([17, 41, 79, 255]),
        text: None,
    }
}
fn cue(revision: u64) -> Arc<PreparedCue> {
    Arc::new(scene::prepare(spec(revision), CAPS, &AtomicBool::new(false)).unwrap())
}
fn command(sequence: u64, revision: u64, lane: Lane, now: Instant) -> Command {
    Command {
        stamp: Stamp {
            epoch: EPOCH,
            sequence,
        },
        lane,
        payload: Payload::Scene(cue(revision)),
        deadline: now + Duration::from_secs(3),
    }
}
fn submit(delivery: &mut Delivery, revision: u64, lane: Lane, now: Instant) -> Stamp {
    delivery
        .submit(cue(revision), lane, now, now + Duration::from_secs(3))
        .unwrap()
}
fn apply(delivery: &mut Delivery, renderer: &mut RendererSession, now: Instant) -> Acknowledgment {
    let accepted = renderer.accept(delivery.take_next().unwrap(), now);
    assert_eq!(accepted.outcome, Outcome::Accepted);
    assert!(delivery.acknowledge(accepted, now));
    let applied = renderer.present(now, |_| Ok(())).unwrap();
    assert!(delivery.acknowledge(applied, now));
    applied
}

#[test]
fn accepted_is_not_live_and_failed_candidate_preserves_applied_snapshot() {
    let now = Instant::now();
    let mut delivery = Delivery::new(EPOCH);
    let mut renderer = RendererSession::new(EPOCH);
    let first = submit(&mut delivery, 3, Lane::Cue, now);
    assert_eq!(delivery.live(), LiveState::Unknown);
    let accepted = renderer.accept(delivery.take_next().unwrap(), now);
    delivery.acknowledge(accepted, now);
    assert!(delivery.is_accepted(first));
    assert_eq!(delivery.live(), LiveState::Unknown);
    assert!(renderer.applied().is_none());
    let ack = renderer
        .present(now, |candidate| {
            assert_eq!(candidate.cue().unwrap().version().revision, 3);
            Ok(())
        })
        .unwrap();
    assert_eq!(delivery.live(), LiveState::Unknown);
    delivery.acknowledge(ack, now);
    let original = renderer.applied().unwrap().clone();
    submit(&mut delivery, 17, Lane::Cue, now);
    let accepted = renderer.accept(delivery.take_next().unwrap(), now);
    delivery.acknowledge(accepted, now);
    let rejected = renderer
        .present(now, |_| Err(DeliveryError::RenderFailed))
        .unwrap();
    assert_eq!(
        rejected.outcome,
        Outcome::Rejected(DeliveryError::RenderFailed)
    );
    delivery.acknowledge(rejected, now);
    assert!(Arc::ptr_eq(&original, renderer.applied().unwrap()));
    assert_eq!(delivery.live(), LiveState::Confirmed(spec(3).version));
    assert_eq!(delivery.counters().rejected, 1);
}

#[test]
fn reserved_slot_survives_normal_flood_and_cross_lane_order_is_fifo() {
    for lanes in [[Lane::Cue, Lane::Safety], [Lane::Safety, Lane::Cue]] {
        let now = Instant::now();
        let mut delivery = Delivery::new(EPOCH);
        let mut renderer = RendererSession::new(EPOCH);
        let first = submit(&mut delivery, 7, lanes[0], now);
        for _ in 0..1000 {
            assert_eq!(
                delivery.submit(cue(19), lanes[0], now, now + Duration::from_secs(3)),
                Err(DeliveryError::Busy)
            );
        }
        let second = submit(&mut delivery, 29, lanes[1], now);
        assert_eq!(second.sequence, first.sequence + 1);
        for expected in [first, second] {
            let command = delivery.take_next().unwrap();
            assert_eq!(command.stamp(), expected);
            let ack = renderer.accept(command, now);
            assert_eq!(ack.outcome, Outcome::Accepted);
            delivery.acknowledge(ack, now);
        }
        assert!(delivery.take_next().is_none());
        // Dequeuing and Accepted do not release capacity before terminal receipt.
        assert_eq!(
            delivery.submit(cue(41), lanes[0], now, now + Duration::from_secs(3)),
            Err(DeliveryError::Busy)
        );
        for revision in [7, 29] {
            let ack = renderer
                .present(now, |candidate| {
                    assert_eq!(candidate.cue().unwrap().version().revision, revision);
                    Ok(())
                })
                .unwrap();
            delivery.acknowledge(ack, now);
            assert_eq!(
                delivery.live(),
                LiveState::Confirmed(spec(revision).version)
            );
        }
        assert!(renderer.pending().is_none());
        assert_eq!(delivery.counters().overloaded, 1001);
    }
}

#[test]
fn reordered_commands_and_duplicates_never_reapply_old_content() {
    let now = Instant::now();
    let mut renderer = RendererSession::new(EPOCH);
    assert_eq!(
        renderer
            .accept(command(2, 19, Lane::Safety, now), now)
            .outcome,
        Outcome::Accepted
    );
    assert_eq!(
        renderer
            .accept(command(1, 3, Lane::Safety, now), now)
            .outcome,
        Outcome::Rejected(DeliveryError::Stale)
    );
    assert_eq!(
        renderer
            .accept(command(2, 19, Lane::Safety, now), now)
            .outcome,
        Outcome::Accepted,
        "a duplicate of a pending command is not queued twice"
    );
    let ack = renderer.present(now, |_| Ok(())).unwrap();
    assert_eq!(ack.outcome, Outcome::Applied);
    assert_eq!(
        renderer
            .accept(command(2, 19, Lane::Safety, now), now)
            .outcome,
        Outcome::Applied
    );
    assert!(
        renderer
            .present(now, |_| panic!("duplicate rendered twice"))
            .is_none()
    );
    assert_eq!(renderer.applied().unwrap().version().revision, 19);
}

#[test]
fn lanes_are_ordered_independently() {
    let now = Instant::now();
    let mut renderer = RendererSession::new(EPOCH);
    let mask = Command {
        payload: Payload::Mask(Layer::Black),
        ..command(2, 0, Lane::Safety, now)
    };
    assert_eq!(renderer.accept(mask, now).outcome, Outcome::Accepted);
    // An earlier slide on the Cue lane is not superseded by a later mask.
    assert_eq!(
        renderer.accept(command(1, 3, Lane::Cue, now), now).outcome,
        Outcome::Accepted
    );
    let first = renderer.present(now, |_| Ok(())).unwrap();
    let second = renderer.present(now, |_| Ok(())).unwrap();
    assert_eq!((first.stamp.sequence, first.outcome), (2, Outcome::Applied));
    assert_eq!(
        (second.stamp.sequence, second.outcome),
        (1, Outcome::Applied)
    );
    assert_eq!(renderer.layer(), Layer::Black);
    assert_eq!(renderer.applied().unwrap().version().revision, 3);
    assert_eq!(
        renderer.accept(command(1, 4, Lane::Cue, now), now).outcome,
        Outcome::Applied,
        "same stamp on the same lane is a duplicate, not new content"
    );
    assert_eq!(
        renderer
            .accept(command(1, 5, Lane::Safety, now), now)
            .outcome,
        Outcome::Rejected(DeliveryError::Stale)
    );
}

#[test]
fn acknowledgment_permutations_do_not_regress_live_or_release_capacity_early() {
    // All 24 permutations of Accepted/Applied receipts for two FIFO commands.
    for a in 0..4 {
        for b in 0..4 {
            for c in 0..4 {
                for d in 0..4 {
                    let order = [a, b, c, d];
                    if (0..4).any(|i| (i + 1..4).any(|j| order[i] == order[j])) {
                        continue;
                    }
                    let now = Instant::now();
                    let mut delivery = Delivery::new(EPOCH);
                    let mut renderer = RendererSession::new(EPOCH);
                    submit(&mut delivery, 3, Lane::Cue, now);
                    submit(&mut delivery, 23, Lane::Safety, now);
                    let accepted_a = renderer.accept(delivery.take_next().unwrap(), now);
                    let accepted_b = renderer.accept(delivery.take_next().unwrap(), now);
                    let applied_a = renderer.present(now, |_| Ok(())).unwrap();
                    let applied_b = renderer.present(now, |_| Ok(())).unwrap();
                    let receipts = [accepted_a, applied_a, accepted_b, applied_b];
                    let mut newest_seen = 0;
                    for index in order {
                        delivery.acknowledge(receipts[index], now);
                        if index == 1 {
                            newest_seen = newest_seen.max(3);
                        }
                        if index == 3 {
                            newest_seen = 23;
                        }
                        let expected = if newest_seen == 0 {
                            LiveState::Unknown
                        } else {
                            LiveState::Confirmed(spec(newest_seen).version)
                        };
                        assert_eq!(delivery.live(), expected, "receipt order {order:?}");
                    }
                    assert_eq!(delivery.counters().applied, 2);
                    assert!(!delivery.acknowledge(applied_b, now));
                    assert!(!delivery.is_accepted(applied_a.stamp));
                }
            }
        }
    }
}

#[test]
fn deadline_is_checked_before_output_callback_and_missing_ack_is_unknown() {
    let now = Instant::now();
    let deadline = now + Duration::from_secs(3);
    let mut delivery = Delivery::new(EPOCH);
    let mut renderer = RendererSession::new(EPOCH);
    submit(&mut delivery, 2, Lane::Cue, now);
    apply(&mut delivery, &mut renderer, now);
    let stamp = submit(&mut delivery, 11, Lane::Cue, now);
    let accepted = renderer.accept(delivery.take_next().unwrap(), now);
    delivery.acknowledge(accepted, now);
    assert_eq!(delivery.expire(deadline - Duration::from_nanos(1)), None);
    let rejected = renderer
        .present(deadline, |_| panic!("expired command touched output"))
        .unwrap();
    assert_eq!(rejected.outcome, Outcome::Rejected(DeliveryError::TimedOut));
    assert_eq!(renderer.applied().unwrap().version().revision, 2);
    assert_eq!(delivery.expire(deadline), Some(stamp));
    assert_eq!(delivery.live(), LiveState::Unknown);
    assert_eq!(delivery.last_confirmed(), Some(spec(2).version));
    assert!(!delivery.acknowledge(rejected, deadline));
    assert!(delivery.take_next().is_none());
    assert_eq!(
        delivery.submit(cue(15), Lane::Safety, now, deadline),
        Err(DeliveryError::Disconnected)
    );
    assert_eq!(delivery.counters().timed_out, 1);

    let mut renderer = RendererSession::new(EPOCH);
    assert_eq!(
        renderer
            .accept(command(1, 5, Lane::Cue, now), deadline)
            .outcome,
        Outcome::Rejected(DeliveryError::TimedOut)
    );
    assert!(renderer.pending().is_none());
}

#[test]
fn disconnected_receipt_invalidates_both_lanes_and_preserves_only_history() {
    for lanes in [[Lane::Cue, Lane::Safety], [Lane::Safety, Lane::Cue]] {
        let now = Instant::now();
        let mut delivery = Delivery::new(EPOCH);
        let mut renderer = RendererSession::new(EPOCH);
        submit(&mut delivery, 3, Lane::Cue, now);
        apply(&mut delivery, &mut renderer, now);
        let failed = submit(&mut delivery, 17, lanes[0], now);
        let other = submit(&mut delivery, 29, lanes[1], now);
        delivery.take_next().unwrap();
        delivery.take_next().unwrap();
        assert!(delivery.acknowledge(
            Acknowledgment {
                stamp: failed,
                outcome: Outcome::Rejected(DeliveryError::Disconnected),
            },
            now
        ));
        assert_eq!(delivery.live(), LiveState::Unknown);
        assert_eq!(delivery.last_confirmed(), Some(spec(3).version));
        assert!(delivery.pending.is_empty());
        assert!(!delivery.acknowledge(
            Acknowledgment {
                stamp: other,
                outcome: Outcome::Applied,
            },
            now
        ));
        for lane in lanes {
            assert_eq!(
                delivery.submit(cue(41), lane, now, now + Duration::from_secs(3)),
                Err(DeliveryError::Disconnected)
            );
        }
        assert_eq!(delivery.counters().rejected, 1);
    }
}

#[test]
fn disconnected_session_is_not_replayed_and_foreign_or_unsent_acks_are_ignored() {
    let now = Instant::now();
    let mut delivery = Delivery::new(EPOCH);
    let stamp = submit(&mut delivery, 13, Lane::Cue, now);
    assert!(!delivery.acknowledge(
        Acknowledgment {
            stamp,
            outcome: Outcome::Applied
        },
        now
    ));
    let command = delivery.take_next().unwrap();
    delivery.disconnect();
    assert!(!delivery.acknowledge(
        Acknowledgment {
            stamp,
            outcome: Outcome::Applied
        },
        now
    ));
    let fresh = Epoch(991);
    let mut next_delivery = Delivery::new(fresh);
    let mut renderer = RendererSession::new(fresh);
    assert!(next_delivery.take_next().is_none());
    assert_eq!(
        renderer.accept(command, now).outcome,
        Outcome::Rejected(DeliveryError::WrongEpoch)
    );
    assert!(!next_delivery.acknowledge(
        Acknowledgment {
            stamp,
            outcome: Outcome::Applied
        },
        now
    ));
    let next = submit(&mut next_delivery, 31, Lane::Cue, now);
    assert_eq!(next.sequence, 1);
    apply(&mut next_delivery, &mut renderer, now);
    assert_eq!(next_delivery.live(), LiveState::Confirmed(spec(31).version));
}

#[test]
fn renderer_backpressure_and_uncertain_stale_receipt_do_not_invent_live_state() {
    let now = Instant::now();
    let mut renderer = RendererSession::new(EPOCH);
    assert_eq!(
        renderer.accept(command(1, 3, Lane::Cue, now), now).outcome,
        Outcome::Accepted
    );
    assert_eq!(
        renderer.accept(command(2, 9, Lane::Cue, now), now).outcome,
        Outcome::Rejected(DeliveryError::Busy)
    );
    assert_eq!(
        renderer
            .accept(command(3, 27, Lane::Safety, now), now)
            .outcome,
        Outcome::Accepted
    );
    assert_eq!(renderer.pending.len(), 2);
    let mut delivery = Delivery::new(EPOCH);
    let stamp = submit(&mut delivery, 3, Lane::Cue, now);
    delivery.take_next().unwrap();
    delivery.acknowledge(
        Acknowledgment {
            stamp,
            outcome: Outcome::Rejected(DeliveryError::Stale),
        },
        now,
    );
    assert_eq!(delivery.live(), LiveState::Unknown);
    assert_eq!(
        delivery.submit(cue(17), Lane::Cue, now, now + Duration::from_secs(1)),
        Err(DeliveryError::Disconnected)
    );
}

#[test]
fn preparation_failure_cannot_replace_delivered_scene_and_recovery_works() {
    let now = Instant::now();
    let mut delivery = Delivery::new(EPOCH);
    let mut renderer = RendererSession::new(EPOCH);
    submit(&mut delivery, 5, Lane::Cue, now);
    apply(&mut delivery, &mut renderer, now);
    let mut preparer = Preparer::new(CAPS).unwrap();
    let mut broken = spec(19);
    let directory = tempfile::tempdir().unwrap();
    broken.background = BackgroundSpec::Image(scene::ResourceRef {
        version: ContentVersion {
            id: 81,
            revision: 1,
        },
        path: directory.path().join("missing"),
        sha256: [0; 32],
    });
    for (candidate, successful) in [(broken, false), (spec(31), true)] {
        preparer
            .request(candidate, now, Duration::from_secs(3))
            .unwrap();
        let watchdog = Instant::now() + Duration::from_secs(5);
        loop {
            match preparer.poll(now) {
                Some(PreparationEvent::Ready { cue, .. }) => {
                    assert!(successful);
                    delivery
                        .submit(cue, Lane::Cue, now, now + Duration::from_secs(3))
                        .unwrap();
                    break;
                }
                Some(PreparationEvent::Failed { error, .. }) => {
                    assert!(!successful);
                    assert!(matches!(error, scene::PrepareError::MissingResource(_)));
                    break;
                }
                None => {
                    assert!(Instant::now() < watchdog);
                    std::thread::yield_now();
                }
            }
        }
        assert_eq!(renderer.applied().unwrap().version().revision, 5);
        assert_eq!(delivery.live(), LiveState::Confirmed(spec(5).version));
    }
    apply(&mut delivery, &mut renderer, now);
    assert_eq!(delivery.live(), LiveState::Confirmed(spec(31).version));
}

fn media(sequence: u64, action: MediaAction, now: Instant) -> Command {
    Command {
        payload: Payload::Media(action),
        ..command(sequence, 0, Lane::Transport, now)
    }
}
fn mask(sequence: u64, layer: Layer, now: Instant) -> Command {
    Command {
        payload: Payload::Mask(layer),
        ..command(sequence, 0, Lane::Safety, now)
    }
}

#[test]
fn a_mask_is_sent_and_applied_while_a_transport_command_awaits_its_receipt() {
    let now = Instant::now();
    let deadline = now + Duration::from_secs(3);
    let mut delivery = Delivery::new(EPOCH);
    let mut renderer = RendererSession::new(EPOCH);
    let pause = delivery
        .submit_media(MediaAction::Pause, now, deadline)
        .unwrap();
    let command = delivery.take_next().unwrap();
    assert_eq!(command.lane(), Lane::Transport);
    let accepted = renderer.accept(command, now);
    assert_eq!(accepted.outcome, Outcome::Accepted);
    assert!(delivery.acknowledge(accepted, now));
    // The Pause holds its slot until its terminal receipt, yet Black is
    // admitted at once, by both ends.
    assert_eq!(
        delivery.submit_media(MediaAction::Play, now, deadline),
        Err(DeliveryError::Busy)
    );
    let black = delivery.submit_mask(Layer::Black, now, deadline).unwrap();
    let accepted = renderer.accept(delivery.take_next().unwrap(), now);
    assert_eq!(accepted.outcome, Outcome::Accepted, "not Busy behind Pause");
    assert!(delivery.acknowledge(accepted, now));
    // The renderer presents the mask first; the Pause stays pending.
    let applied = renderer
        .present(now, |payload| {
            assert!(matches!(payload, Payload::Mask(Layer::Black)));
            Ok(())
        })
        .unwrap();
    assert_eq!((applied.stamp, applied.outcome), (black, Outcome::Applied));
    assert!(delivery.acknowledge(applied, now));
    assert_eq!(
        delivery.mask(),
        Some(Layer::Black),
        "lit on its own receipt"
    );
    assert!(
        delivery.is_accepted(pause),
        "the Pause is still unacknowledged"
    );
    let applied = renderer
        .present(now, |payload| {
            assert!(matches!(payload, Payload::Media(MediaAction::Pause)));
            Ok(())
        })
        .unwrap();
    assert_eq!((applied.stamp, applied.outcome), (pause, Outcome::Applied));
    assert!(delivery.acknowledge(applied, now));
    assert!(renderer.pending().is_none());
    assert_eq!(delivery.counters().applied, 2);
    assert_eq!(delivery.mask(), Some(Layer::Black));
}

#[test]
fn each_of_the_three_lanes_has_one_slot_that_a_flood_on_the_others_never_takes() {
    let now = Instant::now();
    let deadline = now + Duration::from_secs(3);
    let mut delivery = Delivery::new(EPOCH);
    submit(&mut delivery, 3, Lane::Cue, now);
    delivery
        .submit_media(MediaAction::Play, now, deadline)
        .unwrap();
    for _ in 0..1000 {
        assert_eq!(
            delivery.submit(cue(5), Lane::Cue, now, deadline),
            Err(DeliveryError::Busy)
        );
        assert_eq!(
            delivery.submit_media(MediaAction::Pause, now, deadline),
            Err(DeliveryError::Busy)
        );
    }
    let black = delivery.submit_mask(Layer::Black, now, deadline).unwrap();
    assert_eq!(black.sequence, 3, "only admission consumes a sequence");
    assert_eq!(
        delivery.submit_mask(Layer::Clear, now, deadline),
        Err(DeliveryError::Busy)
    );
    assert_eq!(delivery.counters().overloaded, 2001);
    // FIFO across lanes on the controller side.
    let lanes: Vec<_> = std::iter::from_fn(|| delivery.take_next())
        .map(|c| c.lane())
        .collect();
    assert_eq!(lanes, [Lane::Cue, Lane::Transport, Lane::Safety]);

    // The renderer also keeps one per lane: a second transport command is
    // Busy while the first is pending, and the mask is still admitted.
    let mut renderer = RendererSession::new(EPOCH);
    let outcome = |r: &mut RendererSession, c| r.accept(c, now).outcome;
    assert_eq!(
        outcome(&mut renderer, media(1, MediaAction::Play, now)),
        Outcome::Accepted
    );
    assert_eq!(
        outcome(&mut renderer, media(2, MediaAction::Pause, now)),
        Outcome::Rejected(DeliveryError::Busy)
    );
    assert_eq!(
        outcome(&mut renderer, command(3, 7, Lane::Cue, now)),
        Outcome::Accepted
    );
    assert_eq!(
        outcome(&mut renderer, mask(4, Layer::Black, now)),
        Outcome::Accepted
    );
    assert_eq!(renderer.pending.len(), 3);
}

#[test]
fn a_mask_goes_ahead_of_transport_but_transport_never_passes_a_slide() {
    let now = Instant::now();
    let order = |accepted: Vec<Command>| {
        let mut renderer = RendererSession::new(EPOCH);
        for command in accepted {
            assert_eq!(renderer.accept(command, now).outcome, Outcome::Accepted);
        }
        std::iter::from_fn(|| renderer.present(now, |_| Ok(())))
            .map(|ack| ack.stamp.sequence)
            .collect::<Vec<_>>()
    };
    // Transport, then a mask: the mask first.
    assert_eq!(
        order(vec![
            media(1, MediaAction::Pause, now),
            mask(2, Layer::Black, now)
        ]),
        [2, 1]
    );
    // Transport, mask, slide: the mask first, then the rest in order.
    assert_eq!(
        order(vec![
            media(1, MediaAction::Pause, now),
            mask(2, Layer::Black, now),
            command(3, 7, Lane::Cue, now)
        ]),
        [2, 1, 3]
    );
    // A slide accepted before the mask keeps both its places: the Pause
    // must reach the video applied when it was sent, and a mask does not
    // jump a slide (unchanged FIFO across Cue and Safety).
    assert_eq!(
        order(vec![
            media(1, MediaAction::Pause, now),
            command(2, 7, Lane::Cue, now),
            mask(3, Layer::Black, now)
        ]),
        [1, 2, 3]
    );
    // A slide on the Safety (replacement) lane never passes transport.
    assert_eq!(
        order(vec![
            media(1, MediaAction::Pause, now),
            command(2, 7, Lane::Safety, now)
        ]),
        [1, 2]
    );
    // `pending` names the command `present` takes.
    let mut renderer = RendererSession::new(EPOCH);
    renderer.accept(media(1, MediaAction::Play, now), now);
    renderer.accept(mask(2, Layer::Clear, now), now);
    assert_eq!(renderer.pending().unwrap().stamp().sequence, 2);
}

#[test]
fn the_transport_lane_is_ordered_on_its_own() {
    let now = Instant::now();
    let mut renderer = RendererSession::new(EPOCH);
    assert_eq!(
        renderer
            .accept(media(5, MediaAction::Pause, now), now)
            .outcome,
        Outcome::Accepted
    );
    // An older transport command is stale; an older mask or slide is not.
    assert_eq!(
        renderer
            .accept(media(4, MediaAction::Play, now), now)
            .outcome,
        Outcome::Rejected(DeliveryError::Stale)
    );
    assert_eq!(
        renderer.accept(mask(3, Layer::Black, now), now).outcome,
        Outcome::Accepted
    );
    assert_eq!(
        renderer
            .accept(media(5, MediaAction::Pause, now), now)
            .outcome,
        Outcome::Accepted,
        "a duplicate of a pending command is not queued twice"
    );
    while renderer.present(now, |_| Ok(())).is_some() {}
    assert_eq!(
        renderer
            .accept(media(5, MediaAction::Pause, now), now)
            .outcome,
        Outcome::Applied,
        "a duplicate of the applied command is not presented again"
    );
    assert!(renderer.pending().is_none());
    assert_eq!(
        renderer.accept(command(2, 7, Lane::Cue, now), now).outcome,
        Outcome::Accepted
    );
    // A fresh epoch for the renderer refuses the old session's transport.
    let mut fresh = RendererSession::new(Epoch(9));
    assert_eq!(
        fresh.accept(media(6, MediaAction::Play, now), now).outcome,
        Outcome::Rejected(DeliveryError::WrongEpoch)
    );
}

#[test]
fn a_lane_only_carries_its_own_payloads() {
    let now = Instant::now();
    let mut renderer = RendererSession::new(EPOCH);
    let on = |lane, payload| Command {
        payload,
        ..command(1, 0, lane, now)
    };
    for (sequence, wrong) in [
        on(Lane::Safety, Payload::Media(MediaAction::Pause)),
        on(Lane::Cue, Payload::Media(MediaAction::Pause)),
        on(Lane::Transport, Payload::Mask(Layer::Black)),
        on(Lane::Cue, Payload::Mask(Layer::Black)),
        on(Lane::Transport, Payload::Scene(cue(7))),
        on(Lane::Safety, Payload::Logo(cue(7))),
    ]
    .into_iter()
    .enumerate()
    {
        let lane = wrong.lane;
        let wrong = Command {
            stamp: Stamp {
                epoch: EPOCH,
                sequence: 10 + sequence as u64,
            },
            ..wrong
        };
        assert_eq!(
            renderer.accept(wrong, now).outcome,
            Outcome::Rejected(DeliveryError::RenderFailed),
            "{lane:?}"
        );
    }
    assert!(renderer.pending().is_none());
    assert_eq!(renderer.layer(), Layer::None);
    assert!(Lane::Transport.carries(&Payload::Media(MediaAction::Play)));
    assert!(Lane::Safety.carries(&Payload::Mask(Layer::Black)));
    assert!(Lane::Safety.carries(&Payload::Scene(cue(7))));
}

#[test]
#[should_panic(expected = "Transport lane cannot carry this payload")]
fn a_slide_cannot_be_submitted_on_the_transport_lane() {
    let now = Instant::now();
    let _ = Delivery::new(EPOCH).submit(cue(3), Lane::Transport, now, now + Duration::from_secs(3));
}

fn alerts(sequence: u64, now: Instant) -> Command {
    let list = AlertList {
        revision: sequence,
        extent: crate::scene::Extent {
            width: 640,
            height: 360,
        },
        look: Default::default(),
        nursery: Vec::new(),
        messages: Vec::new(),
        hidden: false,
        jump: None,
    };
    Command {
        payload: Payload::Alerts(Arc::new(list)),
        ..command(sequence, 0, Lane::Alerts, now)
    }
}

#[test]
fn alerts_never_hold_back_a_mask_or_a_slide_and_a_refused_list_keeps_the_last() {
    let now = Instant::now();
    let mut renderer = RendererSession::new(EPOCH);
    for command in [
        alerts(1, now),
        mask(2, Layer::Black, now),
        command(3, 7, Lane::Cue, now),
    ] {
        assert_eq!(renderer.accept(command, now).outcome, Outcome::Accepted);
    }
    let order: Vec<_> = std::iter::from_fn(|| renderer.present(now, |_| Ok(())))
        .map(|ack| ack.stamp.sequence)
        .collect();
    assert_eq!(order, [2, 1, 3]);
    renderer.accept(alerts(4, now), now);
    let refused = renderer.present(now, |_| Err(DeliveryError::RenderFailed));
    assert_eq!(
        refused.unwrap().outcome,
        Outcome::Rejected(DeliveryError::RenderFailed)
    );
    assert_eq!(renderer.alerts().unwrap().revision, 1);
    assert_eq!(renderer.applied().unwrap().version().revision, 7);
    // Alerts only travel on their own lane, and nothing else uses it.
    assert!(!Lane::Cue.carries(alerts(5, now).payload()));
    assert!(!Lane::Safety.carries(alerts(5, now).payload()));
    assert!(!Lane::Alerts.carries(&Payload::Mask(Layer::Black)));
    assert!(!Lane::Alerts.carries(&Payload::Scene(cue(7))));
}
