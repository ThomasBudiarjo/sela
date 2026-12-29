//! Command-sequence fuzzing of the output delivery protocol (M5-02).
//!
//! `delivery::Delivery` (the operator side) and `delivery::RendererSession`
//! (the renderer side) are driven over an adversarial wire that duplicates,
//! reorders, drops and forges commands and acknowledgments, lets deadlines
//! expire and fails frame submission: the conditions a crashed or stalled
//! renderer or a misbehaving transport produces.
//!
//! Model and invariants, checked after every step:
//! - never claim unconfirmed output: a `LiveState::Confirmed` scene, an
//!   acknowledged logo or mask is always one the renderer actually applied
//!   (a fresh session is unmasked by protocol, so `Layer::None` needs no
//!   application);
//! - disconnected means unknown: no live, logo or mask claim, every
//!   submission fails with `Disconnected` and nothing is left to take;
//! - one outstanding command per lane (`Busy` otherwise), an already
//!   expired deadline is refused (`TimedOut`);
//! - the renderer applies each command at most once and never applies a
//!   command whose lane already consumed a newer sequence;
//! - once the wires and queues are drained, the delivery state matches the
//!   renderer exactly (or the session is disconnected and claims nothing).
use super::config;
use crate::alerts::{AlertList, Look};
use crate::delivery::{
    Acknowledgment, Command, Delivery, DeliveryError, Epoch, Lane, LiveState, Outcome, Payload,
    RendererSession, Stamp,
};
use crate::masks::Layer;
use crate::playback::MediaAction;
use crate::scene::{self, BackgroundSpec, ContentVersion, Extent, RendererCapabilities, SceneSpec};
use proptest::prelude::*;
use proptest::sample::Index;
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

const EPOCH: Epoch = Epoch(0x5e1a);
const CAPS: RendererCapabilities = RendererCapabilities {
    max_texture_dimension: 4096,
};

fn cue(revision: u64) -> Arc<scene::PreparedCue> {
    let spec = SceneSpec {
        version: ContentVersion { id: 7, revision },
        extent: Extent {
            width: 640,
            height: 360,
        },
        background: BackgroundSpec::Color([9, 9, 9, 255]),
        text: None,
    };
    Arc::new(scene::prepare(spec, CAPS, &AtomicBool::new(false)).unwrap())
}

#[derive(Clone, Copy, Debug)]
enum Submit {
    Scene(u64),
    Logo(u64),
    Mask(Layer),
    Media(MediaAction),
    Alerts(u64),
}

/// An empty list: it takes every alert down.
fn alerts(revision: u64) -> Arc<AlertList> {
    Arc::new(AlertList {
        revision,
        extent: Extent {
            width: 640,
            height: 360,
        },
        look: Look::default(),
        nursery: Vec::new(),
        messages: Vec::new(),
        hidden: false,
        jump: None,
    })
}

#[derive(Clone, Debug)]
enum Act {
    /// Submit; the deadline is `ms` from now (0 is already expired).
    Submit(Submit, u16),
    /// The transport takes the next queued command onto the wire.
    Take,
    /// The wire duplicates a command in flight, at a new position.
    DupCmd(Index, Index),
    DropCmd(Index),
    /// The renderer takes a wire command and answers it.
    Accept(Index),
    /// Renderer-owned validation or capacity fails a wire command.
    RejectPrep(Index),
    RejectOverload(Index),
    /// Present the oldest prepared command; `fail` makes frame submission
    /// return an error.
    Present(bool),
    /// The wire duplicates an acknowledgment in flight, at a new position.
    DupAck(Index, Index),
    DropAck(Index),
    /// The operator receives a wire acknowledgment.
    Deliver(Index),
    /// A forged or replayed acknowledgment from another session or time.
    /// `Applied` is never forged: a renderer that acknowledges a command it
    /// did not apply is outside the threat model (a local, strictly decoded
    /// pipe), and delivery has no way to tell that ack from a real one.
    Forge(bool, u8, u8, u8),
    /// Time passes (deadlines expire).
    Advance(u16),
    Expire,
}

fn layer() -> impl Strategy<Value = Layer> {
    prop_oneof![
        Just(Layer::None),
        Just(Layer::Clear),
        Just(Layer::Black),
        Just(Layer::Logo),
    ]
}

