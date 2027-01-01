//! Operator-side owner of one audience renderer process session. No GPUI types.
//! Spawning, pipe I/O and reaping run on threads; `poll` never blocks.
use crate::{
    alerts::{AlertList, Report},
    delivery::{
        Acknowledgment, Counters, Delivery, DeliveryError, Epoch, Lane, LiveState, Outcome, Stamp,
    },
    format::Margins,
    masks::{Layer, Submission, SubmissionState, Submissions, UNTAGGED},
    playback::{Level, MediaAction, MediaStatus},
    scene::{ContentVersion, Extent, PreparedCue, RendererCapabilities},
    transition::Transitions,
    transport::{Frame, PipeWorkers},
};
use std::{
    io,
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{
        Arc,
        mpsc::{self, Receiver, TryRecvError},
    },
    time::{Duration, Instant},
};

/// Native device and surface setup must finish within this bound.
pub const STARTUP: Duration = Duration::from_secs(15);
/// Each cue must reach a terminal acknowledgment within this bound.
pub const ACKNOWLEDGMENT: Duration = Duration::from_secs(3);
/// Inbound frames handled per poll, so a flood cannot monopolize the UI.
const FRAMES_PER_POLL: usize = 8;

/// Which child stream carries renderer frames; the other is left inherited.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stream {
    Stdout,
    Stderr,
}

pub struct Launch {
    pub command: Command,
    pub frames: Stream,
    /// Where this renderer's process id is kept between runs. A renderer
    /// outlives a crashed operator on purpose, so the next session finds it
    /// here and ends it once its own output is up (`previous`).
    pub pid_file: Option<PathBuf>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Loss {
    Spawn,
    StartupTimedOut,
    Exited,
    Protocol,
    Delivery(DeliveryError),
}

impl std::fmt::Display for Loss {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Spawn => f.write_str("Audience output could not be started"),
            Self::StartupTimedOut => f.write_str("Audience output did not become ready in time"),
            Self::Exited => f.write_str("Audience output process ended"),
            Self::Protocol => f.write_str("Audience output sent an invalid message"),
            Self::Delivery(error) => error.fmt(f),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Starting,
    Connected {
        extent: Extent,
        caps: RendererCapabilities,
    },
    /// Output state is unknown. A fresh session (new epoch) is required.
    Lost(Loss),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    NotConnected,
    WrongExtent,
}

type Spawned = io::Result<(Child, PipeWorkers, Option<PathBuf>)>;

/// One renderer session. Holds at most one cue awaiting acknowledgment and
/// one newer wanted cue; a later request replaces the unsent one, so rapid
/// input cannot apply an older scene after a newer one. Masks, the logo
/// image and video transport have their own slots with the same rule; masks
/// use the Safety lane and transport the Transport lane, so neither waits
/// for the other.
pub struct Supervisor {
    epoch: Epoch,
    status: Status,
    started: Instant,
    spawning: Option<Receiver<Spawned>>,
    /// Names a renderer of an earlier session; it stays named there until
    /// this one connects, so a failed start never loses track of it.
    pid_file: Option<PathBuf>,
    child: Option<Child>,
    pipes: Option<PipeWorkers>,
    delivery: Delivery,
    max_dimension: Option<u32>,
    wanted: Option<Arc<PreparedCue>>,
    in_flight: Option<(Stamp, ContentVersion)>,
    rejected: Option<(ContentVersion, DeliveryError)>,
    /// Ids of the scene requests above and their terminal receipts; unlike
    /// the reusable `ContentVersion`, an id names exactly one operator request.
    submissions: Submissions,
    wanted_mask: Option<Layer>,
    mask_in_flight: Option<(Stamp, Layer)>,
    mask_rejected: Option<(Layer, DeliveryError)>,
    wanted_logo: Option<Arc<PreparedCue>>,
    logo_in_flight: Option<(Stamp, ContentVersion)>,
    logo_rejected: Option<(ContentVersion, DeliveryError)>,
    /// Video transport (M2-03): one wanted and one in-flight command on the
    /// Transport lane, and the renderer's latest report.
    wanted_media: Option<MediaAction>,
    media_in_flight: Option<(Stamp, MediaAction)>,
    media_rejected: Option<(MediaAction, DeliveryError)>,
    media_status: Option<MediaStatus>,
    /// The loudness (M2-04), on the same lane. It has its own slot, so moving
    /// the volume never replaces a Pause still to be sent.
    wanted_level: Option<Level>,
    level_in_flight: Option<Stamp>,
    /// How pictures change (M0-07e), on the same lane too.
    wanted_transitions: Option<Transitions>,
    transitions_in_flight: Option<Stamp>,
    /// Alerts (M3-04): the newest wanted list, the one in flight on the
    /// Alerts lane and the renderer's latest report.
    wanted_alerts: Option<Arc<AlertList>>,
    alerts_in_flight: Option<(Stamp, u64)>,
    alerts_rejected: Option<(u64, DeliveryError)>,
    alert_report: Option<Report>,
    /// The output shares the operator's monitor (M1-03c): whether the renderer
    /// says it is in front, what was asked and by when it must answer, and
    /// what to ask next. `None` on a monitor of its own.
    front: Option<bool>,
    front_in_flight: Option<(bool, Instant)>,
    wanted_front: Option<bool>,
    /// To send once the renderer is ready (M1-16a).
    wanted_margins: Option<Margins>,
}

impl Supervisor {
    /// `launch` runs on a spawner thread with this session's fresh epoch.
    pub fn start(launch: impl FnOnce(Epoch) -> Launch + Send + 'static, now: Instant) -> Self {
        let epoch = fresh_epoch();
        let (sender, spawning) = mpsc::sync_channel(1);
        let spawned = std::thread::Builder::new()
            .name("sela-output-spawn".into())
            .spawn(move || {
                let result = spawn(launch(epoch));
                if let Err(mpsc::TrySendError::Disconnected(Ok((child, ..)))) =
                    sender.try_send(result)
                {
                    reap(child);
                }
            });
        let mut this = Self {
            epoch,
            status: Status::Starting,
            started: now,
            spawning: Some(spawning),
            pid_file: None,
            child: None,
            pipes: None,
            delivery: Delivery::new(epoch),
            max_dimension: None,
            wanted: None,
            in_flight: None,
            rejected: None,
            submissions: Submissions::default(),
            wanted_mask: None,
            mask_in_flight: None,
            mask_rejected: None,
            wanted_logo: None,
            logo_in_flight: None,
            logo_rejected: None,
            wanted_media: None,
            media_in_flight: None,
            media_rejected: None,
            media_status: None,
            wanted_level: None,
            level_in_flight: None,
            wanted_transitions: None,
            transitions_in_flight: None,
            wanted_alerts: None,
            alerts_in_flight: None,
            alerts_rejected: None,
            alert_report: None,
            front: None,
            front_in_flight: None,
            wanted_front: None,
            wanted_margins: None,
        };
        if spawned.is_err() {
            this.lose(Loss::Spawn);
        }
        this
    }