fn submit() -> impl Strategy<Value = Submit> {
    prop_oneof![
        3 => (1u64..8).prop_map(Submit::Scene),
        1 => (1u64..8).prop_map(Submit::Logo),
        2 => layer().prop_map(Submit::Mask),
        1 => prop_oneof![
            Just(MediaAction::Play),
            Just(MediaAction::Pause),
            Just(MediaAction::Restart),
            Just(MediaAction::Stop),
            (0u64..9).prop_map(|s| MediaAction::Seek(Duration::from_secs(s)))
        ]
        .prop_map(Submit::Media),
        1 => (1u64..8).prop_map(Submit::Alerts),
    ]
}

fn act() -> impl Strategy<Value = Act> {
    prop_oneof![
        6 => (submit(), 0u16..1_500).prop_map(|(s, ms)| Act::Submit(s, ms)),
        6 => Just(Act::Take),
        2 => (any::<Index>(), any::<Index>()).prop_map(|(i, at)| Act::DupCmd(i, at)),
        1 => any::<Index>().prop_map(Act::DropCmd),
        6 => any::<Index>().prop_map(Act::Accept),
        1 => any::<Index>().prop_map(Act::RejectPrep),
        1 => any::<Index>().prop_map(Act::RejectOverload),
        4 => any::<bool>().prop_map(Act::Present),
        2 => (any::<Index>(), any::<Index>()).prop_map(|(i, at)| Act::DupAck(i, at)),
        1 => any::<Index>().prop_map(Act::DropAck),
        6 => any::<Index>().prop_map(Act::Deliver),
        2 => (any::<bool>(), any::<u8>(), any::<u8>(), any::<u8>())
            .prop_map(|(epoch, seq, outcome, error)| Act::Forge(epoch, seq, outcome, error)),
        4 => (0u16..2_000).prop_map(Act::Advance),
        1 => Just(Act::Expire),
    ]
}

fn forged(fresh_epoch: bool, sequence: u8, outcome: u8, error: u8) -> Acknowledgment {
    let stamp = Stamp {
        epoch: if fresh_epoch { EPOCH } else { Epoch(!0x5e1a) },
        sequence: u64::from(sequence),
    };
    let outcome = match outcome % 2 {
        0 => Outcome::Accepted,
        _ => Outcome::Rejected(match error % 7 {
            0 => DeliveryError::Busy,
            1 => DeliveryError::Disconnected,
            2 => DeliveryError::TimedOut,
            3 => DeliveryError::WrongEpoch,
            4 => DeliveryError::Stale,
            5 => DeliveryError::RenderFailed,
            _ => DeliveryError::SequenceExhausted,
        }),
    };
    Acknowledgment { stamp, outcome }
}

fn duplicate(command: &Command) -> Command {
    let payload = match command.payload() {
        Payload::Scene(cue) => Payload::Scene(cue.clone()),
        Payload::Logo(cue) => Payload::Logo(cue.clone()),
        Payload::Mask(layer) => Payload::Mask(*layer),
        Payload::Media(action) => Payload::Media(*action),
        Payload::Level(level) => Payload::Level(*level),
        Payload::Transitions(rows) => Payload::Transitions(*rows),
        Payload::Alerts(list) => Payload::Alerts(list.clone()),
    };
    Command::from_wire(command.stamp(), command.lane(), payload, command.deadline())
}

struct World {
    base: Instant,
    elapsed: Duration,
    delivery: Delivery,
    renderer: RendererSession,
    commands: Vec<Command>,
    acks: VecDeque<Acknowledgment>,
    /// Submitted stamps the operator still awaits a terminal answer for.
    outstanding: Vec<(Stamp, Lane)>,
    /// Every command the renderer has applied, in order.
    applied: Vec<(Stamp, Lane, String)>,
    log: Vec<String>,
}

impl World {
    fn new() -> Self {
        Self {
            base: Instant::now(),
            elapsed: Duration::ZERO,
            delivery: Delivery::new(EPOCH),
            renderer: RendererSession::new(EPOCH),
            commands: Vec::new(),
            acks: VecDeque::new(),
            outstanding: Vec::new(),
            applied: Vec::new(),
            log: Vec::new(),
        }
    }

    fn now(&self) -> Instant {
        self.base + self.elapsed
    }

    fn acked(&mut self, ack: Acknowledgment) {
        // Expiry runs before the ack itself is considered, so an ignored
        // ack can still disconnect.
        let handled = self.delivery.acknowledge(ack, self.now());
        if !self.delivery.is_connected() {
            self.outstanding.clear();
        } else if handled && ack.outcome != Outcome::Accepted {
            self.outstanding.retain(|(s, _)| *s != ack.stamp);
        }
    }