    pub fn epoch(&self) -> Epoch {
        self.epoch
    }
    pub fn status(&self) -> Status {
        self.status
    }
    /// Renderer-acknowledged scene. Unknown whenever the session is not intact.
    pub fn live(&self) -> LiveState {
        if matches!(self.status, Status::Connected { .. }) {
            self.delivery.live()
        } else {
            LiveState::Unknown
        }
    }
    /// Sent and awaiting a terminal acknowledgment.
    pub fn in_flight(&self) -> Option<ContentVersion> {
        self.in_flight.map(|(_, version)| version)
    }
    /// Requested but not yet sent because another cue is in flight.
    pub fn wanted(&self) -> Option<ContentVersion> {
        self.wanted.as_ref().map(|cue| cue.version())
    }
    pub fn counters(&self) -> Counters {
        self.delivery.counters()
    }
    /// Most recent renderer rejection; the prior scene remains applied.
    pub fn rejected(&self) -> Option<(ContentVersion, DeliveryError)> {
        self.rejected
    }

    /// Renderer-acknowledged mask layer. None whenever the session is not intact.
    pub fn mask(&self) -> Option<Layer> {
        if matches!(self.status, Status::Connected { .. }) {
            self.delivery.mask()
        } else {
            None
        }
    }
    /// Requested layer not yet acknowledged (wanted or in flight).
    pub fn mask_pending(&self) -> Option<Layer> {
        self.wanted_mask
            .or(self.mask_in_flight.map(|(_, layer)| layer))
    }
    pub fn mask_rejected(&self) -> Option<(Layer, DeliveryError)> {
        self.mask_rejected
    }
    /// Renderer-acknowledged logo image.
    pub fn logo(&self) -> Option<ContentVersion> {
        if matches!(self.status, Status::Connected { .. }) {
            self.delivery.logo()
        } else {
            None
        }
    }
    pub fn logo_pending(&self) -> Option<ContentVersion> {
        self.wanted_logo
            .as_ref()
            .map(|cue| cue.version())
            .or(self.logo_in_flight.map(|(_, version)| version))
    }
    /// Most recent logo rejection; the prior logo image remains in use.
    pub fn logo_rejected(&self) -> Option<(ContentVersion, DeliveryError)> {
        self.logo_rejected
    }

    /// The renderer's report about the confirmed live scene's video; `None`
    /// without one, or while the report is about another scene.
    pub fn media_status(&self) -> Option<MediaStatus> {
        let LiveState::Confirmed(live) = self.live() else {
            return None;
        };
        self.media_status.filter(|status| status.scene == live)
    }
    /// A transport command not yet acknowledged (wanted or in flight).
    pub fn media_pending(&self) -> Option<MediaAction> {
        self.wanted_media
            .or(self.media_in_flight.map(|(_, action)| action))
    }
    /// The most recent rejected transport command (no video applied, or
    /// the renderer refused it); the video keeps its state.
    pub fn media_rejected(&self) -> Option<(MediaAction, DeliveryError)> {
        self.media_rejected
    }
    /// Queues a transport command for the live video; a newer command
    /// replaces one not yet sent.
    pub fn set_media(&mut self, action: MediaAction, now: Instant) -> Result<(), Refusal> {
        if !matches!(self.status, Status::Connected { .. }) {
            return Err(Refusal::NotConnected);
        }
        self.media_rejected = None;
        self.wanted_media = Some(action);
        self.pump(now);
        Ok(())
    }

    /// How loud videos play from now on. Accepted while starting, like a mask.
    pub fn set_level(&mut self, level: Level, now: Instant) -> Result<(), Refusal> {
        if matches!(self.status, Status::Lost(_)) {
            return Err(Refusal::NotConnected);
        }
        self.wanted_level = Some(level);
        self.pump(now);
        Ok(())
    }

    /// How pictures change from now on. Accepted while starting, like a mask.
    pub fn set_transitions(&mut self, rows: Transitions, now: Instant) -> Result<(), Refusal> {
        if matches!(self.status, Status::Lost(_)) {
            return Err(Refusal::NotConnected);
        }
        self.wanted_transitions = Some(rows);
        self.pump(now);
        Ok(())
    }

    /// Replaces the alerts over the scene; a newer list replaces one not yet
    /// sent. The extent must equal the reported surface extent, like a cue.
    pub fn set_alerts(&mut self, list: Arc<AlertList>, now: Instant) -> Result<(), Refusal> {
        let Status::Connected { extent, .. } = self.status else {
            return Err(Refusal::NotConnected);
        };
        if list.extent != extent {
            return Err(Refusal::WrongExtent);
        }
        self.alerts_rejected = None;
        self.wanted_alerts = Some(list);
        self.pump(now);
        Ok(())
    }
    /// How far the renderer is with the list named in the report.
    pub fn alert_report(&self) -> Option<Report> {
        self.alert_report
    }
    /// The most recent refused list; the alerts before it stay up.
    pub fn alerts_rejected(&self) -> Option<(u64, DeliveryError)> {
        self.alerts_rejected
    }

    /// Whether the output covers the operator's own monitor; `None` when it
    /// has a monitor to itself, or is not connected.
    pub fn front(&self) -> Option<bool> {
        self.front
    }
    /// Puts the output in front of the operator window, or aside again. No
    /// slide in preparation delays it. Nothing with a monitor to itself.
    pub fn switch_front(&mut self, now: Instant) {
        let asked = self.front_in_flight.map(|(front, _)| front);
        if let Some(front) = self.wanted_front.or(asked).or(self.front) {
            self.wanted_front = Some(!front);
            self.pump(now);
        }
    }

    /// The margins around the picture. The renderer reports another surface when
    /// they change its size; what it shows stays until a picture of that size.
    pub fn set_margins(&mut self, margins: Margins) {
        if !matches!(self.status, Status::Lost(_)) {
            self.wanted_margins = Some(margins);
            self.send_margins();
        }
    }
    fn send_margins(&mut self) {
        if self.max_dimension.is_some()
            && let Some(margins) = self.wanted_margins.take()
        {
            self.post(Ok(Frame::margins(self.epoch, margins)));
        }
    }

    /// Accepted while starting, so the operator's masks carry into a new
    /// session; sent once the renderer reports its surface.
    pub fn set_mask(&mut self, layer: Layer, now: Instant) -> Result<(), Refusal> {
        if matches!(self.status, Status::Lost(_)) {
            return Err(Refusal::NotConnected);
        }
        self.wanted_mask = Some(layer);
        self.pump(now);
        Ok(())
    }