    fn describe(payload: &Payload) -> String {
        match payload {
            Payload::Scene(cue) => format!("scene {:?}", cue.version()),
            Payload::Logo(cue) => format!("logo {:?}", cue.version()),
            Payload::Mask(layer) => format!("mask {layer:?}"),
            Payload::Media(action) => format!("media {action:?}"),
            Payload::Level(level) => format!("level {level:?}"),
            Payload::Transitions(rows) => format!("transitions {rows:?}"),
            Payload::Alerts(list) => format!("alerts {}", list.revision),
        }
    }

    /// The protocol's safety claims hold in every reachable state.
    fn check(&self) {
        let context = || self.log.join("\n");
        let was_applied = |wanted: &str| self.applied.iter().any(|(_, _, what)| what == wanted);
        if let LiveState::Confirmed(version) = self.delivery.live() {
            assert!(
                was_applied(&format!("scene {version:?}")),
                "a live scene was never applied\n{}",
                context()
            );
        }
        if let Some(version) = self.delivery.logo() {
            assert!(
                was_applied(&format!("logo {version:?}")),
                "a live logo was never applied\n{}",
                context()
            );
        }
        if let Some(layer) = self.delivery.mask().filter(|layer| *layer != Layer::None) {
            assert!(
                was_applied(&format!("mask {layer:?}")),
                "a live mask was never applied\n{}",
                context()
            );
        }
        if !self.delivery.is_connected() {
            assert_eq!(self.delivery.live(), LiveState::Unknown);
            assert_eq!(self.delivery.mask(), None);
            assert_eq!(self.delivery.logo(), None);
            assert!(self.outstanding.is_empty(), "cleared on disconnect");
        }
        // Drained wires and queues: claims match the renderer exactly.
        if self.commands.is_empty()
            && self.acks.is_empty()
            && self.renderer.pending().is_none()
            && self.outstanding.is_empty()
            && self.delivery.is_connected()
        {
            match self.renderer.applied() {
                Some(cue) => assert_eq!(
                    self.delivery.live(),
                    LiveState::Confirmed(cue.version()),
                    "drained, so live is the renderer's scene\n{}",
                    context()
                ),
                None => assert_eq!(self.delivery.live(), LiveState::Unknown),
            }
            assert_eq!(self.delivery.mask(), Some(self.renderer.layer()));
            assert_eq!(
                self.delivery.logo(),
                self.renderer.logo().map(|cue| cue.version())
            );
        }
    }