    /// Logo extent must equal the reported surface extent, like a cue.
    pub fn set_logo(&mut self, cue: Arc<PreparedCue>, now: Instant) -> Result<(), Refusal> {
        let Status::Connected { extent, .. } = self.status else {
            return Err(Refusal::NotConnected);
        };
        if cue.extent() != extent {
            return Err(Refusal::WrongExtent);
        }
        self.wanted_logo = Some(cue);
        self.pump(now);
        Ok(())
    }

    /// Cue extent must equal the reported surface extent.
    pub fn present(&mut self, cue: Arc<PreparedCue>, now: Instant) -> Result<(), Refusal> {
        self.present_submission(cue, UNTAGGED, now)
    }

    /// `present` for one operator request. Re-presenting the same submission
    /// (a refresh or retry of that request) forgets a receipt already recorded
    /// for it. An earlier presentation of the same request that is still in
    /// flight may still satisfy it; it shows the same slide.
    pub fn present_submission(
        &mut self,
        cue: Arc<PreparedCue>,
        submission: Submission,
        now: Instant,
    ) -> Result<(), Refusal> {
        let Status::Connected { extent, .. } = self.status else {
            return Err(Refusal::NotConnected);
        };
        if cue.extent() != extent {
            return Err(Refusal::WrongExtent);
        }
        // A fresh submission supersedes this version's earlier rejection;
        // its own terminal receipt will settle the report again.
        if self.rejected.is_some_and(|(v, _)| v == cue.version()) {
            self.rejected = None;
        }
        self.submissions.want(submission);
        self.wanted = Some(cue);
        self.pump(now);
        Ok(())
    }

    /// Where one operator request stands. A request still being prepared,
    /// replaced by a newer one, or lost with its session is `Waiting`: only
    /// a terminal receipt for exactly this submission settles it.
    pub fn submission(&self, submission: Submission) -> SubmissionState {
        self.submissions.state(submission)
    }

    /// Returns true when observable state changed.
    pub fn poll(&mut self, now: Instant) -> bool {
        let before = self.snapshot();
        self.poll_inner(now);
        before != self.snapshot()
    }

    fn snapshot(&self) -> impl PartialEq + use<> {
        (
            self.status,
            self.live(),
            self.in_flight(),
            self.wanted(),
            self.rejected,
            (self.mask(), self.mask_pending(), self.mask_rejected),
            (self.logo(), self.logo_pending(), self.logo_rejected),
            (
                self.media_status(),
                self.media_pending(),
                self.media_rejected,
            ),
            (self.alert_report, self.alerts_rejected),
            self.front,
        )
    }

    fn poll_inner(&mut self, now: Instant) {
        if matches!(self.status, Status::Lost(_)) {
            return;
        }
        if let Some(spawning) = &self.spawning {
            match spawning.try_recv() {
                Ok(Ok((child, pipes, pid_file))) => {
                    self.child = Some(child);
                    self.pipes = Some(pipes);
                    self.pid_file = pid_file;
                    self.spawning = None;
                }
                Ok(Err(_)) | Err(TryRecvError::Disconnected) => return self.lose(Loss::Spawn),
                Err(TryRecvError::Empty) => {}
            }
        }
        if self.status == Status::Starting && now.saturating_duration_since(self.started) >= STARTUP
        {
            return self.lose(Loss::StartupTimedOut);
        }
        for _ in 0..FRAMES_PER_POLL {
            let Some(pipes) = &self.pipes else { break };
            match pipes.poll() {
                Ok(Some(frame)) => {
                    if let Err(loss) = self.receive(frame, now) {
                        return self.lose(loss);
                    }
                }
                Ok(None) => break,
                Err(_) => return self.lose(Loss::Exited),
            }
        }
        if let Some(child) = &mut self.child
            && !matches!(child.try_wait(), Ok(None))
        {
            return self.lose(Loss::Exited);
        }
        // A renderer that hangs in front of the operator window must go.
        let silent = self.front_in_flight.is_some_and(|(_, due)| now >= due);
        if silent || self.delivery.expire(now).is_some() {
            return self.lose(Loss::Delivery(DeliveryError::TimedOut));
        }
        self.pump(now);
    }