    fn act(&mut self, act: &Act) {
        self.log.push(format!("{act:?}"));
        let now = self.now();
        match act {
            Act::Submit(what, ms) => {
                let deadline = now + Duration::from_millis(u64::from(*ms));
                let result = match what {
                    Submit::Scene(revision) => {
                        self.delivery
                            .submit(cue(*revision), Lane::Cue, now, deadline)
                    }
                    Submit::Logo(revision) => {
                        self.delivery.submit_logo(cue(*revision), now, deadline)
                    }
                    Submit::Mask(layer) => self.delivery.submit_mask(*layer, now, deadline),
                    Submit::Media(action) => self.delivery.submit_media(*action, now, deadline),
                    Submit::Alerts(revision) => {
                        self.delivery
                            .submit_alerts(alerts(*revision), now, deadline)
                    }
                };
                let lane = match what {
                    Submit::Scene(_) | Submit::Logo(_) => Lane::Cue,
                    Submit::Mask(_) => Lane::Safety,
                    Submit::Media(_) => Lane::Transport,
                    Submit::Alerts(_) => Lane::Alerts,
                };
                let busy = self.outstanding.iter().any(|(_, l)| *l == lane);
                match result {
                    Ok(stamp) => {
                        assert!(!busy, "a second outstanding {lane:?} was accepted");
                        assert!(*ms > 0, "an expired deadline was accepted");
                        assert!(self.delivery.is_connected());
                        self.outstanding.push((stamp, lane));
                    }
                    Err(error) => {
                        if !self.delivery.is_connected() {
                            assert_eq!(error, DeliveryError::Disconnected);
                        } else if *ms == 0 {
                            assert_eq!(error, DeliveryError::TimedOut);
                        } else {
                            assert!(busy && error == DeliveryError::Busy, "unexpected {error}");
                        }
                    }
                }
            }
            Act::Take => {
                let taken = self.delivery.take_next();
                if !self.delivery.is_connected() {
                    assert!(taken.is_none(), "nothing to take once disconnected");
                }
                if let Some(command) = taken {
                    self.commands.push(command);
                }
            }
            Act::DupCmd(i, at) if !self.commands.is_empty() => {
                let command = duplicate(&self.commands[i.index(self.commands.len())]);
                self.commands
                    .insert(at.index(self.commands.len() + 1), command);
            }
            Act::DropCmd(i) if !self.commands.is_empty() => {
                self.commands.remove(i.index(self.commands.len()));
            }
            Act::Accept(i) if !self.commands.is_empty() => {
                let command = self.commands.remove(i.index(self.commands.len()));
                let stamp = command.stamp();
                let ack = self.renderer.accept(command, now);
                if ack.outcome == Outcome::Applied {
                    // A redelivered command: applied once, acknowledged again.
                    assert!(
                        self.applied.iter().any(|(s, _, _)| *s == stamp),
                        "Applied for a command the renderer never applied"
                    );
                }
                self.acks.push_back(ack);
            }
            Act::RejectPrep(i) if !self.commands.is_empty() => {
                let command = self.commands.remove(i.index(self.commands.len()));
                self.acks.push_back(
                    self.renderer
                        .reject_preparation(command.stamp(), command.lane()),
                );
            }
            Act::RejectOverload(i) if !self.commands.is_empty() => {
                let command = self.commands.remove(i.index(self.commands.len()));
                self.acks.push_back(
                    self.renderer
                        .reject_overload(command.stamp(), command.lane()),
                );
            }
            Act::Present(fail) => {
                let before = self.renderer.pending().map(|command| {
                    (
                        command.stamp(),
                        command.lane(),
                        Self::describe(command.payload()),
                    )
                });
                if let Some(ack) = self.renderer.present(now, |_| {
                    if *fail {
                        Err(DeliveryError::RenderFailed)
                    } else {
                        Ok(())
                    }
                }) {
                    let (stamp, lane, what) = before.expect("present acks the front command");
                    assert_eq!(ack.stamp, stamp);
                    if ack.outcome == Outcome::Applied {
                        assert!(
                            !self.applied.iter().any(|(s, _, _)| *s == stamp),
                            "applied the same command twice"
                        );
                        assert!(
                            self.applied
                                .iter()
                                .filter(|(_, l, _)| *l == lane)
                                .all(|(s, _, _)| s.sequence < stamp.sequence),
                            "applied an older {lane:?} command over a newer one"
                        );
                        self.applied.push((stamp, lane, what));
                    }
                    self.acks.push_back(ack);
                }
            }
            Act::DupAck(i, at) if !self.acks.is_empty() => {
                let ack = self.acks[i.index(self.acks.len())];
                let position = at.index(self.acks.len() + 1).min(self.acks.len());
                self.acks.insert(position, ack);
            }
            Act::DropAck(i) if !self.acks.is_empty() => {
                self.acks.remove(i.index(self.acks.len()));
            }
            Act::Deliver(i) if !self.acks.is_empty() => {
                let ack = self.acks.remove(i.index(self.acks.len())).unwrap();
                self.acked(ack);
            }
            Act::Forge(epoch, sequence, outcome, error) => {
                self.acked(forged(*epoch, *sequence, *outcome, *error));
            }
            Act::Advance(ms) => {
                self.elapsed += Duration::from_millis(u64::from(*ms));
            }
            Act::Expire => {
                if let Some(stamp) = self.delivery.expire(now) {
                    assert!(
                        self.outstanding.iter().any(|(s, _)| *s == stamp),
                        "expired a command that was not outstanding"
                    );
                    assert!(
                        !self.delivery.is_connected(),
                        "a missing terminal acknowledgment invalidates the session"
                    );
                }
                if !self.delivery.is_connected() {
                    self.outstanding.clear();
                }
            }
            _ => {}
        }
        self.check();
    }
}

proptest! {
    #![proptest_config(config(
        0x5e1a_0c22,
        256,
        "tests/fixtures/fuzz/delivery_state.proptest-regressions",
    ))]

    #[test]
    fn delivery_never_claims_unconfirmed_output(acts in proptest::collection::vec(act(), 1..120)) {
        let mut world = World::new();
        for act in &acts {
            world.act(act);
        }
        // Drain everything the wire still holds, then let the rest expire:
        // the final state is checked like every step.
        for _ in 0..32 {
            world.act(&Act::Take);
            if !world.commands.is_empty() {
                let command = world.commands.remove(0);
                let ack = world.renderer.accept(command, world.now());
                world.acks.push_back(ack);
            }
            world.act(&Act::Present(false));
            if let Some(ack) = world.acks.pop_front() {
                world.acked(ack);
            }
            world.check();
        }
        world.act(&Act::Advance(3_000));
        world.act(&Act::Expire);
    }
}