    fn receive(&mut self, frame: Frame, now: Instant) -> Result<(), Loss> {
        if frame.is_ready() {
            let (epoch, max) = frame.into_ready().map_err(|_| Loss::Protocol)?;
            if epoch != self.epoch || self.max_dimension.is_some() || max == 0 {
                return Err(Loss::Protocol);
            }
            self.max_dimension = Some(max);
            // Before it reports its surface, which then has them already.
            self.send_margins();
        } else if frame.is_surface() {
            let (epoch, extent) = frame.into_surface().map_err(|_| Loss::Protocol)?;
            let max_texture_dimension = self.max_dimension.ok_or(Loss::Protocol)?;
            if epoch != self.epoch {
                return Err(Loss::Protocol);
            }
            self.status = Status::Connected {
                extent,
                caps: RendererCapabilities {
                    max_texture_dimension,
                },
            };
            // Only now: the old window stays up until this one can replace it.
            if let (Some(file), Some(child)) = (self.pid_file.take(), &self.child) {
                previous::hand_over(file, child.id(), self.epoch);
            }
            if self.wanted.as_ref().is_some_and(|w| w.extent() != extent) {
                self.wanted = None;
                self.submissions.drop_wanted();
            }
            if self
                .wanted_logo
                .as_ref()
                .is_some_and(|w| w.extent() != extent)
            {
                self.wanted_logo = None;
            }
            if self
                .wanted_alerts
                .as_ref()
                .is_some_and(|w| w.extent != extent)
            {
                self.wanted_alerts = None;
            }
        } else if frame.is_acknowledgment() {
            let ack = frame.into_acknowledgment().map_err(|_| Loss::Protocol)?;
            self.acknowledge(ack, now)?;
        } else if frame.is_status() {
            let (epoch, status) = frame.into_status().map_err(|_| Loss::Protocol)?;
            if epoch != self.epoch {
                return Err(Loss::Protocol);
            }
            self.media_status = Some(status);
        } else if frame.is_alert_report() {
            let (epoch, report) = frame.into_alert_report().map_err(|_| Loss::Protocol)?;
            if epoch != self.epoch {
                return Err(Loss::Protocol);
            }
            self.alert_report = Some(report);
        } else if frame.is_front() {
            let (epoch, front) = frame.into_front().map_err(|_| Loss::Protocol)?;
            if epoch != self.epoch {
                return Err(Loss::Protocol);
            }
            self.front = Some(front);
            self.front_in_flight = None;
        } else {
            return Err(Loss::Protocol);
        }
        Ok(())
    }

    fn acknowledge(&mut self, ack: Acknowledgment, now: Instant) -> Result<(), Loss> {
        if !self.delivery.acknowledge(ack, now) {
            return Err(Loss::Protocol);
        }
        if !self.delivery.is_connected() {
            let Outcome::Rejected(error) = ack.outcome else {
                return Err(Loss::Protocol);
            };
            return Err(Loss::Delivery(error));
        }
        if ack.outcome == Outcome::Accepted {
            return Ok(());
        }
        if let Some((stamp, version)) = self.in_flight
            && stamp == ack.stamp
        {
            self.in_flight = None;
            settle(&mut self.rejected, version, ack.outcome);
            self.submissions.receipt(ack.outcome == Outcome::Applied);
        } else if let Some((stamp, layer)) = self.mask_in_flight
            && stamp == ack.stamp
        {
            self.mask_in_flight = None;
            settle(&mut self.mask_rejected, layer, ack.outcome);
        } else if let Some((stamp, version)) = self.logo_in_flight
            && stamp == ack.stamp
        {
            self.logo_in_flight = None;
            settle(&mut self.logo_rejected, version, ack.outcome);
        } else if let Some((stamp, action)) = self.media_in_flight
            && stamp == ack.stamp
        {
            self.media_in_flight = None;
            settle(&mut self.media_rejected, action, ack.outcome);
        } else if self.level_in_flight == Some(ack.stamp) {
            self.level_in_flight = None;
        } else if self.transitions_in_flight == Some(ack.stamp) {
            self.transitions_in_flight = None;
        } else if let Some((stamp, revision)) = self.alerts_in_flight
            && stamp == ack.stamp
        {
            self.alerts_in_flight = None;
            settle(&mut self.alerts_rejected, revision, ack.outcome);
        }
        Ok(())
    }

    fn pump(&mut self, now: Instant) {
        if !matches!(self.status, Status::Connected { .. }) {
            return;
        }
        let deadline = now + ACKNOWLEDGMENT;
        if self.front_in_flight.is_none()
            && let Some(front) = self.wanted_front.take()
        {
            if !self.post(Ok(Frame::front(self.epoch, front))) {
                return;
            }
            self.front_in_flight = Some((front, deadline));
        }
        let logo_busy = self.wanted_logo.is_some() || self.logo_in_flight.is_some();
        // A Logo mask waits for the logo image so the renderer can draw it.
        if self.mask_in_flight.is_none()
            && !(self.wanted_mask == Some(Layer::Logo) && logo_busy)
            && let Some(layer) = self.wanted_mask.take()
        {
            match self.delivery.submit_mask(layer, now, deadline) {
                Ok(stamp) if self.send(now) => self.mask_in_flight = Some((stamp, layer)),
                Ok(_) => return,
                Err(error) => return self.lose(Loss::Delivery(error)),
            }
        }
        // Transport has its own lane: it neither waits for a mask nor holds
        // one back. Sent after a mask wanted at the same time.
        let transport_idle = self.media_in_flight.is_none()
            && self.level_in_flight.is_none()
            && self.transitions_in_flight.is_none();
        if transport_idle && let Some(action) = self.wanted_media.take() {
            match self.delivery.submit_media(action, now, deadline) {
                Ok(stamp) if self.send(now) => self.media_in_flight = Some((stamp, action)),
                Ok(_) => return,
                Err(error) => return self.lose(Loss::Delivery(error)),
            }
        } else if transport_idle && let Some(level) = self.wanted_level.take() {
            match self.delivery.submit_level(level, now, deadline) {
                Ok(stamp) if self.send(now) => self.level_in_flight = Some(stamp),
                Ok(_) => return,
                Err(error) => return self.lose(Loss::Delivery(error)),
            }
        } else if transport_idle && let Some(rows) = self.wanted_transitions.take() {
            match self.delivery.submit_transitions(rows, now, deadline) {
                Ok(stamp) if self.send(now) => self.transitions_in_flight = Some(stamp),
                Ok(_) => return,
                Err(error) => return self.lose(Loss::Delivery(error)),
            }
        }
        if self.alerts_in_flight.is_none()
            && let Some(list) = self.wanted_alerts.take()
        {
            let revision = list.revision;
            match self.delivery.submit_alerts(list, now, deadline) {
                Ok(stamp) if self.send(now) => self.alerts_in_flight = Some((stamp, revision)),
                Ok(_) => return,
                Err(error) => return self.lose(Loss::Delivery(error)),
            }
        }
        if self.in_flight.is_some() || self.logo_in_flight.is_some() {
            return;
        }
        if let Some(cue) = self.wanted_logo.take() {
            let version = cue.version();
            match self.delivery.submit_logo(cue, now, deadline) {
                Ok(stamp) if self.send(now) => self.logo_in_flight = Some((stamp, version)),
                Ok(_) => {}
                Err(error) => self.lose(Loss::Delivery(error)),
            }
        } else if let Some(cue) = self.wanted.take() {
            let version = cue.version();
            self.submissions.send();
            match self.delivery.submit(cue, Lane::Cue, now, deadline) {
                Ok(stamp) if self.send(now) => self.in_flight = Some((stamp, version)),
                Ok(_) => {}
                Err(error) => self.lose(Loss::Delivery(error)),
            }
        }
    }

    /// Sends the command just submitted; false (and the session lost) on failure.
    fn send(&mut self, now: Instant) -> bool {
        let command = self
            .delivery
            .take_next()
            .expect("submitted command is the only unsent one");
        self.post(Frame::command(&command, now))
    }

    fn post(&mut self, frame: io::Result<Frame>) -> bool {
        let sent = frame.and_then(|frame| {
            self.pipes
                .as_ref()
                .ok_or_else(|| io::ErrorKind::NotConnected.into())
                .and_then(|pipes| pipes.try_send(frame))
        });
        // The outbound queue holds more than every lane's capacity, so a full
        // queue means a stuck writer.
        if sent.is_err() {
            self.lose(Loss::Exited);
        }
        sent.is_ok()
    }

    fn lose(&mut self, loss: Loss) {
        crate::diagnostics::note(format!("output lost: {loss}"));
        self.status = Status::Lost(loss);
        self.delivery.disconnect();
        self.wanted = None;
        self.in_flight = None;
        self.submissions.lose();
        self.wanted_mask = None;
        self.mask_in_flight = None;
        self.wanted_logo = None;
        self.logo_in_flight = None;
        self.wanted_media = None;
        self.media_in_flight = None;
        self.media_status = None;
        self.wanted_level = None;
        self.level_in_flight = None;
        self.wanted_transitions = None;
        self.transitions_in_flight = None;
        self.wanted_alerts = None;
        self.alerts_in_flight = None;
        self.alert_report = None;
        self.front = None;
        self.front_in_flight = None;
        self.wanted_front = None;
        self.spawning = None;
        self.pipes = None;
        if let Some(child) = self.child.take() {
            reap(child);
        }
    }
}

impl Drop for Supervisor {
    fn drop(&mut self) {
        if let Some(child) = self.child.take() {
            reap(child);
        }
    }
}

fn spawn(launch: Launch) -> Spawned {
    let Launch {
        mut command,
        frames,
        pid_file,
    } = launch;
    command.stdin(Stdio::piped());
    match frames {
        Stream::Stdout => command.stdout(Stdio::piped()),
        Stream::Stderr => command.stderr(Stdio::piped()).stdout(Stdio::null()),
    };
    let mut child = command.spawn()?;
    let writer = child.stdin.take();
    let reader: Option<Box<dyn io::Read + Send>> = match frames {
        Stream::Stdout => child.stdout.take().map(|r| Box::new(r) as _),
        Stream::Stderr => child.stderr.take().map(|r| Box::new(r) as _),
    };
    let (Some(reader), Some(writer)) = (reader, writer) else {
        reap(child);
        return Err(io::ErrorKind::BrokenPipe.into());
    };
    match PipeWorkers::new(reader, writer) {
        Ok(pipes) => Ok((child, pipes, pid_file)),
        Err(error) => {
            reap(child);
            Err(error)
        }
    }
}

/// A renderer left behind by an earlier operator. It keeps its scene when its
/// controller dies, so a video and its sound go on with nothing to stop them.
///
/// The file holds the renderer's process id and its session epoch, which is on
/// its command line. Only a process that matches both is ended: ids are
/// recycled, and with the image name alone a stale file could reach the
/// running audience or the operator itself. No unsafe code.
pub mod previous {
    use crate::delivery::Epoch;
    use std::{
        path::{Path, PathBuf},
        process::{Command, Stdio},
    };

    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct Record {
        pub pid: u32,
        /// The epoch in hex, as `sela --audience` receives it.
        pub token: String,
    }

    pub fn read(path: &Path) -> Option<Record> {
        let text = std::fs::read_to_string(path).ok()?;
        let mut words = text.split_whitespace();
        let pid = words.next()?.parse().ok()?;
        let token = words.next()?.to_owned();
        Some(Record { pid, token })
    }

    /// A new renderer is up: `file` names it from now on, and whatever the
    /// file named before ends. Off the UI thread, as both touch the disk.
    pub(super) fn hand_over(file: PathBuf, current: u32, epoch: Epoch) {
        let started = std::thread::Builder::new()
            .name("sela-output-previous".into())
            .spawn(move || {
                let previous = read(&file);
                let record = format!("{current} {:x}", epoch.0);
                if let Err(error) = std::fs::write(&file, record) {
                    crate::diagnostics::note(format!("renderer id not kept: {}", error.kind()));
                }
                if let Some(previous) = previous {
                    end(&previous);
                }
            });
        if let Err(error) = started {
            crate::diagnostics::note(format!("old renderer left running: {error}"));
        }
    }

    /// Ends the process only if it is still that renderer.
    pub fn end(record: &Record) -> bool {
        let is_it = record.pid != std::process::id()
            && command_line(record.pid).is_some_and(|line| holds_token(&line, &record.token));
        if is_it {
            crate::diagnostics::note(format!(
                "ending the renderer left running as {}",
                record.pid
            ));
            kill(record.pid);
        }
        is_it
    }

    fn holds_token(command_line: &str, token: &str) -> bool {
        command_line
            .split(|c: char| c.is_whitespace() || c == '\0')
            .any(|word| word.trim_matches('"') == token)
    }

    fn quiet(mut command: Command) -> Command {
        command.stdin(Stdio::null()).stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        command
    }

    #[cfg(windows)]
    fn command_line(pid: u32) -> Option<String> {
        let query =
            format!("(Get-CimInstance Win32_Process -Filter 'ProcessId={pid}').CommandLine");
        let mut command = Command::new("powershell.exe");
        command.args(["-NoProfile", "-NonInteractive", "-Command", &query]);
        let output = quiet(command).output().ok()?;
        output
            .status
            .success()
            .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
    }

    #[cfg(not(windows))]
    fn command_line(pid: u32) -> Option<String> {
        let bytes = std::fs::read(format!("/proc/{pid}/cmdline")).ok()?;
        Some(String::from_utf8_lossy(&bytes).into_owned())
    }

    fn kill(pid: u32) {
        let id = pid.to_string();
        let mut command = if cfg!(windows) {
            let mut command = Command::new("taskkill");
            command.args(["/PID", &id, "/F"]);
            command
        } else {
            let mut command = Command::new("kill");
            command.args(["-9", &id]);
            command
        };
        command.stdout(Stdio::null());
        if let Err(error) = quiet(command).status() {
            crate::diagnostics::note(format!("old renderer left running: {}", error.kind()));
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_token_matches_a_whole_argument_only() {
            let windows = "\"C:\\sela.exe\" --audience abc123 secondary\r\n";
            assert!(holds_token(windows, "abc123"));
            assert!(!holds_token(windows, "abc12"));
            assert!(holds_token("sela\0--stage\0abc123\0window\0", "abc123"));
            assert!(!holds_token("", "abc123"));
        }

        #[test]
        fn a_damaged_or_missing_file_names_no_process() {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("audience.pid");
            assert_eq!(read(&path), None);
            for damaged in ["not a number", "42", ""] {
                std::fs::write(&path, damaged).unwrap();
                assert_eq!(read(&path), None, "{damaged}");
            }
            std::fs::write(&path, "42 abc\n").unwrap();
            assert_eq!(
                read(&path),
                Some(Record {
                    pid: 42,
                    token: "abc".into()
                })
            );
        }

        fn stranger() -> std::process::Child {
            let mut command = if cfg!(windows) {
                let mut command = Command::new("ping");
                command.args(["-n", "30", "127.0.0.1"]);
                command
            } else {
                let mut command = Command::new("sleep");
                command.arg("30");
                command
            };
            command.stdout(Stdio::null()).spawn().unwrap()
        }

        #[test]
        fn another_process_with_the_id_is_left_alone() {
            let mut child = stranger();
            let record = Record {
                pid: child.id(),
                token: "abc123".into(),
            };
            assert!(!end(&record));
            assert_eq!(child.try_wait().unwrap(), None, "still running");
            child.kill().unwrap();
            child.wait().unwrap();
        }

        #[test]
        fn this_process_is_never_ended() {
            let record = Record {
                pid: std::process::id(),
                token: "--exact".into(),
            };
            assert!(!end(&record));
        }

        #[test]
        fn a_process_that_is_gone_is_nothing_to_end() {
            let mut child = stranger();
            let pid = child.id();
            child.kill().unwrap();
            child.wait().unwrap();
            let token = "abc123".into();
            assert!(!end(&Record { pid, token }));
        }
    }
}

/// Terminal receipt for one slot: remember a rejection, forget it once that
/// same request later applies.
fn settle<T: PartialEq + Copy>(
    rejected: &mut Option<(T, DeliveryError)>,
    sent: T,
    outcome: Outcome,
) {
    if let Outcome::Rejected(error) = outcome {
        *rejected = Some((sent, error));
    } else if rejected.is_some_and(|(r, _)| r == sent) {
        *rejected = None;
    }
}

/// Kill and wait off the caller's thread; a wedged child cannot stall the UI.
fn reap(mut child: Child) {
    let _ = child.kill();
    let reaper = std::thread::Builder::new()
        .name("sela-output-reap".into())
        .spawn(move || {
            let _ = child.wait();
        });
    drop(reaper);
}

/// CPU-only, never zero; unique per process start and call.
fn fresh_epoch() -> Epoch {
    use sha2::{Digest, Sha256};
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let mut hash = Sha256::new();
    hash.update(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
            .to_le_bytes(),
    );
    hash.update(std::process::id().to_le_bytes());
    hash.update(COUNTER.fetch_add(1, Ordering::Relaxed).to_le_bytes());
    let value = u128::from_le_bytes(hash.finalize()[..16].try_into().unwrap());
    Epoch(value.max(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn epochs_are_fresh_and_nonzero() {
        let a = fresh_epoch();
        let b = fresh_epoch();
        assert_ne!(a, b);
        assert_ne!(a.0, 0);
    }

    #[test]
    fn failed_spawn_is_lost_and_refuses_cues() {
        let now = Instant::now();
        let mut output = Supervisor::start(
            |_| Launch {
                command: Command::new("sela-definitely-missing-audience-binary"),
                frames: Stream::Stdout,
                pid_file: None,
            },
            now,
        );
        let end = Instant::now() + Duration::from_secs(5);
        while output.status() == Status::Starting {
            assert!(Instant::now() < end, "spawn result must arrive");
            output.poll(Instant::now());
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(output.status(), Status::Lost(Loss::Spawn));
        assert_eq!(output.live(), LiveState::Unknown);
        let cue = PreparedCue::diagnostic_color(
            ContentVersion { id: 1, revision: 1 },
            Extent {
                width: 64,
                height: 64,
            },
            [0, 0, 0, 255],
            RendererCapabilities {
                max_texture_dimension: 64,
            },
        )
        .unwrap();
        assert_eq!(
            output.present(Arc::new(cue), Instant::now()),
            Err(Refusal::NotConnected)
        );
    }
}
