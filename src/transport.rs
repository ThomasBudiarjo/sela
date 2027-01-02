//! Bounded local pipe diagnostic. Version 1 colors and version 2 owned resources.
//! Blocking reads/writes belong to two workers, not the native frame thread.
use crate::{
    alerts::{
        self, AlertList, Backing, Corner, Display, Edge, Jump, Look, Message, Nursery, Report,
    },
    clocks::{self, Target, Timer},
    delivery::{Acknowledgment, Command, DeliveryError, Epoch, Lane, Outcome, Payload, Stamp},
    fonts::Face,
    format::Margins,
    i18n::Language,
    masks::Layer,
    output_place,
    playback::{AudioState, Clip, Level, MediaAction, MediaStatus, PlayState},
    scene::{
        ContentVersion, Extent, Film, MAX_VIDEO_PATH, PreparedBackground, PreparedCue,
        RendererCapabilities, Sheet, VideoSource,
    },
    services::{self, Moment, Part},
    transition::Transitions,
};
use std::{
    io::{self, Read, Write},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender, TryRecvError},
    },
    time::{Duration, Instant},
};

pub const MAX_BUDGET_MS: u32 = 5_000;
const HEADER: usize = 8;
const COMMAND: u8 = 1;
const ACK: u8 = 2;
const READY: u8 = 3;
const SURFACE: u8 = 4;
/// Version 1 only: stamp, lane, budget, layer. Never waits for preparation.
const MASK: u8 = 5;
/// Version 2 only: same body as an owned-resource COMMAND, aimed at the logo.
const LOGO: u8 = 6;
/// Version 2 only: owned-resource metadata and background, then a stage panel
/// (M3-02). Decodes to a stage cue, which only a stage renderer accepts.
const STAGE: u8 = 7;
/// Version 1 only: stamp, lane, budget, action and its value: the place of a
/// Seek in milliseconds, the percent of a Level and whether it is muted, else
/// 0 (M2-03, M2-04). Like MASK, never waits for preparation; always on the Transport lane (byte 2).
const MEDIA: u8 = 8;
/// The action byte of a Level in MEDIA.
const LEVEL: u8 = 5;
/// Version 1 only, renderer to operator: the applied scene's video state
/// (M2-03). Best effort, latest wins; never a receipt.
const STATUS: u8 = 9;
/// Version 2 only: stamp, lane, budget, then the whole alert list (M3-04).
/// Always on the Alerts lane (byte 3); a stage renderer refuses it.
const ALERTS: u8 = 10;
/// Version 1 only, renderer to operator: how far the alerts are. Best effort,
/// latest wins, like STATUS.
const ALERT_REPORT: u8 = 11;
/// Version 1 only: stamp, lane, budget and the four transitions (M0-07e). Like
/// MEDIA, never waits for preparation; always on the Transport lane.
const TRANSITIONS: u8 = 12;
/// Version 1 only, both ways, and only where the output shares the operator's
/// monitor (M1-03c): in front of the operator window or aside. No command and
/// on no lane, so nothing holds it back; the renderer answers with its own.
const FRONT: u8 = 13;
/// Version 1 only, operator to renderer (M1-16a): the margins around the picture.
/// No command and on no lane; a surface report follows when they change its size.
const MARGINS: u8 = 14;
/// Every text at its bound fits (8 x 200 and 8 x 12 characters of 4 bytes),
/// with the styles, timers and fonts of the messages.
const MAX_ALERT_BODY: usize = 16 * 1024 + alerts::MAX_FACE_BYTES;
const MAX_BODY: usize = 65;
/// The fields beside the resources: the marks of a text take the most.
pub const MAX_RESOURCE_BODY: usize =
    crate::scene::MAX_SCENE_BYTES + 640 + 8 * crate::scene::MAX_MARKED_NUMBERS;

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "Invalid cue protocol frame")
}
fn length(kind: u8) -> io::Result<usize> {
    match kind {
        COMMAND => Ok(65),
        ACK => Ok(25),
        READY => Ok(20),
        SURFACE => Ok(24),
        MASK => Ok(30),
        MEDIA => Ok(38),
        STATUS => Ok(50),
        ALERT_REPORT => Ok(38),
        TRANSITIONS => Ok(29 + Transitions::BYTES),
        FRONT => Ok(17),
        MARGINS => Ok(24),
        _ => Err(invalid()),
    }
}

/// Bounded owned wire value; no native Rust layouts cross the pipe. Resource
/// allocation follows a checked declaration. Read/construct on workers only.
pub struct Frame {
    bytes: Vec<u8>,
    len: usize,
    // Receiver-local metadata, NEVER serialized. Includes inbound channel delay
    // in the renderer's relative budget without transferring Instant layouts.
    received_at: Option<Instant>,
}
impl Frame {
    fn new(kind: u8) -> Self {
        let body = length(kind).expect("internal frame kind");
        let mut bytes = vec![0; HEADER + MAX_BODY];
        bytes[..4].copy_from_slice(b"SCUE");
        bytes[4] = 1;
        bytes[5] = kind;
        bytes[6..8].copy_from_slice(&(body as u16).to_le_bytes());
        Self {
            bytes,
            len: HEADER + body,
            received_at: None,
        }
    }
    pub fn read(mut reader: impl Read) -> io::Result<Self> {
        let mut bytes = [0; HEADER + MAX_BODY];
        reader.read_exact(&mut bytes[..HEADER])?;
        if &bytes[..4] != b"SCUE" {
            return Err(invalid());
        }
        if bytes[4] == 2 {
            if !matches!(bytes[5], COMMAND | LOGO | STAGE | ALERTS) || bytes[6..8] != [0, 0] {
                return Err(invalid());
            }
            let received_at = Instant::now();
            let mut size = [0; 4];
            reader.read_exact(&mut size)?;
            let size = u32::from_le_bytes(size) as usize;
            let bounds = match bytes[5] {
                ALERTS => 29..=MAX_ALERT_BODY,
                _ => 67..=MAX_RESOURCE_BODY,
            };
            if !bounds.contains(&size) {
                return Err(invalid());
            }
            let mut owned = vec![0; HEADER + size];
            owned[..HEADER].copy_from_slice(&bytes[..HEADER]);
            reader.read_exact(&mut owned[HEADER..])?;
            return Ok(Self {
                bytes: owned,
                len: HEADER + size,
                received_at: Some(received_at),
            });
        }
        if bytes[4] != 1 {
            return Err(invalid());
        }
        let body = length(bytes[5])?;
        if usize::from(u16::from_le_bytes(bytes[6..8].try_into().unwrap())) != body {
            return Err(invalid());
        }
        reader.read_exact(&mut bytes[HEADER..HEADER + body])?;
        Ok(Self {
            bytes: bytes.to_vec(),
            len: HEADER + body,
            received_at: Some(Instant::now()),
        })
    }
    pub fn write(&self, mut writer: impl Write) -> io::Result<()> {
        writer.write_all(&self.bytes[..HEADER])?;
        if self.bytes[4] == 2 {
            writer.write_all(&((self.len - HEADER) as u32).to_le_bytes())?;
        }
        writer.write_all(&self.bytes[HEADER..self.len])?;
        writer.flush()
    }
    /// Refuses a command whose lane the receiving side would refuse.
    pub fn command(command: &Command, now: Instant) -> io::Result<Self> {
        let frame = Self::command_frame(command, now)?;
        frame.command_lane()?;
        Ok(frame)
    }
    fn command_frame(command: &Command, now: Instant) -> io::Result<Self> {
        let cue = match command.payload() {
            Payload::Mask(layer) => return Self::mask(command, *layer, now),
            Payload::Media(action) => {
                let (code, value) = match action {
                    MediaAction::Play => (0, 0),
                    MediaAction::Pause => (1, 0),
                    MediaAction::Restart => (2, 0),
                    MediaAction::Stop => (3, 0),
                    MediaAction::Seek(place) => {
                        (4, u64::try_from(place.as_millis()).map_err(|_| invalid())?)
                    }
                };
                return Self::media(command, code, value, now);
            }
            Payload::Level(level) => {
                let value = u64::from(level.percent.min(100)) | u64::from(level.muted) << 8;
                return Self::media(command, LEVEL, value, now);
            }
            Payload::Transitions(rows) => return Self::transitions(command, *rows, now),
            Payload::Alerts(list) => return Self::alerts(command, list, now),
            Payload::Logo(cue) => return Self::resource_command(command, cue, LOGO, now),
            Payload::Scene(cue) if cue.stage().is_some() => {
                return Self::resource_command(command, cue, STAGE, now);
            }
            Payload::Scene(cue) => cue,
        };
        if cue.text().is_some()
            || cue.footer().is_some()
            || cue.sheets().iter().any(Option::is_some)
            || cue.film().is_some()
            || matches!(
                cue.background(),
                PreparedBackground::Image { .. } | PreparedBackground::Video { .. }
            )
        {
            return Self::resource_command(command, cue, COMMAND, now);
        }
        let PreparedBackground::Color(color) = cue.background() else {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "Image transport not implemented",
            ));
        };
        if color[3] != 255 {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "Alpha transport not implemented",
            ));
        }
        let budget = budget(command, now)?;
        let mut f = Self::new(COMMAND);
        let b = &mut f.bytes[HEADER..];
        put_stamp(b, command.stamp());
        b[24] = lane_byte(command.lane());
        b[25..29].copy_from_slice(&budget.to_le_bytes());
        let v = cue.version();
        b[29..45].copy_from_slice(&v.id.to_le_bytes());
        b[45..53].copy_from_slice(&v.revision.to_le_bytes());
        let extent = cue.extent();
        b[53..57].copy_from_slice(&extent.width.to_le_bytes());
        b[57..61].copy_from_slice(&extent.height.to_le_bytes());
        b[61..65].copy_from_slice(color);
        Ok(f)
    }
    fn mask(command: &Command, layer: Layer, now: Instant) -> io::Result<Self> {
        let budget = budget(command, now)?;
        let mut f = Self::new(MASK);
        let b = &mut f.bytes[HEADER..];
        put_stamp(b, command.stamp());
        b[24] = lane_byte(command.lane());
        b[25..29].copy_from_slice(&budget.to_le_bytes());
        b[29] = match layer {
            Layer::None => 0,
            Layer::Clear => 1,
            Layer::Black => 2,
            Layer::Logo => 3,
        };
        Ok(f)
    }
    fn media(command: &Command, code: u8, value: u64, now: Instant) -> io::Result<Self> {
        let budget = budget(command, now)?;
        let mut f = Self::new(MEDIA);
        let b = &mut f.bytes[HEADER..];
        put_stamp(b, command.stamp());
        b[24] = lane_byte(command.lane());
        b[25..29].copy_from_slice(&budget.to_le_bytes());
        b[29] = code;
        b[30..38].copy_from_slice(&value.to_le_bytes());
        Ok(f)
    }
    fn transitions(command: &Command, rows: Transitions, now: Instant) -> io::Result<Self> {
        if !rows.is_valid() {
            return Err(invalid());
        }
        let budget = budget(command, now)?;
        let mut f = Self::new(TRANSITIONS);
        let b = &mut f.bytes[HEADER..];
        put_stamp(b, command.stamp());
        b[24] = lane_byte(command.lane());
        b[25..29].copy_from_slice(&budget.to_le_bytes());
        b[29..29 + Transitions::BYTES].copy_from_slice(&rows.to_bytes());
        Ok(f)
    }
    fn alerts(command: &Command, list: &AlertList, now: Instant) -> io::Result<Self> {
        if !list.is_valid() {
            return Err(invalid());
        }
        let budget = budget(command, now)?;
        let mut f = Self::new(COMMAND);
        f.bytes[4] = 2;
        f.bytes[5] = ALERTS;
        f.bytes[6..8].fill(0);
        f.bytes.truncate(HEADER + 29);
        let b = &mut f.bytes[HEADER..];
        put_stamp(b, command.stamp());
        b[24] = lane_byte(command.lane());
        b[25..29].copy_from_slice(&budget.to_le_bytes());
        put_alerts(&mut f.bytes, list);
        f.len = f.bytes.len();
        Ok(f)
    }
    /// How far the renderer is with the alerts (renderer epoch first).
    pub fn alert_report(epoch: Epoch, report: Report) -> Self {
        let mut f = Self::new(ALERT_REPORT);
        let b = &mut f.bytes[HEADER..];
        b[..16].copy_from_slice(&epoch.0.to_le_bytes());
        b[16..24].copy_from_slice(&report.revision.to_le_bytes());
        b[24..28].copy_from_slice(&report.current.to_le_bytes());
        b[28] = report.expired;
        b[29..37].copy_from_slice(&report.done);
        b[37] = report.over;
        f
    }
    pub fn is_alert_report(&self) -> bool {
        self.bytes[4] == 1 && self.bytes[5] == ALERT_REPORT
    }
    pub fn into_alert_report(self) -> io::Result<(Epoch, Report)> {
        if !self.is_alert_report() {
            return Err(invalid());
        }
        let b = &self.bytes[HEADER..];
        Ok((
            Epoch(u128::from_le_bytes(b[..16].try_into().unwrap())),
            Report {
                revision: u64::from_le_bytes(b[16..24].try_into().unwrap()),
                current: u32::from_le_bytes(b[24..28].try_into().unwrap()),
                expired: b[28],
                done: b[29..37].try_into().unwrap(),
                over: b[37],
            },
        ))
    }
    /// The renderer's video report for the operator (renderer epoch first).
    pub fn status(epoch: Epoch, status: MediaStatus) -> Self {
        let mut f = Self::new(STATUS);
        let b = &mut f.bytes[HEADER..];
        b[..16].copy_from_slice(&epoch.0.to_le_bytes());
        b[16..32].copy_from_slice(&status.scene.id.to_le_bytes());
        b[32..40].copy_from_slice(&status.scene.revision.to_le_bytes());
        b[40] = match status.state {
            PlayState::Primed => 0,
            PlayState::Playing => 1,
            PlayState::Paused => 2,
            PlayState::Ended => 3,
            PlayState::Failed => 4,
        };
        let millis = |d: Duration| d.as_millis().min(u128::from(u32::MAX - 1)) as u32;
        b[41..45].copy_from_slice(&millis(status.position).to_le_bytes());
        // 0 means unknown; a known duration is at least 1 ms on the wire.
        let duration = status.duration.map_or(0, |d| millis(d).max(1));
        b[45..49].copy_from_slice(&duration.to_le_bytes());
        b[49] = match status.audio {
            AudioState::None => 0,
            AudioState::Playing => 1,
            AudioState::NoDevice => 2,
            AudioState::Failed => 3,
        };
        f
    }
    pub fn into_status(self) -> io::Result<(Epoch, MediaStatus)> {
        if !self.is_status() {
            return Err(invalid());
        }
        let b = &self.bytes[HEADER..];
        let state = match b[40] {
            0 => PlayState::Primed,
            1 => PlayState::Playing,
            2 => PlayState::Paused,
            3 => PlayState::Ended,
            4 => PlayState::Failed,
            _ => return Err(invalid()),
        };
        let u32_at = |at: usize| u32::from_le_bytes(b[at..at + 4].try_into().unwrap());
        let duration = u32_at(45);
        let audio = match b[49] {
            0 => AudioState::None,
            1 => AudioState::Playing,
            2 => AudioState::NoDevice,
            3 => AudioState::Failed,
            _ => return Err(invalid()),
        };
        Ok((
            Epoch(u128::from_le_bytes(b[..16].try_into().unwrap())),
            MediaStatus {
                scene: ContentVersion {
                    id: u128::from_le_bytes(b[16..32].try_into().unwrap()),
                    revision: u64::from_le_bytes(b[32..40].try_into().unwrap()),
                },
                state,
                position: Duration::from_millis(u64::from(u32_at(41))),
                duration: (duration > 0).then(|| Duration::from_millis(u64::from(duration))),
                audio,
            },
        ))
    }
    pub fn is_status(&self) -> bool {
        self.bytes[4] == 1 && self.bytes[5] == STATUS
    }
    fn resource_command(
        command: &Command,
        cue: &PreparedCue,
        kind: u8,
        now: Instant,
    ) -> io::Result<Self> {
        let budget = budget(command, now)?;
        let mut f = Self::new(COMMAND);
        f.bytes.reserve_exact(cue.resource_bytes() + 320);
        f.bytes[4] = 2;
        f.bytes[5] = kind;
        f.bytes[6..8].fill(0);
        f.bytes.truncate(HEADER + 61);
        let b = &mut f.bytes[HEADER..];
        put_stamp(b, command.stamp());
        b[24] = lane_byte(command.lane());
        b[25..29].copy_from_slice(&budget.to_le_bytes());
        b[29..45].copy_from_slice(&cue.version().id.to_le_bytes());
        b[45..53].copy_from_slice(&cue.version().revision.to_le_bytes());
        b[53..57].copy_from_slice(&cue.extent().width.to_le_bytes());
        b[57..61].copy_from_slice(&cue.extent().height.to_le_bytes());
        match cue.background() {
            PreparedBackground::Color(color) => {
                f.bytes.push(0);
                f.bytes.extend_from_slice(color);
            }
            PreparedBackground::Image {
                version,
                extent,
                rgba,
            } => {
                f.bytes.push(1);
                put_version(&mut f.bytes, *version);
                f.bytes.extend_from_slice(&extent.width.to_le_bytes());
                f.bytes.extend_from_slice(&extent.height.to_le_bytes());
                put_blob(&mut f.bytes, rgba);
            }
            PreparedBackground::Video { version, source } => {
                f.bytes.push(2);
                put_version(&mut f.bytes, *version);
                put_source(&mut f.bytes, source)?;
            }
        }
        if kind == STAGE {
            let Some(stage) = cue.stage() else {
                return Err(invalid());
            };
            put_stage(&mut f.bytes, stage);
        } else {
            // The lyrics text, then the copyright strip, each tag 0 (absent) or 2
            // (styled owned text; tag 1 was removed in M1-05g2).
            put_text(&mut f.bytes, cue.text());
            put_text(&mut f.bytes, cue.footer());
            // Then what the cue has besides, by rising tags: 1 the lyrics box,
            // 2 the elements behind the words, 3 those in front of them, 4 the
            // video among them.
            if let Some(insets) = cue.insets() {
                f.bytes.push(1);
                for side in [insets.left, insets.right, insets.top, insets.bottom] {
                    f.bytes.extend_from_slice(&side.to_le_bytes());
                }
            }
            for (tag, sheet) in (2..).zip(cue.sheets()) {
                let Some(sheet) = sheet else { continue };
                f.bytes.push(tag);
                put_sheet(&mut f.bytes, sheet);
            }
            if let Some(film) = cue.film() {
                f.bytes.push(4);
                put_source(&mut f.bytes, &film.source)?;
                let flags = [film.front, film.over.is_some()].map(u8::from);
                f.bytes.extend_from_slice(&flags);
                for side in [film.extent.width, film.extent.height] {
                    f.bytes.extend_from_slice(&side.to_le_bytes());
                }
                for number in film.back() {
                    f.bytes.extend_from_slice(&number.to_le_bytes());
                }
                for sheet in [&film.mask].into_iter().chain(&film.over) {
                    put_sheet(&mut f.bytes, sheet);
                }
            }
        }
        f.len = f.bytes.len();
        if f.len - HEADER > MAX_RESOURCE_BODY {
            return Err(invalid());
        }
        Ok(f)
    }
    fn is_command_kind(&self) -> bool {
        matches!(
            self.bytes[5],
            COMMAND | MASK | LOGO | STAGE | MEDIA | ALERTS | TRANSITIONS
        )
    }
    pub fn command_stamp(&self) -> io::Result<Stamp> {
        if !self.is_command_kind() {
            return Err(invalid());
        }
        let stamp = get_stamp(&self.bytes[HEADER..]);
        if stamp.sequence == 0 {
            return Err(invalid());
        }
        Ok(stamp)
    }
    pub fn command_lane(&self) -> io::Result<Lane> {
        if !self.is_command_kind() {
            return Err(invalid());
        }
        lane_of(self.bytes[5], self.bytes[HEADER + 24])
    }
    /// Masks and media commands carry no resources and bypass the
    /// renderer's preparation worker.
    pub fn is_mask(&self) -> bool {
        self.bytes[4] == 1 && matches!(self.bytes[5], MASK | MEDIA | TRANSITIONS)
    }
    /// Alerts are drawn on their own worker, so a slide in preparation and an
    /// alert never wait for each other.
    pub fn is_alerts(&self) -> bool {
        self.bytes[4] == 2 && self.bytes[5] == ALERTS
    }
    /// Relative budget starts after v1 read, or before v2 length/body transfer.
    /// Queue/preparation delay never restarts it; pre-header transit is excluded.
    /// Controller's original acknowledgment deadline bounds end-to-end uncertainty.
    pub fn into_command(self, now: Instant, caps: RendererCapabilities) -> io::Result<Command> {
        if !self.is_command_kind() {
            return Err(invalid());
        }
        let b = &self.bytes[HEADER..];
        let stamp = get_stamp(b);
        if stamp.sequence == 0 {
            return Err(invalid());
        }
        let lane = lane_of(self.bytes[5], b[24])?;
        let budget = u32::from_le_bytes(b[25..29].try_into().unwrap());
        if budget == 0 || budget > MAX_BUDGET_MS {
            return Err(invalid());
        }
        let deadline = self.received_at.unwrap_or(now) + Duration::from_millis(u64::from(budget));
        if self.bytes[5] == MASK {
            let layer = match b[29] {
                0 => Layer::None,
                1 => Layer::Clear,
                2 => Layer::Black,
                3 => Layer::Logo,
                _ => return Err(invalid()),
            };
            return Ok(Command::from_wire(
                stamp,
                lane,
                Payload::Mask(layer),
                deadline,
            ));
        }
        if self.bytes[5] == MEDIA {
            let value = u64::from_le_bytes(b[30..38].try_into().unwrap());
            let payload = match (b[29], value) {
                (0, 0) => Payload::Media(MediaAction::Play),
                (1, 0) => Payload::Media(MediaAction::Pause),
                (2, 0) => Payload::Media(MediaAction::Restart),
                (3, 0) => Payload::Media(MediaAction::Stop),
                (4, _) => Payload::Media(MediaAction::Seek(Duration::from_millis(value))),
                (LEVEL, 0..=0x1ff) if value & 0xff <= 100 => Payload::Level(Level {
                    percent: value as u8,
                    muted: value > 0xff,
                }),
                _ => return Err(invalid()),
            };
            return Ok(Command::from_wire(stamp, lane, payload, deadline));
        }
        if self.bytes[5] == TRANSITIONS {
            let rows = Transitions::from_bytes(&b[29..29 + Transitions::BYTES]);
            let payload = Payload::Transitions(rows.ok_or_else(invalid)?);
            return Ok(Command::from_wire(stamp, lane, payload, deadline));
        }
        if self.bytes[5] == ALERTS {
            let list = Reader(&b[29..self.len - HEADER]).alerts()?;
            if list.extent.width > caps.max_texture_dimension
                || list.extent.height > caps.max_texture_dimension
            {
                return Err(invalid());
            }
            return Ok(Command::from_wire(
                stamp,
                lane,
                Payload::Alerts(Arc::new(list)),
                deadline,
            ));
        }
        let version = ContentVersion {
            id: u128::from_le_bytes(b[29..45].try_into().unwrap()),
            revision: u64::from_le_bytes(b[45..53].try_into().unwrap()),
        };
        let extent = Extent {
            width: u32::from_le_bytes(b[53..57].try_into().unwrap()),
            height: u32::from_le_bytes(b[57..61].try_into().unwrap()),
        };
        let cue = if self.bytes[4] == 2 {
            let mut payload = Reader(&b[61..self.len - HEADER]);
            let background = match payload.byte()? {
                0 => PreparedBackground::Color(payload.take(4)?.try_into().unwrap()),
                1 => PreparedBackground::Image {
                    version: payload.version()?,
                    extent: Extent {
                        width: payload.u32()?,
                        height: payload.u32()?,
                    },
                    rgba: payload.blob(crate::scene::MAX_SCENE_BYTES)?.into(),
                },
                2 => PreparedBackground::Video {
                    version: payload.version()?,
                    source: payload.source()?,
                },
                _ => return Err(invalid()),
            };
            if self.bytes[5] == STAGE {
                let PreparedBackground::Color([r, g, b, _]) = background else {
                    return Err(invalid());
                };
                let (panel, font) = payload.stage()?;
                if !payload.0.is_empty() {
                    return Err(invalid());
                }
                PreparedCue::for_stage(version, extent, [r, g, b], panel, font, caps)
            } else {
                let text = payload.text()?;
                let footer = payload.text()?;
                let mut insets = None;
                let mut sheets = [None, None];
                let mut film = None;
                let mut last = 0;
                while !payload.0.is_empty() {
                    let tag = payload.byte()?;
                    if tag <= last {
                        return Err(invalid());
                    }
                    last = tag;
                    match tag {
                        1 => {
                            insets = Some(crate::scene::Insets {
                                left: payload.u32()?,
                                right: payload.u32()?,
                                top: payload.u32()?,
                                bottom: payload.u32()?,
                            });
                        }
                        2 | 3 => sheets[usize::from(tag - 2)] = Some(payload.sheet()?),
                        4 => film = Some(payload.film()?),
                        _ => return Err(invalid()),
                    }
                }
                let cue = PreparedCue::from_owned(version, extent, background, text, caps);
                let cue = match footer {
                    Some(footer) => cue.and_then(|cue| cue.with_footer(footer)),
                    None => cue,
                };
                let cue = match insets {
                    Some(insets) => cue.and_then(|cue| cue.with_insets(insets)),
                    None => cue,
                };
                cue.and_then(|cue| cue.with_sheets(sheets, film))
            }
        } else {
            PreparedCue::diagnostic_color(version, extent, b[61..65].try_into().unwrap(), caps)
        }
        .map_err(|_| invalid())?;
        let cue = Arc::new(cue);
        let payload = if self.bytes[5] == LOGO {
            Payload::Logo(cue)
        } else {
            Payload::Scene(cue)
        };
        Ok(Command::from_wire(stamp, lane, payload, deadline))
    }
    pub fn acknowledgment(ack: Acknowledgment) -> Self {
        let mut f = Self::new(ACK);
        put_stamp(&mut f.bytes[HEADER..], ack.stamp);
        f.bytes[HEADER + 24] = match ack.outcome {
            Outcome::Accepted => 0,
            Outcome::Applied => 1,
            Outcome::Rejected(DeliveryError::Busy) => 2,
            Outcome::Rejected(DeliveryError::Disconnected) => 3,
            Outcome::Rejected(DeliveryError::TimedOut) => 4,
            Outcome::Rejected(DeliveryError::WrongEpoch) => 5,
            Outcome::Rejected(DeliveryError::Stale) => 6,
            Outcome::Rejected(DeliveryError::RenderFailed) => 7,
            Outcome::Rejected(DeliveryError::SequenceExhausted) => 8,
        };
        f
    }
    pub fn into_acknowledgment(self) -> io::Result<Acknowledgment> {
        if self.bytes[5] != ACK {
            return Err(invalid());
        }
        let b = &self.bytes[HEADER..];
        let outcome = match b[24] {
            0 => Outcome::Accepted,
            1 => Outcome::Applied,
            2 => Outcome::Rejected(DeliveryError::Busy),
            3 => Outcome::Rejected(DeliveryError::Disconnected),
            4 => Outcome::Rejected(DeliveryError::TimedOut),
            5 => Outcome::Rejected(DeliveryError::WrongEpoch),
            6 => Outcome::Rejected(DeliveryError::Stale),
            7 => Outcome::Rejected(DeliveryError::RenderFailed),
            8 => Outcome::Rejected(DeliveryError::SequenceExhausted),
            _ => return Err(invalid()),
        };
        Ok(Acknowledgment {
            stamp: get_stamp(b),
            outcome,
        })
    }
    /// Renderer advertises its session only after native device/surface setup.
    pub fn ready(epoch: Epoch, max_dimension: u32) -> Self {
        let mut f = Self::new(READY);
        f.bytes[HEADER..HEADER + 16].copy_from_slice(&epoch.0.to_le_bytes());
        f.bytes[HEADER + 16..HEADER + 20].copy_from_slice(&max_dimension.to_le_bytes());
        f
    }
    pub fn into_ready(self) -> io::Result<(Epoch, u32)> {
        if self.bytes[5] != READY {
            return Err(invalid());
        }
        let b = &self.bytes[HEADER..];
        Ok((
            Epoch(u128::from_le_bytes(b[..16].try_into().unwrap())),
            u32::from_le_bytes(b[16..20].try_into().unwrap()),
        ))
    }
    /// Renderer's current surface extent, after Ready and on every change.
    /// Cues must match it exactly; this is not a presented-scene receipt.
    pub fn surface(epoch: Epoch, extent: Extent) -> Self {
        let mut f = Self::new(SURFACE);
        let b = &mut f.bytes[HEADER..];
        b[..16].copy_from_slice(&epoch.0.to_le_bytes());
        b[16..20].copy_from_slice(&extent.width.to_le_bytes());
        b[20..24].copy_from_slice(&extent.height.to_le_bytes());
        f
    }
    pub fn into_surface(self) -> io::Result<(Epoch, Extent)> {
        if self.bytes[5] != SURFACE {
            return Err(invalid());
        }
        let b = &self.bytes[HEADER..];
        let extent = Extent {
            width: u32::from_le_bytes(b[16..20].try_into().unwrap()),
            height: u32::from_le_bytes(b[20..24].try_into().unwrap()),
        };
        if extent.width == 0 || extent.height == 0 {
            return Err(invalid());
        }
        Ok((
            Epoch(u128::from_le_bytes(b[..16].try_into().unwrap())),
            extent,
        ))
    }
    pub fn front(epoch: Epoch, front: bool) -> Self {
        let mut f = Self::new(FRONT);
        let b = &mut f.bytes[HEADER..];
        b[..16].copy_from_slice(&epoch.0.to_le_bytes());
        b[16] = front.into();
        f
    }
    pub fn into_front(self) -> io::Result<(Epoch, bool)> {
        if !self.is_front() {
            return Err(invalid());
        }
        let b = &self.bytes[HEADER..];
        let front = match b[16] {
            0 => false,
            1 => true,
            _ => return Err(invalid()),
        };
        Ok((
            Epoch(u128::from_le_bytes(b[..16].try_into().unwrap())),
            front,
        ))
    }
    pub fn margins(epoch: Epoch, margins: Margins) -> Self {
        let mut f = Self::new(MARGINS);
        let b = &mut f.bytes[HEADER..];
        b[..16].copy_from_slice(&epoch.0.to_le_bytes());
        for (at, side) in output_place::sides(margins).into_iter().enumerate() {
            b[16 + at * 2..18 + at * 2].copy_from_slice(&side.to_le_bytes());
        }
        f
    }
    pub fn into_margins(self) -> io::Result<(Epoch, Margins)> {
        if !self.is_margins() {
            return Err(invalid());
        }
        let b = &self.bytes[HEADER..];
        let sides = [16, 18, 20, 22].map(|at| u16::from_le_bytes([b[at], b[at + 1]]));
        Ok((
            Epoch(u128::from_le_bytes(b[..16].try_into().unwrap())),
            output_place::margins(sides).ok_or_else(invalid)?,
        ))
    }
    pub fn is_margins(&self) -> bool {
        self.bytes[4] == 1 && self.bytes[5] == MARGINS
    }
    pub fn is_front(&self) -> bool {
        self.bytes[4] == 1 && self.bytes[5] == FRONT
    }
    pub fn is_ready(&self) -> bool {
        self.bytes[4] == 1 && self.bytes[5] == READY
    }
    pub fn is_surface(&self) -> bool {
        self.bytes[4] == 1 && self.bytes[5] == SURFACE
    }
    pub fn is_acknowledgment(&self) -> bool {
        self.bytes[4] == 1 && self.bytes[5] == ACK
    }
}
fn budget(command: &Command, now: Instant) -> io::Result<u32> {
    let budget = command
        .deadline()
        .saturating_duration_since(now)
        .as_millis();
    if budget == 0 || budget > u128::from(MAX_BUDGET_MS) {
        return Err(invalid());
    }
    Ok(budget as u32)
}
fn lane_byte(lane: Lane) -> u8 {
    match lane {
        Lane::Cue => 0,
        Lane::Safety => 1,
        Lane::Transport => 2,
        Lane::Alerts => 3,
    }
}
/// The lanes each command kind may use (`Lane::carries`). MEDIA moved from
/// Safety (1) to Transport (2) in M2-03; both ends build from one revision,
/// so a MEDIA frame with the old byte is refused like an unknown one.
fn lane_of(kind: u8, byte: u8) -> io::Result<Lane> {
    match (kind, byte) {
        (COMMAND | LOGO | STAGE, 0) => Ok(Lane::Cue),
        (COMMAND | MASK, 1) => Ok(Lane::Safety),
        (MEDIA | TRANSITIONS, 2) => Ok(Lane::Transport),
        (ALERTS, 3) => Ok(Lane::Alerts),
        _ => Err(invalid()),
    }
}
fn put_version(bytes: &mut Vec<u8>, version: ContentVersion) {
    bytes.extend_from_slice(&version.id.to_le_bytes());
    bytes.extend_from_slice(&version.revision.to_le_bytes());
}
fn put_blob(bytes: &mut Vec<u8>, blob: &[u8]) {
    bytes.extend_from_slice(&(blob.len() as u32).to_le_bytes());
    bytes.extend_from_slice(blob);
}
/// Aspect, repeat, clip, UTF-8 path.
fn put_source(bytes: &mut Vec<u8>, source: &VideoSource) -> io::Result<()> {
    let Some(path) = source.path.to_str().filter(|_| source.is_valid()) else {
        return Err(invalid());
    };
    bytes.extend_from_slice(&[source.aspect as u8, u8::from(source.repeat)]);
    bytes.extend_from_slice(&source.clip.to_bytes());
    put_blob(bytes, path.as_bytes());
    Ok(())
}
fn put_sheet(bytes: &mut Vec<u8>, sheet: &Sheet) {
    let extent = [sheet.extent.width, sheet.extent.height];
    for side in sheet.place.into_iter().chain(extent) {
        bytes.extend_from_slice(&side.to_le_bytes());
    }
    put_blob(bytes, &sheet.rgba);
}
struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn flag(&mut self) -> io::Result<bool> {
        match self.byte()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(invalid()),
        }
    }
    fn source(&mut self) -> io::Result<Arc<VideoSource>> {
        let aspect = match self.byte()? {
            0 => crate::background::Aspect::Maintain,
            1 => crate::background::Aspect::Stretch,
            2 => crate::background::Aspect::Zoom,
            _ => return Err(invalid()),
        };
        Ok(Arc::new(VideoSource {
            aspect,
            repeat: self.flag()?,
            clip: Clip::from_bytes(self.take(Clip::BYTES)?).ok_or_else(invalid)?,
            path: self.string(MAX_VIDEO_PATH)?.into(),
        }))
    }
    fn film(&mut self) -> io::Result<Film> {
        let source = self.source()?;
        let (front, covered) = (self.flag()?, self.flag()?);
        let extent = Extent {
            width: self.u32()?,
            height: self.u32()?,
        };
        let mut back = [0.; 6];
        for number in &mut back {
            *number = f32::from_bits(self.u32()?);
        }
        let mask = self.sheet()?;
        let over = covered.then(|| self.sheet()).transpose()?;
        Ok(Film::new(source, front, extent, back, mask, over))
    }
    fn sheet(&mut self) -> io::Result<Sheet> {
        let place = [self.u32()?, self.u32()?, self.u32()?, self.u32()?];
        let extent = Extent {
            width: self.u32()?,
            height: self.u32()?,
        };
        let rgba = self.blob(crate::scene::MAX_SCENE_BYTES)?.into();
        Ok(Sheet {
            place,
            extent,
            rgba,
        })
    }
    fn take(&mut self, count: usize) -> io::Result<&'a [u8]> {
        if count > self.0.len() {
            return Err(invalid());
        }
        let (head, tail) = self.0.split_at(count);
        self.0 = tail;
        Ok(head)
    }
    fn byte(&mut self) -> io::Result<u8> {
        Ok(self.take(1)?[0])
    }
    fn u32(&mut self) -> io::Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn version(&mut self) -> io::Result<ContentVersion> {
        Ok(ContentVersion {
            id: u128::from_le_bytes(self.take(16)?.try_into().unwrap()),
            revision: u64::from_le_bytes(self.take(8)?.try_into().unwrap()),
        })
    }
    fn blob(&mut self, limit: usize) -> io::Result<&'a [u8]> {
        let size = self.u32()? as usize;
        if size > limit {
            return Err(invalid());
        }
        self.take(size)
    }
    /// A UTF-8 field of at most `limit` bytes.
    fn string(&mut self, limit: usize) -> io::Result<String> {
        std::str::from_utf8(self.blob(limit)?)
            .map(str::to_owned)
            .map_err(|_| invalid())
    }
    /// A stage panel and its face; see `put_stage`.
    #[allow(clippy::type_complexity)]
    fn stage(
        &mut self,
    ) -> io::Result<(crate::stage::StagePanel, (ContentVersion, Arc<[u8]>, u32))> {
        let flags = self.byte()?;
        if flags > 0b111 {
            return Err(invalid());
        }
        let version = self.version()?;
        let face_index = self.u32()?;
        let font: Arc<[u8]> = self.blob(crate::scene::MAX_SOURCE_BYTES)?.into();
        let limit = crate::stage::MAX_FIELD_BYTES;
        let panel = crate::stage::StagePanel {
            current_label: self.string(limit)?,
            current: self.string(limit)?,
            next_label: self.string(limit)?,
            next: self.string(limit)?,
            message: self.string(limit)?,
            show_next: flags & 2 != 0,
            clock: (flags & 1 != 0).then(|| self.stage_clock()).transpose()?,
            service: (flags & 4 != 0).then(|| self.interval()).transpose()?,
        };
        Ok((panel, (version, font, face_index)))
    }
    fn stage_clock(&mut self) -> io::Result<crate::stage::Clock> {
        Ok(crate::stage::Clock {
            corner: self.pick(&Corner::ALL)?,
            format: self.string(clocks::MAX_PATTERN * 4)?,
        })
    }
    fn interval(&mut self) -> io::Result<crate::stage::Interval> {
        let corner = self.pick(&Corner::ALL)?;
        let format = self.pick(&clocks::Format::ALL)?;
        let overrun = self.pick(&[false, true])?;
        let language = self.pick(&Language::ALL)?;
        let count = usize::from(self.byte()?);
        if count > services::MAX_SERVICES {
            return Err(invalid());
        }
        let service = |_| {
            Ok(services::Service {
                day: self.pick(&services::DAYS)?,
                start: self.u32()?,
                stop: self.u32()?,
            })
        };
        let list = (0..count).map(service).collect::<io::Result<_>>()?;
        Ok(crate::stage::Interval {
            services: services::Services { list, language },
            format,
            overrun,
            corner,
        })
    }
    /// The choice a byte stands for.
    fn pick<T: Copy>(&mut self, choices: &[T]) -> io::Result<T> {
        let at = usize::from(self.byte()?);
        choices.get(at).copied().ok_or_else(invalid)
    }
    /// The rest of an ALERTS body; see `put_alerts`.
    fn alerts(&mut self) -> io::Result<AlertList> {
        let revision = u64::from_le_bytes(self.take(8)?.try_into().unwrap());
        let extent = Extent {
            width: self.u32()?,
            height: self.u32()?,
        };
        let nursery = self.backing()?;
        let corner = *Corner::ALL
            .get(usize::from(self.byte()?))
            .ok_or_else(invalid)?;
        let message = self.backing()?;
        let edge = match self.byte()? {
            0 => Edge::Top,
            1 => Edge::Bottom,
            _ => return Err(invalid()),
        };
        let speed = self.byte()?;
        let hidden = match self.byte()? {
            0 => false,
            1 => true,
            _ => return Err(invalid()),
        };
        // Turn 0 is no jump.
        let (turn, id) = (self.u32()?, self.u32()?);
        let count = usize::from(self.byte()?);
        if count > alerts::MAX_NURSERY {
            return Err(invalid());
        }
        let mut calls = Vec::with_capacity(count);
        for _ in 0..count {
            let (id, millis) = (self.u32()?, self.u32()?);
            calls.push(Nursery {
                id,
                lifetime: (millis > 0).then(|| Duration::from_millis(u64::from(millis))),
                text: self.string(alerts::MAX_NURSERY_CHARS * 4)?,
            });
        }
        let count = usize::from(self.byte()?);
        if count > alerts::MAX_MESSAGES {
            return Err(invalid());
        }
        let mut faces = Vec::with_capacity(count);
        for _ in 0..count {
            let (version, index) = (self.version()?, self.u32()?);
            let bytes = self.blob(crate::scene::MAX_SOURCE_BYTES)?.into();
            faces.push(Face::received(bytes, index, version).ok_or_else(invalid)?);
        }
        let count = usize::from(self.byte()?);
        if count > alerts::MAX_MESSAGES {
            return Err(invalid());
        }
        let mut messages = Vec::with_capacity(count);
        for _ in 0..count {
            messages.push(Message {
                id: self.u32()?,
                // 0 is no end.
                passes: Some(self.byte()?).filter(|passes| *passes > 0),
                display: *Display::ALL
                    .get(usize::from(self.byte()?))
                    .ok_or_else(invalid)?,
                // 0 is the bundled bold face, else a place in `faces`.
                face: match usize::from(self.byte()?) {
                    0 => None,
                    at => Some(faces.get(at - 1).ok_or_else(invalid)?.clone()),
                },
                style: self.style()?,
                text: self.string(alerts::MAX_MESSAGE_CHARS * 4)?,
                // 0 is none, else a place in `timers`.
                until: self.byte()?.checked_sub(1),
                timers: self.timers()?,
            });
        }
        let list = AlertList {
            revision,
            extent,
            look: Look {
                nursery,
                corner,
                message,
                edge,
                speed,
            },
            nursery: calls,
            messages,
            hidden,
            jump: (turn > 0).then_some(Jump { turn, id }),
        };
        if !self.0.is_empty() || !list.is_valid() {
            return Err(invalid());
        }
        Ok(list)
    }
    /// The clocks and countdowns of one message; see `put_timer`.
    fn timers(&mut self) -> io::Result<Vec<Timer>> {
        let count = usize::from(self.byte()?);
        if count > alerts::MAX_TIMERS {
            return Err(invalid());
        }
        (0..count).map(|_| self.timer()).collect()
    }
    fn timer(&mut self) -> io::Result<Timer> {
        let target = match self.byte()? {
            0 => return Ok(Timer::Clock(self.string(clocks::MAX_PATTERN * 4)?)),
            1 => Target::At(i64::from_le_bytes(self.take(8)?.try_into().unwrap())),
            2 => Target::After(self.u32()?),
            3 => {
                let part = self.pick(&Part::ALL)?;
                let language = self.pick(&Language::ALL)?;
                let mut second =
                    || io::Result::Ok(i64::from_le_bytes(self.take(8)?.try_into().unwrap()));
                let moment = Moment {
                    start: second()?,
                    end: second()?,
                };
                Target::Service(part, moment, language)
            }
            _ => return Err(invalid()),
        };
        Ok(Timer::Countdown {
            target,
            format: *clocks::Format::ALL
                .get(usize::from(self.byte()?))
                .ok_or_else(invalid)?,
            overrun: match self.byte()? {
                0 => false,
                1 => true,
                _ => return Err(invalid()),
            },
        })
    }
    fn backing(&mut self) -> io::Result<Backing> {
        Ok(Backing {
            color: self.take(3)?.try_into().unwrap(),
            opacity: self.byte()?,
        })
    }
    fn one_of<T: Copy>(&mut self, all: &[T]) -> io::Result<T> {
        let at = usize::from(self.byte()?);
        all.get(at).copied().ok_or_else(invalid)
    }
    /// Color, placement, flags and effects; see `put_style`.
    fn style(&mut self) -> io::Result<crate::scene::TextStyle> {
        let color: [u8; 3] = self.take(3)?.try_into().unwrap();
        let opacity = self.byte()?;
        let script = self.one_of(&crate::format::Script::ALL)?;
        let align = match self.byte()? {
            0 => crate::format::Align::Left,
            1 => crate::format::Align::Center,
            2 => crate::format::Align::Right,
            _ => return Err(invalid()),
        };
        let valign = match self.byte()? {
            0 => crate::format::VAlign::Top,
            1 => crate::format::VAlign::Middle,
            2 => crate::format::VAlign::Bottom,
            _ => return Err(invalid()),
        };
        let flags = self.byte()?;
        if flags > 0b1111 {
            return Err(invalid());
        }
        let outline = match self.byte()? {
            0 => None,
            1 => Some(crate::scene::OutlineStyle {
                color: self.take(3)?.try_into().unwrap(),
                size: self.byte()?,
                opacity: self.byte()?,
                edge: crate::format::LineEdge {
                    place: self.one_of(&crate::format::LinePlace::ALL)?,
                    join: self.one_of(&crate::format::Join::ALL)?,
                },
            }),
            _ => return Err(invalid()),
        };
        let shadow = match self.byte()? {
            0 => None,
            1 => Some(crate::scene::ShadowStyle {
                color: self.take(3)?.try_into().unwrap(),
                angle: u16::from_le_bytes(self.take(2)?.try_into().unwrap()),
                offset: self.byte()?,
                blur: self.byte()?,
                opacity: self.byte()?,
            }),
            _ => return Err(invalid()),
        };
        Ok(crate::scene::TextStyle {
            color,
            opacity,
            script,
            align,
            valign,
            underline: flags & 1 != 0,
            italic: flags & 2 != 0,
            synth_bold: flags & 4 != 0,
            synth_italic: flags & 8 != 0,
            outline,
            shadow,
        })
    }
    /// Look and own face of the numbers or the reference; see `put_part`.
    fn part(&mut self) -> io::Result<(crate::scene::PartLook, Option<crate::scene::PartFace>)> {
        let look = crate::scene::PartLook {
            percent: self.byte()?,
            color: match self.byte()? {
                0 => None,
                1 => Some(self.take(3)?.try_into().unwrap()),
                _ => return Err(invalid()),
            },
            underline: match self.byte()? {
                0 => None,
                flag @ (1 | 2) => Some(flag == 2),
                _ => return Err(invalid()),
            },
        };
        let flags = self.byte()?;
        let face = match flags {
            0 => None,
            1 | 3 | 5 | 7 => Some(crate::scene::PartFace {
                version: self.version()?,
                index: self.u32()?,
                font: self.blob(crate::scene::MAX_SOURCE_BYTES)?.into(),
                italic: flags & 2 != 0,
                synth_bold: flags & 4 != 0,
            }),
            _ => return Err(invalid()),
        };
        Ok((look, face))
    }
    /// One optional styled text; see `put_text`.
    fn text(&mut self) -> io::Result<Option<crate::scene::OwnedText>> {
        match self.byte()? {
            0 => Ok(None),
            // Tag 1 (unstyled text) was removed with M1-05g2; both ends of
            // the pipe build from the same revision, so reject it outright.
            2 => {
                let version = self.version()?;
                let face_index = self.u32()?;
                let size = u16::from_le_bytes(self.take(2)?.try_into().unwrap());
                let style = self.style()?;
                let content = std::str::from_utf8(self.blob(crate::scene::MAX_TEXT_BYTES)?)
                    .map_err(|_| invalid())?
                    .to_owned();
                let font = self.blob(crate::scene::MAX_SOURCE_BYTES)?.into();
                let count = self.u32()? as usize;
                if count > crate::scene::MAX_MARKED_NUMBERS {
                    return Err(invalid());
                }
                let mut marks = crate::scene::Marks::default();
                for _ in 0..count {
                    marks
                        .numbers
                        .push(self.u32()? as usize..self.u32()? as usize);
                }
                match self.byte()? {
                    0 => {}
                    kind => {
                        let side = crate::scene::Side::ALL.get(usize::from(kind) - 1);
                        marks.side = *side.ok_or_else(invalid)?;
                        marks.reference = Some(self.u32()? as usize..self.u32()? as usize);
                    }
                }
                let (number_look, number) = self.part()?;
                let (reference_look, reference) = self.part()?;
                marks.number_look = number_look;
                marks.reference_look = reference_look;
                Ok(Some(crate::scene::OwnedText {
                    content,
                    marks,
                    faces: crate::scene::PartFaces { number, reference },
                    font_version: version,
                    font,
                    face_index,
                    font_size: size,
                    style,
                }))
            }
            _ => Err(invalid()),
        }
    }
}
/// Flags (bit 0 clock, bit 1 next area, bit 2 service interval), the face
/// (version, index, bytes), the five panel fields as length-prefixed UTF-8,
/// then the clock and the service interval when they are on.
fn put_stage(bytes: &mut Vec<u8>, stage: &crate::scene::PreparedStage) {
    let panel = stage.panel();
    let (clock, service) = (panel.clock.is_some(), panel.service.is_some());
    bytes.push(u8::from(clock) | u8::from(panel.show_next) << 1 | u8::from(service) << 2);
    put_version(bytes, stage.font_version());
    bytes.extend_from_slice(&stage.face_index().to_le_bytes());
    put_blob(bytes, stage.font());
    for field in [
        &panel.current_label,
        &panel.current,
        &panel.next_label,
        &panel.next,
        &panel.message,
    ] {
        put_blob(bytes, field.as_bytes());
    }
    if let Some(clock) = &panel.clock {
        bytes.push(clock.corner as u8);
        put_blob(bytes, clock.format.as_bytes());
    }
    if let Some(interval) = &panel.service {
        let services::Services { list, language } = &interval.services;
        let (corner, format) = (interval.corner as u8, interval.format as u8);
        let overrun = u8::from(interval.overrun);
        bytes.extend_from_slice(&[corner, format, overrun, *language as u8, list.len() as u8]);
        for service in list {
            bytes.push(service.day.num_days_from_monday() as u8);
            bytes.extend_from_slice(&service.start.to_le_bytes());
            bytes.extend_from_slice(&service.stop.to_le_bytes());
        }
    }
}
/// Revision, extent, look, hidden, jump, then each nursery call, font and
/// message behind its count. `list` is valid, so every count and length fits.
fn put_alerts(bytes: &mut Vec<u8>, list: &AlertList) {
    let look = &list.look;
    bytes.extend_from_slice(&list.revision.to_le_bytes());
    bytes.extend_from_slice(&list.extent.width.to_le_bytes());
    bytes.extend_from_slice(&list.extent.height.to_le_bytes());
    bytes.extend_from_slice(&look.nursery.color);
    bytes.extend_from_slice(&[look.nursery.opacity, look.corner as u8]);
    bytes.extend_from_slice(&look.message.color);
    bytes.extend_from_slice(&[look.message.opacity, look.edge as u8, look.speed]);
    bytes.push(u8::from(list.hidden));
    let jump = list.jump.unwrap_or(Jump { turn: 0, id: 0 });
    bytes.extend_from_slice(&jump.turn.to_le_bytes());
    bytes.extend_from_slice(&jump.id.to_le_bytes());
    bytes.push(list.nursery.len() as u8);
    for call in &list.nursery {
        let millis = call.lifetime.map_or(0, |l| l.as_millis().max(1) as u32);
        bytes.extend_from_slice(&call.id.to_le_bytes());
        bytes.extend_from_slice(&millis.to_le_bytes());
        put_blob(bytes, call.text.as_bytes());
    }
    let faces = list.faces();
    bytes.push(faces.len() as u8);
    for face in &faces {
        put_version(bytes, face.version());
        bytes.extend_from_slice(&face.index().to_le_bytes());
        put_blob(bytes, face.bytes());
    }
    bytes.push(list.messages.len() as u8);
    for message in &list.messages {
        let face = message.face.as_ref();
        let face = face.and_then(|own| faces.iter().position(|f| *f == own));
        bytes.extend_from_slice(&message.id.to_le_bytes());
        bytes.push(message.passes.unwrap_or(0));
        bytes.extend_from_slice(&[message.display as u8, face.map_or(0, |at| at as u8 + 1)]);
        put_style(bytes, &message.style);
        put_blob(bytes, message.text.as_bytes());
        bytes.push(message.until.map_or(0, |at| at + 1));
        bytes.push(message.timers.len() as u8);
        for timer in &message.timers {
            put_timer(bytes, timer);
        }
    }
}
/// Tag 0 and the format of a clock, or the target, format and overrun of a
/// countdown.
fn put_timer(bytes: &mut Vec<u8>, timer: &Timer) {
    match timer {
        Timer::Clock(pattern) => {
            bytes.push(0);
            put_blob(bytes, pattern.as_bytes());
        }
        Timer::Countdown {
            target,
            format,
            overrun,
        } => {
            match target {
                Target::At(second) => {
                    bytes.push(1);
                    bytes.extend_from_slice(&second.to_le_bytes());
                }
                Target::After(seconds) => {
                    bytes.push(2);
                    bytes.extend_from_slice(&seconds.to_le_bytes());
                }
                Target::Service(part, moment, language) => {
                    bytes.extend_from_slice(&[3, *part as u8, *language as u8]);
                    bytes.extend_from_slice(&moment.start.to_le_bytes());
                    bytes.extend_from_slice(&moment.end.to_le_bytes());
                }
            }
            bytes.extend_from_slice(&[*format as u8, u8::from(*overrun)]);
        }
    }
}
/// Tag 0 for no text, else tag 2 and the styled text.
fn put_text(bytes: &mut Vec<u8>, text: Option<&crate::scene::PreparedText>) {
    let Some(text) = text else {
        bytes.push(0);
        return;
    };
    bytes.push(2);
    put_version(bytes, text.font_version());
    bytes.extend_from_slice(&text.face_index().to_le_bytes());
    bytes.extend_from_slice(&text.font_size().to_le_bytes());
    put_style(bytes, &text.style());
    put_blob(bytes, text.content().as_bytes());
    put_blob(bytes, text.font());
    // Numbers, then the reference (0 absent, else one more than its `Side`).
    let marks = text.marks();
    let range = |bytes: &mut Vec<u8>, range: &std::ops::Range<usize>| {
        bytes.extend_from_slice(&(range.start as u32).to_le_bytes());
        bytes.extend_from_slice(&(range.end as u32).to_le_bytes());
    };
    bytes.extend_from_slice(&(marks.numbers.len() as u32).to_le_bytes());
    for number in &marks.numbers {
        range(bytes, number);
    }
    match &marks.reference {
        Some(reference) => {
            bytes.push(1 + marks.side as u8);
            range(bytes, reference);
        }
        None => bytes.push(0),
    }
    put_part(bytes, &marks.number_look, text.faces().number.as_ref());
    put_part(
        bytes,
        &marks.reference_look,
        text.faces().reference.as_ref(),
    );
}
/// Size, color and underline (0 absent) and face of the numbers or the
/// reference: flags with bit 0 for a face of its own, bit 1 italic and bit 2
/// synthetic bold.
fn put_part(
    bytes: &mut Vec<u8>,
    look: &crate::scene::PartLook,
    face: Option<&crate::scene::PartFace>,
) {
    bytes.extend([look.percent, u8::from(look.color.is_some())]);
    bytes.extend(look.color.iter().flatten());
    bytes.push(look.underline.map_or(0, |on| 1 + u8::from(on)));
    let Some(face) = face else {
        bytes.push(0);
        return;
    };
    bytes.push(1 | u8::from(face.italic) << 1 | u8::from(face.synth_bold) << 2);
    put_version(bytes, face.version);
    bytes.extend_from_slice(&face.index.to_le_bytes());
    put_blob(bytes, &face.font);
}
fn put_style(bytes: &mut Vec<u8>, style: &crate::scene::TextStyle) {
    bytes.extend_from_slice(&style.color);
    bytes.extend_from_slice(&[style.opacity, style.script as u8]);
    bytes.push(style.align as u8);
    bytes.push(style.valign as u8);
    let mut flags = 0u8;
    if style.underline {
        flags |= 1;
    }
    if style.italic {
        flags |= 2;
    }
    if style.synth_bold {
        flags |= 4;
    }
    if style.synth_italic {
        flags |= 8;
    }
    bytes.push(flags);
    match style.outline {
        Some(outline) => {
            bytes.push(1);
            bytes.extend_from_slice(&outline.color);
            bytes.extend_from_slice(&[outline.size, outline.opacity]);
            bytes.extend_from_slice(&[outline.edge.place as u8, outline.edge.join as u8]);
        }
        None => bytes.push(0),
    }
    match style.shadow {
        Some(shadow) => {
            bytes.push(1);
            bytes.extend_from_slice(&shadow.color);
            bytes.extend_from_slice(&shadow.angle.to_le_bytes());
            bytes.extend_from_slice(&[shadow.offset, shadow.blur, shadow.opacity]);
        }
        None => bytes.push(0),
    }
}
fn put_stamp(b: &mut [u8], stamp: Stamp) {
    b[..16].copy_from_slice(&stamp.epoch.0.to_le_bytes());
    b[16..24].copy_from_slice(&stamp.sequence.to_le_bytes());
}
fn get_stamp(b: &[u8]) -> Stamp {
    Stamp {
        epoch: Epoch(u128::from_le_bytes(b[..16].try_into().unwrap())),
        sequence: u64::from_le_bytes(b[16..24].try_into().unwrap()),
    }
}

/// Two bounded workers. At most two inbound and six outbound owned frames,
/// plus one executing per worker. No unbounded event/log queue. Dropping this
/// handle does not join potentially stuck OS I/O: owner must terminate/reap the
/// child and retire its pipes before creating another session.
/// Level-triggered wake-up that a foreground task can await while any thread
/// signals it; coalesces repeated notifications.
#[derive(Default)]
pub struct Signal {
    state: std::sync::Mutex<(bool, Option<std::task::Waker>)>,
    armed: AtomicBool,
}
impl Signal {
    /// Notifications are ignored until armed: GPUI's deterministic test
    /// scheduler rejects wake-ups from foreign threads.
    pub fn arm(&self) {
        self.armed.store(true, Ordering::Release);
    }
    pub fn notify(&self) {
        if !self.armed.load(Ordering::Acquire) {
            return;
        }
        let waker = {
            let mut state = self.state.lock().unwrap();
            state.0 = true;
            state.1.take()
        };
        if let Some(waker) = waker {
            waker.wake();
        }
    }
    pub fn wait(&self) -> impl std::future::Future<Output = ()> + '_ {
        std::future::poll_fn(move |cx| {
            let mut state = self.state.lock().unwrap();
            if std::mem::take(&mut state.0) {
                std::task::Poll::Ready(())
            } else {
                state.1 = Some(cx.waker().clone());
                std::task::Poll::Pending
            }
        })
    }
}

/// Notified whenever any `PipeWorkers` reader queues a frame, so the operator
/// can pick up renderer receipts without waiting for its poll timer.
pub fn inbound() -> &'static Signal {
    static INBOUND: std::sync::OnceLock<Signal> = std::sync::OnceLock::new();
    INBOUND.get_or_init(Signal::default)
}

pub struct PipeWorkers {
    outgoing: SyncSender<Frame>,
    incoming: Receiver<Frame>,
    failed: Arc<AtomicBool>,
    /// Best-effort reports, one per kind (video, alerts), latest wins;
    /// written between queued frames, never in place of a receipt.
    status: Arc<std::sync::Mutex<[Option<Frame>; 2]>>,
}

/// How often the writer looks at the status slot while no frame is queued.
const STATUS_TICK: Duration = Duration::from_millis(50);
/// Frames waiting for the writer: more than one command per lane.
const OUTGOING: usize = 6;
impl PipeWorkers {
    pub fn new(
        reader: impl Read + Send + 'static,
        writer: impl Write + Send + 'static,
    ) -> io::Result<Self> {
        Self::with_wake(reader, writer, || inbound().notify())
    }
    /// `wake` runs on the reader thread after each inbound frame is queued, so
    /// an event loop sleeping between ticks can poll immediately.
    pub fn with_wake(
        reader: impl Read + Send + 'static,
        writer: impl Write + Send + 'static,
        wake: impl Fn() + Send + 'static,
    ) -> io::Result<Self> {
        let (outgoing, writes) = mpsc::sync_channel::<Frame>(OUTGOING);
        let (reads, incoming) = mpsc::sync_channel(2);
        let failed = Arc::new(AtomicBool::new(false));
        let failure = failed.clone();
        let status: Arc<std::sync::Mutex<[Option<Frame>; 2]>> = Arc::default();
        let pending_status = status.clone();
        std::thread::Builder::new()
            .name("cue-pipe-write".into())
            .spawn(move || {
                let mut writer = writer;
                loop {
                    let frame = match writes.recv_timeout(STATUS_TICK) {
                        Ok(frame) => Some(frame),
                        Err(mpsc::RecvTimeoutError::Timeout) => None,
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    };
                    let status = pending_status
                        .lock()
                        .map(|mut slots| std::mem::take(&mut *slots))
                        .unwrap_or_default();
                    for frame in frame.into_iter().chain(status.into_iter().flatten()) {
                        if frame.write(&mut writer).is_err() {
                            failure.store(true, Ordering::Release);
                            return;
                        }
                    }
                }
            })?;
        std::thread::Builder::new()
            .name("cue-pipe-read".into())
            .spawn(move || {
                let mut reader = reader;
                while let Ok(frame) = Frame::read(&mut reader) {
                    if reads.send(frame).is_err() {
                        break;
                    }
                    wake();
                }
            })?;
        Ok(Self {
            outgoing,
            incoming,
            failed,
            status,
        })
    }
    /// Offers a report; it replaces one of its kind not yet written, never
    /// blocks and never takes a receipt's queue slot.
    pub fn offer_status(&self, frame: Frame) {
        if let Ok(mut slots) = self.status.lock() {
            let slot = usize::from(frame.is_alert_report());
            slots[slot] = Some(frame);
        }
    }
    /// Full receipt queue is fatal to a session, not a reason to block rendering
    /// or discard Applied and continue claiming a healthy connection.
    pub fn try_send(&self, frame: Frame) -> io::Result<()> {
        if self.failed.load(Ordering::Acquire) {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        self.outgoing.try_send(frame).map_err(|e| match e {
            mpsc::TrySendError::Full(_) => io::ErrorKind::WouldBlock.into(),
            mpsc::TrySendError::Disconnected(_) => io::ErrorKind::BrokenPipe.into(),
        })
    }
    pub fn poll(&self) -> io::Result<Option<Frame>> {
        if self.failed.load(Ordering::Acquire) {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        match self.incoming.try_recv() {
            Ok(frame) => Ok(Some(frame)),
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => Err(io::ErrorKind::BrokenPipe.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::delivery::{Delivery, RendererSession};
    use crate::transition::{Kind, Transition};
    fn command() -> Command {
        let now = Instant::now();
        let cue = PreparedCue::diagnostic_color(
            ContentVersion {
                id: 19,
                revision: 23,
            },
            Extent {
                width: 641,
                height: 360,
            },
            [18, 53, 109, 255],
            RendererCapabilities {
                max_texture_dimension: 2048,
            },
        )
        .unwrap();
        let mut d = Delivery::new(Epoch(42));
        d.submit(Arc::new(cue), Lane::Cue, now, now + Duration::from_secs(2))
            .unwrap();
        d.take_next().unwrap()
    }
    fn ready(signal: &Signal) -> bool {
        let waker = std::task::Waker::noop();
        let mut cx = std::task::Context::from_waker(waker);
        std::pin::pin!(signal.wait()).poll(&mut cx).is_ready()
    }
    #[test]
    fn signal_ignores_notifications_until_armed_then_coalesces() {
        let signal = Signal::default();
        signal.notify();
        assert!(!ready(&signal), "unarmed notify is dropped");
        signal.arm();
        signal.notify();
        signal.notify();
        assert!(ready(&signal));
        assert!(!ready(&signal), "repeated notifies coalesce into one wake");
    }
    #[test]
    fn with_wake_runs_after_each_inbound_frame_is_queued() {
        let mut wire = Vec::new();
        Frame::ready(Epoch(7), 2048).write(&mut wire).unwrap();
        let (tx, rx) = mpsc::channel();
        let workers = PipeWorkers::with_wake(
            wire.as_slice().to_vec().leak() as &[u8],
            io::sink(),
            move || {
                tx.send(()).unwrap();
            },
        )
        .unwrap();
        rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(
            workers.poll().unwrap().is_some(),
            "frame is queued before the wake"
        );
    }
    #[test]
    fn round_trip_and_failed_resource_preserves_prior() {
        let now = Instant::now();
        let frame = Frame::command(&command(), now).unwrap();
        let mut wire = Vec::new();
        frame.write(&mut wire).unwrap();
        let mut renderer = RendererSession::new(Epoch(42));
        let cmd = Frame::read(wire.as_slice())
            .unwrap()
            .into_command(
                now,
                RendererCapabilities {
                    max_texture_dimension: 2048,
                },
            )
            .unwrap();
        assert_eq!(renderer.accept(cmd, now).outcome, Outcome::Accepted);
        assert_eq!(
            renderer.present(now, |_| Ok(())).unwrap().outcome,
            Outcome::Applied
        );
        assert_eq!(renderer.applied().unwrap().version().revision, 23);
        wire[HEADER + 61 + 3] = 0;
        assert!(
            Frame::read(wire.as_slice())
                .unwrap()
                .into_command(
                    now,
                    RendererCapabilities {
                        max_texture_dimension: 2048
                    }
                )
                .is_err()
        );
        assert_eq!(renderer.applied().unwrap().version().revision, 23);
    }
    #[test]
    fn malformed_short_oversize_and_version() {
        let mut bytes = Vec::new();
        Frame::command(&command(), Instant::now())
            .unwrap()
            .write(&mut bytes)
            .unwrap();
        for len in 0..bytes.len() {
            assert!(Frame::read(&bytes[..len]).is_err());
        }
        for index in [0, 4, 5, 6, 7] {
            let mut bad = bytes.clone();
            bad[index] = 255;
            assert!(Frame::read(bad.as_slice()).is_err());
        }
        for index in [HEADER + 24, HEADER + 28, HEADER + 56] {
            let mut bad = bytes.clone();
            bad[index] = 255;
            assert!(
                Frame::read(bad.as_slice())
                    .unwrap()
                    .into_command(
                        Instant::now(),
                        RendererCapabilities {
                            max_texture_dimension: 2048
                        }
                    )
                    .is_err()
            );
        }
        let mut transparent = bytes.clone();
        transparent[HEADER + 64] = 0;
        assert!(
            Frame::read(transparent.as_slice())
                .unwrap()
                .into_command(
                    Instant::now(),
                    RendererCapabilities {
                        max_texture_dimension: 2048
                    }
                )
                .is_err()
        );
        let mut zero = bytes;
        zero[HEADER + 16..HEADER + 24].fill(0);
        assert!(
            Frame::read(zero.as_slice())
                .unwrap()
                .into_command(
                    Instant::now(),
                    RendererCapabilities {
                        max_texture_dimension: 2048
                    }
                )
                .is_err()
        );
    }
    #[test]
    fn front_round_trip_and_rejection() {
        for front in [false, true] {
            let mut wire = Vec::new();
            Frame::front(Epoch(7), front).write(&mut wire).unwrap();
            let frame = Frame::read(wire.as_slice()).unwrap();
            assert!(frame.is_front() && frame.command_stamp().is_err());
            assert_eq!(frame.into_front().unwrap(), (Epoch(7), front));
            wire[HEADER + 16] = 2;
            assert!(Frame::read(wire.as_slice()).unwrap().into_front().is_err());
        }
    }

    #[test]
    fn margins_round_trip_and_rejection() {
        let margins = output_place::margins([1, 300, 5, 2000]).unwrap();
        let mut wire = Vec::new();
        Frame::margins(Epoch(7), margins).write(&mut wire).unwrap();
        let frame = Frame::read(wire.as_slice()).unwrap();
        assert!(frame.is_margins() && frame.command_stamp().is_err());
        assert_eq!(frame.into_margins().unwrap(), (Epoch(7), margins));
        wire[HEADER + 23] = 0xff;
        let frame = Frame::read(wire.as_slice()).unwrap();
        assert!(frame.into_margins().is_err());
    }

    #[test]
    fn surface_report_round_trip_and_rejection() {
        let extent = Extent {
            width: 2560,
            height: 1600,
        };
        let mut wire = Vec::new();
        Frame::surface(Epoch(7), extent).write(&mut wire).unwrap();
        assert_eq!(wire.len(), HEADER + 24);
        let frame = Frame::read(wire.as_slice()).unwrap();
        assert!(frame.is_surface() && !frame.is_ready() && !frame.is_acknowledgment());
        assert_eq!(frame.into_surface().unwrap(), (Epoch(7), extent));
        for len in 0..wire.len() {
            assert!(Frame::read(&wire[..len]).is_err());
        }
        let mut length = wire.clone();
        length[6] = 20;
        assert!(Frame::read(length.as_slice()).is_err());
        let mut zero = wire.clone();
        zero[HEADER + 16..HEADER + 20].fill(0);
        assert!(
            Frame::read(zero.as_slice())
                .unwrap()
                .into_surface()
                .is_err()
        );
        // A surface report is never a receipt, Ready or command.
        let frame = || Frame::read(wire.as_slice()).unwrap();
        assert!(frame().into_ready().is_err());
        assert!(frame().into_acknowledgment().is_err());
        assert!(frame().command_stamp().is_err());
        assert!(Frame::ready(Epoch(7), 2048).into_surface().is_err());
    }
    #[test]
    fn receipt_codes_round_trip() {
        for outcome in [
            Outcome::Accepted,
            Outcome::Applied,
            Outcome::Rejected(DeliveryError::Busy),
            Outcome::Rejected(DeliveryError::TimedOut),
            Outcome::Rejected(DeliveryError::WrongEpoch),
            Outcome::Rejected(DeliveryError::Stale),
            Outcome::Rejected(DeliveryError::RenderFailed),
            Outcome::Rejected(DeliveryError::Disconnected),
            Outcome::Rejected(DeliveryError::SequenceExhausted),
        ] {
            let ack = Acknowledgment {
                stamp: Stamp {
                    epoch: Epoch(42),
                    sequence: 17,
                },
                outcome,
            };
            assert_eq!(
                Frame::acknowledgment(ack).into_acknowledgment().unwrap(),
                ack
            );
        }
    }

    #[test]
    fn inbound_queue_delay_does_not_restart_renderer_budget() {
        let now = Instant::now();
        let mut bytes = Vec::new();
        Frame::command(&command(), now)
            .unwrap()
            .write(&mut bytes)
            .unwrap();
        let frame = Frame::read(bytes.as_slice()).unwrap();
        let received = frame.received_at.unwrap();
        let later = received + Duration::from_secs(6);
        let cmd = frame
            .into_command(
                later,
                RendererCapabilities {
                    max_texture_dimension: 2048,
                },
            )
            .unwrap();
        let mut session = RendererSession::new(Epoch(42));
        assert_eq!(
            session.accept(cmd, later).outcome,
            Outcome::Rejected(DeliveryError::TimedOut)
        );
        assert!(session.pending().is_none());
    }

    #[test]
    fn pipe_writer_saturation_is_bounded_and_nonblocking() {
        struct GatedWriter {
            entered: Option<SyncSender<()>>,
            release: Receiver<()>,
        }
        impl Write for GatedWriter {
            fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
                if let Some(entered) = self.entered.take() {
                    entered.send(()).unwrap();
                    self.release.recv().unwrap();
                }
                Ok(buf.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        struct GatedReader(Receiver<()>);
        impl Read for GatedReader {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                self.0.recv().unwrap();
                Ok(0)
            }
        }
        let (entered, waiting) = mpsc::sync_channel(1);
        let (release, gated) = mpsc::sync_channel(1);
        let (read_release, read_gate) = mpsc::sync_channel(1);
        let workers = PipeWorkers::new(
            GatedReader(read_gate),
            GatedWriter {
                entered: Some(entered),
                release: gated,
            },
        )
        .unwrap();
        workers.try_send(Frame::ready(Epoch(42), 2048)).unwrap();
        waiting.recv_timeout(Duration::from_secs(2)).unwrap();
        for _ in 0..OUTGOING {
            workers.try_send(Frame::ready(Epoch(42), 2048)).unwrap();
        }
        for _ in 0..1000 {
            assert_eq!(
                workers
                    .try_send(Frame::ready(Epoch(42), 2048))
                    .unwrap_err()
                    .kind(),
                io::ErrorKind::WouldBlock
            );
        }
        release.send(()).unwrap();
        read_release.send(()).unwrap();
        let end = Instant::now() + Duration::from_secs(2);
        while workers.poll().is_ok() {
            assert!(Instant::now() < end);
            std::thread::yield_now();
        }
    }

    #[test]
    fn owned_resources_round_trip_without_paths() {
        use crate::scene::{self, BackgroundSpec, ResourceRef, SceneSpec, TextSpec};
        use sha2::{Digest, Sha256};
        let now = Instant::now();
        let caps = RendererCapabilities {
            max_texture_dimension: 2048,
        };
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("image.png");
        image::RgbaImage::from_pixel(1, 1, image::Rgba([17, 53, 99, 255]))
            .save(&path)
            .unwrap();
        let version = ContentVersion {
            id: 19,
            revision: 23,
        };
        let image = ResourceRef {
            version,
            sha256: Sha256::digest(std::fs::read(&path).unwrap()).into(),
            path,
        };
        let font_path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/DejaVuSans.ttf");
        let font = ResourceRef {
            version,
            sha256: Sha256::digest(std::fs::read(&font_path).unwrap()).into(),
            path: font_path,
        };
        for (background, text) in [
            (BackgroundSpec::Image(image), None),
            (
                BackgroundSpec::Color([17, 53, 99, 255]),
                Some(TextSpec {
                    content: "Original diagnostic text".into(),
                    font,
                    font_size: 40,
                }),
            ),
        ] {
            let cue = scene::prepare(
                SceneSpec {
                    version,
                    extent: Extent {
                        width: 641,
                        height: 360,
                    },
                    background,
                    text,
                },
                caps,
                &AtomicBool::new(false),
            )
            .unwrap();
            assert!(cue.resource_bytes() > 0);
            let command = Command::from_wire(
                Stamp {
                    epoch: Epoch(42),
                    sequence: 1,
                },
                Lane::Cue,
                Payload::Scene(Arc::new(cue)),
                now + Duration::from_secs(2),
            );
            let mut wire = Vec::new();
            Frame::command(&command, now)
                .unwrap()
                .write(&mut wire)
                .unwrap();
            let decoded = Frame::read(wire.as_slice())
                .unwrap()
                .into_command(now, caps)
                .unwrap();
            let (decoded_cue, command_cue) = (decoded.cue().unwrap(), command.cue().unwrap());
            assert_eq!(decoded_cue.version(), version);
            assert_eq!(decoded_cue.resource_bytes(), command_cue.resource_bytes());
            let queued = Frame::read(wire.as_slice()).unwrap();
            let later = queued.received_at.unwrap() + Duration::from_secs(6);
            let mut renderer = RendererSession::new(Epoch(42));
            assert_eq!(
                renderer
                    .accept(queued.into_command(later, caps).unwrap(), later)
                    .outcome,
                Outcome::Rejected(DeliveryError::TimedOut)
            );
            if let Some(text) = decoded_cue.text() {
                assert_eq!(text.content(), "Original diagnostic text");
                assert_eq!(text.font(), command_cue.text().unwrap().font());
            } else {
                let PreparedBackground::Image { rgba, .. } = decoded_cue.background() else {
                    panic!("lost image")
                };
                assert_eq!(rgba.len(), 641 * 360 * 4);
                assert!(
                    rgba.as_chunks::<4>()
                        .0
                        .iter()
                        .all(|p| *p == [17, 53, 99, 255])
                );
            }
            for cut in [8, 11, 12, wire.len() - 1] {
                assert!(Frame::read(&wire[..cut]).is_err());
            }
            let mut oversize = wire.clone();
            oversize[8..12].copy_from_slice(&((MAX_RESOURCE_BODY + 1) as u32).to_le_bytes());
            assert!(Frame::read(oversize.as_slice()).is_err());
            let mut trailing = wire;
            let size = u32::from_le_bytes(trailing[8..12].try_into().unwrap()) + 1;
            trailing[8..12].copy_from_slice(&size.to_le_bytes());
            trailing.push(0);
            assert!(
                Frame::read(trailing.as_slice())
                    .unwrap()
                    .into_command(now, caps)
                    .is_err()
            );
        }
    }

    /// Each flag of a part's face is its own, and unknown ones are refused.
    #[test]
    fn faces_of_verse_parts_keep_their_flags() {
        let look = crate::scene::PartLook::default();
        for (italic, synth_bold) in [(false, false), (true, false), (false, true), (true, true)] {
            let face = crate::scene::PartFace {
                version: ContentVersion { id: 1, revision: 2 },
                font: crate::fonts::BUNDLED.into(),
                index: 3,
                italic,
                synth_bold,
            };
            let mut bytes = Vec::new();
            put_part(&mut bytes, &look, Some(&face));
            let (_, got) = Reader(&bytes).part().unwrap();
            let got = got.unwrap();
            assert_eq!((got.italic, got.synth_bold), (italic, synth_bold));
            assert_eq!((got.version, got.index), (face.version, 3));
            bytes[3] |= 8;
            assert!(Reader(&bytes).part().is_err());
        }
        for underline in [None, Some(false), Some(true)] {
            let mut bytes = Vec::new();
            let look = crate::scene::PartLook { underline, ..look };
            put_part(&mut bytes, &look, None);
            assert_eq!(Reader(&bytes).part().unwrap().0, look);
        }
        assert!(Reader(&[60, 0, 0, 0]).part().is_ok());
        assert!(Reader(&[60, 2, 0, 0]).part().is_err());
        assert!(Reader(&[60, 0, 3, 0]).part().is_err());
    }

    #[test]
    fn owned_resource_validation_and_aggregate_budget() {
        use crate::scene::{
            MAX_SCENE_BYTES, MAX_SOURCE_BYTES, MAX_TEXT_BYTES, OwnedText, PrepareError, TextStyle,
        };
        let version = ContentVersion {
            id: 71,
            revision: 13,
        };
        let extent = Extent {
            width: 641,
            height: 360,
        };
        let caps = RendererCapabilities {
            max_texture_dimension: 8192,
        };
        let text = |content: String, font: Vec<u8>, style: TextStyle| {
            Some(OwnedText {
                marks: Default::default(),
                faces: Default::default(),
                content,
                font_version: version,
                font: font.into(),
                face_index: 0,
                font_size: 32,
                style,
            })
        };
        let construct =
            |background, text| PreparedCue::from_owned(version, extent, background, text, caps);
        for (font, content, expected) in [
            (
                b"OTTOgarbage".to_vec(),
                "Signal".to_owned(),
                PrepareError::InvalidFont,
            ),
            (
                vec![0; MAX_SOURCE_BYTES + 1],
                "Signal".to_owned(),
                PrepareError::TooLarge,
            ),
            (
                vec![],
                "A".repeat(MAX_TEXT_BYTES + 1),
                PrepareError::TooLarge,
            ),
        ] {
            assert_eq!(
                construct(
                    PreparedBackground::Color([17, 53, 99, 255]),
                    text(content, font, TextStyle::default())
                )
                .err(),
                Some(expected)
            );
        }
        let font = include_bytes!("../tests/fixtures/DejaVuSans.ttf");
        // A face index the font does not have is refused, not wrapped around.
        let bad_index = OwnedText {
            marks: Default::default(),
            faces: Default::default(),
            content: "Signal".into(),
            font_version: version,
            font: font.as_slice().into(),
            face_index: 1,
            font_size: 32,
            style: TextStyle::default(),
        };
        assert_eq!(
            construct(
                PreparedBackground::Color([17, 53, 99, 255]),
                Some(bad_index)
            )
            .err(),
            Some(PrepareError::InvalidFont)
        );
        // Marks outside the text, inside a letter or over each other.
        let mark = |numbers: &[(usize, usize)], reference| crate::scene::Marks {
            numbers: numbers.iter().map(|(from, to)| *from..*to).collect(),
            reference,
            ..Default::default()
        };
        for (marks, valid) in [
            (mark(&[(0, 1), (2, 3)], Some(8..11)), true),
            (mark(&[(0, 1), (0, 1)], None), false),
            (mark(&[(2, 3), (0, 1)], None), false),
            (mark(&[(0, 12)], None), false),
            (mark(&[(5, 6)], None), false),
            (mark(&[(5, 9)], None), false),
            (mark(&[], Some(9..11)), false),
            (mark(&[], Some(8..10)), false),
            (mark(&[(9, 10)], Some(8..11)), false),
        ] {
            let mut text = text(
                "1 2 l\u{fc}\nRef".into(),
                font.to_vec(),
                TextStyle::default(),
            );
            text.as_mut().unwrap().marks = marks.clone();
            let made = construct(PreparedBackground::Color([17, 53, 99, 255]), text);
            let refused = (!valid).then_some(PrepareError::InvalidScene);
            assert_eq!(made.err(), refused, "{marks:?}");
        }
        // Sizes and faces of the numbers and the reference.
        let part = |font: Vec<u8>, index| {
            Some(crate::scene::PartFace {
                version,
                font: font.into(),
                index,
                italic: false,
                synth_bold: false,
            })
        };
        for (percent, face, refused) in [
            (100, part(font.to_vec(), 0), None),
            (0, None, Some(PrepareError::InvalidScene)),
            (101, None, Some(PrepareError::InvalidScene)),
            (60, part(font.to_vec(), 1), Some(PrepareError::InvalidFont)),
            (
                60,
                part(vec![0; MAX_SOURCE_BYTES + 1], 0),
                Some(PrepareError::TooLarge),
            ),
        ] {
            let mut text = text("1 a".into(), font.to_vec(), TextStyle::default());
            let own = text.as_mut().unwrap();
            own.marks = mark(&[(0, 1)], None);
            own.marks.number_look.percent = percent;
            own.faces.number = face;
            let made = construct(PreparedBackground::Color([17, 53, 99, 255]), text);
            assert_eq!(made.err(), refused, "{percent}");
        }
        // Out-of-range style values are refused even though the face is fine.
        for style in [
            TextStyle {
                outline: Some(crate::scene::OutlineStyle {
                    color: [0, 0, 0],
                    size: 51,
                    opacity: 100,
                    edge: Default::default(),
                }),
                ..TextStyle::default()
            },
            TextStyle {
                outline: Some(crate::scene::OutlineStyle {
                    color: [0, 0, 0],
                    size: 7,
                    opacity: 101,
                    edge: Default::default(),
                }),
                ..TextStyle::default()
            },
            TextStyle {
                shadow: Some(crate::scene::ShadowStyle {
                    color: [0, 0, 0],
                    angle: 360,
                    offset: 18,
                    blur: 9,
                    opacity: 90,
                }),
                ..TextStyle::default()
            },
            TextStyle {
                shadow: Some(crate::scene::ShadowStyle {
                    color: [0, 0, 0],
                    angle: 315,
                    offset: 18,
                    blur: 51,
                    opacity: 90,
                }),
                ..TextStyle::default()
            },
        ] {
            assert_eq!(
                construct(
                    PreparedBackground::Color([17, 53, 99, 255]),
                    text("Signal".to_owned(), font.to_vec(), style)
                )
                .err(),
                Some(PrepareError::InvalidScene)
            );
        }
        assert_eq!(
            construct(
                PreparedBackground::Image {
                    version,
                    extent: Extent {
                        width: 3,
                        height: 2
                    },
                    rgba: vec![0; 23].into(),
                },
                None
            )
            .err(),
            Some(PrepareError::InvalidImage)
        );
        assert_eq!(
            construct(
                PreparedBackground::Image {
                    version,
                    extent: Extent {
                        width: 4096,
                        height: 4096
                    },
                    rgba: vec![0; MAX_SCENE_BYTES].into(),
                },
                text("Signal".to_owned(), font.to_vec(), TextStyle::default())
            )
            .err(),
            Some(PrepareError::TooLarge)
        );
    }

    fn stage_wire(panel: crate::stage::StagePanel) -> io::Result<Vec<u8>> {
        let now = Instant::now();
        let caps = RendererCapabilities {
            max_texture_dimension: 2048,
        };
        let cue = PreparedCue::for_stage(
            ContentVersion { id: 7, revision: 3 },
            Extent {
                width: 640,
                height: 360,
            },
            crate::stage::BACKGROUND,
            panel,
            (
                ContentVersion { id: 8, revision: 1 },
                Arc::from(crate::fonts::BUNDLED),
                0,
            ),
            caps,
        )
        .map_err(|_| invalid())?;
        let mut d = Delivery::new(Epoch(42));
        d.submit(Arc::new(cue), Lane::Cue, now, now + Duration::from_secs(2))
            .unwrap();
        let mut wire = Vec::new();
        Frame::command(&d.take_next().unwrap(), now)?.write(&mut wire)?;
        Ok(wire)
    }

    #[test]
    fn stage_panels_round_trip_as_their_own_kind() {
        let caps = RendererCapabilities {
            max_texture_dimension: 2048,
        };
        let panel = crate::stage::StagePanel {
            current_label: "Hymn · Verse 1".into(),
            current: "Line one\nLine two".into(),
            next_label: "Next · Chorus".into(),
            next: "Refrain".into(),
            message: "Two minutes".into(),
            clock: Some(crate::stage::Clock {
                format: "hh:nn:ss am/pm".into(),
                corner: Corner::BottomRight,
            }),
            service: Some(crate::stage::Interval {
                services: services::Services {
                    list: services::DAYS
                        .map(|day| services::Service {
                            day,
                            start: 36_000,
                            stop: 300,
                        })
                        .into(),
                    language: Language::Indonesian,
                },
                format: clocks::Format::HoursMinutesSeconds,
                overrun: true,
                corner: Corner::TopLeft,
            }),
            show_next: true,
        };
        let wire = stage_wire(panel.clone()).unwrap();
        assert_eq!((wire[4], wire[5]), (2, STAGE));
        let decoded = Frame::read(wire.as_slice())
            .unwrap()
            .into_command(Instant::now(), caps)
            .unwrap();
        let cue = decoded.cue().unwrap();
        assert!(matches!(decoded.payload(), Payload::Scene(_)));
        assert!(cue.text().is_none() && cue.footer().is_none());
        let stage = cue.stage().unwrap();
        assert_eq!(stage.panel(), &panel);
        assert_eq!(stage.font(), crate::fonts::BUNDLED);
        assert_eq!(cue.version(), ContentVersion { id: 7, revision: 3 });
        // A plain slide never uses the stage kind.
        let mut plain = Vec::new();
        Frame::command(&command(), Instant::now())
            .unwrap()
            .write(&mut plain)
            .unwrap();
        assert_ne!(plain[5], STAGE);
    }

    #[test]
    fn malformed_stage_frames_fail_before_becoming_cues() {
        let caps = RendererCapabilities {
            max_texture_dimension: 2048,
        };
        let decode = |wire: &[u8]| {
            Frame::read(wire).and_then(|frame| frame.into_command(Instant::now(), caps))
        };
        let wire = stage_wire(Default::default()).unwrap();
        assert!(decode(&wire).is_ok());
        // Body: 8 header + 4 length + 61 metadata + background tag and RGBA.
        let flags = 8 + 4 + 61 + 5;
        let mut bad = wire.clone();
        bad[flags] = 0b100;
        assert!(decode(&bad).is_err(), "unknown flag bits");
        let mut trailing = wire.clone();
        trailing.push(0);
        let size = u32::from_le_bytes(trailing[8..12].try_into().unwrap()) + 1;
        trailing[8..12].copy_from_slice(&size.to_le_bytes());
        assert!(decode(&trailing).is_err(), "trailing bytes");
        let mut cut = wire.clone();
        cut.truncate(wire.len() - 1);
        let size = u32::from_le_bytes(cut[8..12].try_into().unwrap()) - 1;
        cut[8..12].copy_from_slice(&size.to_le_bytes());
        assert!(decode(&cut).is_err(), "truncated message field");
        // Panels outside the renderer's text bounds are refused at build time.
        assert!(
            stage_wire(crate::stage::StagePanel {
                message: "x\ny".into(),
                ..Default::default()
            })
            .is_err()
        );
        assert!(
            stage_wire(crate::stage::StagePanel {
                current: "x".repeat(crate::stage::MAX_FIELD_BYTES + 1),
                ..Default::default()
            })
            .is_err()
        );
    }

    #[test]
    fn margin_insets_round_trip_and_bad_insets_are_rejected() {
        let now = Instant::now();
        let caps = RendererCapabilities {
            max_texture_dimension: 8192,
        };
        let extent = Extent {
            width: 640,
            height: 360,
        };
        let format = crate::format::SlideFormat {
            margins: Some(crate::format::Margins {
                left: 300,
                right: 60,
                top: 90,
                bottom: 30,
            }),
            ..Default::default()
        };
        let slide = crate::slides::Slide {
            elements: Default::default(),
            verse: None,
            label: String::new(),
            text: "Margin wire refrain".into(),
            format: format.clone(),
            background: None,
        };
        let cue = Arc::new(
            crate::slides::cue(
                ContentVersion { id: 5, revision: 6 },
                &slide,
                &crate::fonts::Resolved::bundled(&format),
                extent,
                caps,
                None,
                crate::slides::color_background([0, 0, 0]),
            )
            .unwrap(),
        );
        let insets = cue.insets().unwrap();
        assert_eq!(insets.left, 100, "300 points at 360 lines");
        let command = Command::from_wire(
            Stamp {
                epoch: Epoch(7),
                sequence: 1,
            },
            Lane::Cue,
            Payload::Scene(cue.clone()),
            now + Duration::from_secs(2),
        );
        let mut wire = Vec::new();
        Frame::command(&command, now)
            .unwrap()
            .write(&mut wire)
            .unwrap();
        let back = Frame::read(wire.as_slice())
            .unwrap()
            .into_command(now, caps)
            .unwrap();
        assert_eq!(back.cue().unwrap().insets(), Some(insets));
        // The block trails the strip: a bad tag or a box wider than the
        // canvas is refused, never drawn somewhere else.
        let tag = wire.len() - 17;
        let mut bad = wire.clone();
        bad[tag] = 2;
        assert!(
            Frame::read(bad.as_slice())
                .unwrap()
                .into_command(now, caps)
                .is_err()
        );
        let mut wide = wire.clone();
        wide[tag + 1..tag + 5].copy_from_slice(&700u32.to_le_bytes());
        assert!(
            Frame::read(wide.as_slice())
                .unwrap()
                .into_command(now, caps)
                .is_err()
        );
    }

    #[test]
    fn elements_travel_as_pictures_and_bad_ones_are_refused() {
        let now = Instant::now();
        let caps = RendererCapabilities {
            max_texture_dimension: 8192,
        };
        let extent = Extent {
            width: 640,
            height: 360,
        };
        let mut slide = crate::slides::Slide {
            elements: crate::element::tests::rich(),
            verse: None,
            label: String::new(),
            text: "Words between them".into(),
            format: Default::default(),
            background: None,
        };
        let faces = slide.faces(crate::fonts::Resolved::bundled);
        let black = || crate::slides::color_background([0, 0, 0]);
        let version = ContentVersion { id: 5, revision: 6 };
        let cue = |slide: &crate::slides::Slide| {
            crate::slides::cue(version, slide, &faces, extent, caps, None, black())
        };
        let stamp = Stamp {
            epoch: Epoch(42),
            sequence: 1,
        };
        let deadline = now + Duration::from_secs(2);
        let send = |cue| {
            let command = Command::from_wire(stamp, Lane::Cue, Payload::Scene(cue), deadline);
            let mut wire = Vec::new();
            let frame = Frame::command(&command, now).unwrap();
            frame.write(&mut wire).unwrap();
            wire
        };
        let read = |wire: &[u8]| Frame::read(wire).unwrap().into_command(now, caps);
        let words = std::mem::take(&mut slide.text);
        let bare = Arc::new(cue(&slide).unwrap());
        let back = read(&send(bare.clone())).unwrap();
        assert_eq!(back.cue().unwrap().sheets(), bare.sheets(), "without words");
        slide.text = words;
        let cue = Arc::new(cue(&slide).unwrap());
        // One behind the words; of those in front the empty text box has no ink.
        let sheets = cue.sheets().clone();
        let [left, top, width, height] = sheets[0].as_ref().unwrap().place;
        assert!((150..160).contains(&left) && (80..90).contains(&top));
        assert!((320..340).contains(&width) && (180..200).contains(&height));
        assert!(sheets[1].is_some());
        assert!(cue.resource_bytes() > 320 * 180 * 4);
        let wire = send(cue);
        let back = read(&wire).unwrap();
        assert_eq!(*back.cue().unwrap().sheets(), sheets);
        // Tag, place, size and length of the last one, then its pixels.
        let last = wire.len() - sheets[1].as_ref().unwrap().rgba.len() - 29;
        for (at, value) in [(0, 2), (0, 4), (2, 200), (6, 200), (17, 0)] {
            let mut bad = wire.clone();
            assert_ne!(bad[last + at], value);
            bad[last + at] = value;
            assert!(read(&bad).is_err(), "{at} {value}");
        }
    }

    #[test]
    fn styled_text_round_trips_and_rejects_bad_wire_values() {
        let now = Instant::now();
        let caps = RendererCapabilities {
            max_texture_dimension: 8192,
        };
        let version = ContentVersion {
            id: 19,
            revision: 23,
        };
        let extent = Extent {
            width: 641,
            height: 360,
        };
        let mut format = crate::format::tests::full();
        format.opacity = Some(40);
        format.script = Some(crate::format::Script::Sub);
        format.outline.as_mut().unwrap().edge = crate::format::LineEdge {
            place: crate::format::LinePlace::Inner,
            join: crate::format::Join::Bevel,
        };
        let resolved = crate::fonts::Resolved::bundled(&format);
        let slide = crate::slides::Slide {
            elements: Default::default(),
            verse: None,
            label: String::new(),
            text: "Styled wire refrain".into(),
            format,
            background: None,
        };
        let cue = Arc::new(
            crate::slides::cue(
                version,
                &slide,
                &resolved,
                extent,
                caps,
                None,
                crate::slides::color_background([0, 0, 0]),
            )
            .unwrap(),
        );
        assert!(cue.text().is_some());
        let command = Command::from_wire(
            Stamp {
                epoch: Epoch(42),
                sequence: 1,
            },
            Lane::Cue,
            Payload::Scene(cue.clone()),
            now + Duration::from_secs(2),
        );
        let mut wire = Vec::new();
        Frame::command(&command, now)
            .unwrap()
            .write(&mut wire)
            .unwrap();
        let decoded = Frame::read(wire.as_slice())
            .unwrap()
            .into_command(now, caps)
            .unwrap();
        let (decoded_text, cue_text) =
            (decoded.cue().unwrap().text().unwrap(), cue.text().unwrap());
        assert_eq!(decoded_text.content(), cue_text.content());
        assert_eq!(decoded_text.font(), cue_text.font());
        assert_eq!(decoded_text.font_version(), cue_text.font_version());
        assert_eq!(decoded_text.face_index(), cue_text.face_index());
        assert_eq!(decoded_text.font_size(), cue_text.font_size());
        assert_eq!(decoded_text.style(), cue_text.style());
        assert!(decoded.cue().unwrap().footer().is_none());
        let strip = "Wire Title - Author\n(c) Owner";
        let footed = Arc::new(
            crate::slides::cue_with_footer(
                version,
                &slide,
                Some(&crate::slides::Footer::plain(strip)),
                &resolved,
                extent,
                caps,
                None,
                crate::slides::color_background([0, 0, 0]),
            )
            .unwrap(),
        );
        let mut footed_wire = Vec::new();
        Frame::command(
            &Command::from_wire(
                Stamp {
                    epoch: Epoch(42),
                    sequence: 2,
                },
                Lane::Cue,
                Payload::Scene(footed.clone()),
                now + Duration::from_secs(2),
            ),
            now,
        )
        .unwrap()
        .write(&mut footed_wire)
        .unwrap();
        let back = Frame::read(footed_wire.as_slice())
            .unwrap()
            .into_command(now, caps)
            .unwrap();
        let (got, want) = (
            back.cue().unwrap().footer().unwrap(),
            footed.footer().unwrap(),
        );
        assert_eq!(got.content(), strip);
        assert_eq!(got.font_size(), want.font_size());
        assert_eq!(got.style(), want.style());
        assert!(
            Frame::read(&footed_wire[..footed_wire.len() - 1]).is_err(),
            "a truncated strip is rejected"
        );
        // Stream wire: 8-byte header, 4-byte resource length, the fixed
        // 61-byte body (stamp, lane, budget, version, extent), a color
        // background, then the text section: tag, version, face index, size,
        // color, opacity, script, align, valign, flags, outline, shadow, then the
        // blobs.
        let text = HEADER + 4 + 61 + 5;
        let [opacity, script, align, valign, flags] = [34, 35, 36, 37, 38].map(|at| text + at);
        let [outline_size, place, join, shadow_blur] = [43, 45, 46, 54].map(|at| text + at);
        for (at, value, what) in [
            (text, 1u8, "removed unstyled tag"),
            (text, 3, "unknown text tag"),
            (opacity, 101, "opacity"),
            (script, 3, "script"),
            (place, 3, "place of the outline"),
            (join, 3, "join"),
            (align, 3, "align"),
            (valign, 3, "valign"),
            (flags, 16, "flag bits"),
            (outline_size, 51, "outline size"),
            (shadow_blur, 51, "shadow blur"),
        ] {
            let mut bad = wire.clone();
            bad[at] = value;
            assert!(
                Frame::read(bad.as_slice())
                    .unwrap()
                    .into_command(now, caps)
                    .is_err(),
                "{what} must be rejected"
            );
        }
        for cut in [HEADER, text, text + 40, wire.len() - 1] {
            assert!(Frame::read(&wire[..cut]).is_err(), "cut at {cut}");
        }
        // Verse numbers and the reference arrive where they were.
        for side in crate::scene::Side::ALL {
            let mut verses = slide.clone();
            verses.text = "7 Styled 8 wire".into();
            verses.verse = Some(crate::slides::Verse {
                numbers: vec![0..1, 9..10],
                number_font: crate::slides::VerseFont {
                    style: Some((false, true)),
                    color: Some([1, 2, 3]),
                    percent: 85,
                    ..Default::default()
                },
                reference_font: Default::default(),
                reference: Some(crate::slides::Reference {
                    text: "Ps 1:7-8 (TST)".into(),
                    before: false,
                    side,
                    spaced: true,
                    only: false,
                    shown: true,
                }),
            });
            let black = crate::slides::color_background([0, 0, 0]);
            let faces = verses.faces(crate::fonts::Resolved::bundled);
            let cue =
                crate::slides::cue(version, &verses, &faces, extent, caps, None, black).unwrap();
            let sent = Command::from_wire(
                Stamp {
                    epoch: Epoch(42),
                    sequence: 3,
                },
                Lane::Cue,
                Payload::Scene(Arc::new(cue)),
                now + Duration::from_secs(2),
            );
            let mut wire = Vec::new();
            let frame = Frame::command(&sent, now).unwrap();
            frame.write(&mut wire).unwrap();
            let read = Frame::read(wire.as_slice()).unwrap();
            let got = read.into_command(now, caps).unwrap();
            let marks = got.cue().unwrap().text().unwrap().marks();
            assert_eq!(marks.numbers, [0..1, 9..10]);
            // The numbers have their own look and face, the reference has not.
            assert_eq!(marks.number_look.percent, 85);
            assert_eq!(marks.number_look.color, Some([1, 2, 3]));
            assert_eq!(marks.reference_look, Default::default());
            let faces = got.cue().unwrap().text().unwrap().faces();
            let number = faces.number.as_ref().unwrap();
            assert_eq!(&number.font[..], crate::fonts::BUNDLED);
            assert!(number.italic && !number.synth_bold);
            assert!(faces.reference.is_none());
            assert_eq!((marks.reference.clone(), marks.side), (Some(16..31), side));
        }
    }

    #[test]
    fn preparation_overload_consumes_identity_without_replacing_live() {
        let now = Instant::now();
        let mut renderer = RendererSession::new(Epoch(42));
        renderer.accept(command(), now);
        renderer.present(now, |_| Ok(())).unwrap();
        for sequence in 2..1002 {
            let stamp = Stamp {
                epoch: Epoch(42),
                sequence,
            };
            assert_eq!(
                renderer.reject_overload(stamp, Lane::Cue).outcome,
                Outcome::Rejected(DeliveryError::Busy)
            );
            assert_eq!(renderer.applied().unwrap().version().revision, 23);
            assert!(renderer.pending().is_none());
        }
        assert_eq!(
            renderer
                .reject_overload(
                    Stamp {
                        epoch: Epoch(42),
                        sequence: 1001
                    },
                    Lane::Cue
                )
                .outcome,
            Outcome::Rejected(DeliveryError::Stale)
        );
        assert_eq!(
            renderer
                .reject_overload(
                    Stamp {
                        epoch: Epoch(99),
                        sequence: 1002
                    },
                    Lane::Cue
                )
                .outcome,
            Outcome::Rejected(DeliveryError::WrongEpoch)
        );
    }

    const PART: Clip = Clip {
        start: 2_500,
        end: Some(0x01_02_03_04),
        level: Level {
            percent: 35,
            muted: true,
        },
    };

    fn video_command(path: &str, aspect: crate::background::Aspect, repeat: bool) -> Command {
        let now = Instant::now();
        let source = VideoSource {
            path: path.into(),
            aspect,
            repeat,
            clip: PART,
        };
        let cue = PreparedCue::from_owned(
            ContentVersion { id: 7, revision: 1 },
            Extent {
                width: 64,
                height: 36,
            },
            PreparedBackground::Video {
                version: ContentVersion {
                    id: 99,
                    revision: 2,
                },
                source: Arc::new(source),
            },
            None,
            RendererCapabilities {
                max_texture_dimension: 2048,
            },
        )
        .unwrap();
        let mut d = Delivery::new(Epoch(42));
        d.submit(Arc::new(cue), Lane::Cue, now, now + Duration::from_secs(2))
            .unwrap();
        d.take_next().unwrap()
    }

    fn wire(frame: &Frame) -> Vec<u8> {
        let mut bytes = Vec::new();
        frame.write(&mut bytes).unwrap();
        bytes
    }

    /// An absolute local path on this platform.
    fn local(path: &str) -> String {
        if cfg!(windows) {
            format!("C:{}", path.replace('/', "\\"))
        } else {
            path.to_owned()
        }
    }

    #[test]
    fn video_backgrounds_round_trip_their_path_aspect_and_repeat() {
        let caps = RendererCapabilities {
            max_texture_dimension: 2048,
        };
        for (aspect, repeat) in [
            (crate::background::Aspect::Zoom, true),
            (crate::background::Aspect::Maintain, false),
            (crate::background::Aspect::Stretch, true),
        ] {
            let path = local("/profile/Resources/Videos/Wäves.mp4");
            let command = video_command(&path, aspect, repeat);
            let bytes = wire(&Frame::command(&command, Instant::now()).unwrap());
            let decoded = Frame::read(&bytes[..])
                .unwrap()
                .into_command(Instant::now(), caps)
                .unwrap();
            let PreparedBackground::Video { version, source } = decoded.cue().unwrap().background()
            else {
                panic!("a video background");
            };
            assert_eq!(
                *version,
                ContentVersion {
                    id: 99,
                    revision: 2
                }
            );
            assert_eq!(source.path, std::path::Path::new(&path));
            assert_eq!((source.aspect, source.repeat), (aspect, repeat));
            assert_eq!(source.clip, PART);
        }
        // Bad aspect, repeat or clip bytes and a refused path fail framing.
        let command = video_command(&local("/v.mp4"), crate::background::Aspect::Zoom, true);
        let bytes = wire(&Frame::command(&command, Instant::now()).unwrap());
        // Body: 8 header + 4 length + 61 metadata, tag 2, 24 version bytes.
        let aspect_at = 8 + 4 + 61 + 1 + 24;
        for (at, value) in [(aspect_at, 3u8), (aspect_at + 1, 2), (aspect_at + 10, 101)] {
            let mut bad = bytes.clone();
            bad[at] = value;
            assert!(
                Frame::read(&bad[..])
                    .unwrap()
                    .into_command(Instant::now(), caps)
                    .is_err(),
                "{at}"
            );
        }
        let path_at = aspect_at + 2 + Clip::BYTES + 4;
        let mut relative = bytes.clone();
        relative[path_at..path_at + 2].copy_from_slice(b"vv");
        assert!(
            Frame::read(&relative[..])
                .unwrap()
                .into_command(Instant::now(), caps)
                .is_err(),
            "a relative path never becomes a cue"
        );
        // Builders refuse what the decoder would refuse.
        let source = VideoSource {
            path: "http://example.com/v.mp4".into(),
            aspect: crate::background::Aspect::Zoom,
            repeat: true,
            clip: Clip::default(),
        };
        assert!(!source.is_valid());
    }

    #[test]
    fn media_commands_bypass_preparation_and_round_trip() {
        let now = Instant::now();
        let caps = RendererCapabilities {
            max_texture_dimension: 2048,
        };
        for action in [
            MediaAction::Play,
            MediaAction::Pause,
            MediaAction::Restart,
            MediaAction::Stop,
            MediaAction::Seek(Duration::ZERO),
            MediaAction::Seek(Duration::from_millis(5_000_123)),
        ] {
            let mut d = Delivery::new(Epoch(42));
            let stamp = d
                .submit_media(action, now, now + Duration::from_secs(1))
                .unwrap();
            let command = d.take_next().unwrap();
            assert_eq!(command.lane(), Lane::Transport);
            let frame = Frame::command(&command, now).unwrap();
            let bytes = wire(&frame);
            let read = Frame::read(&bytes[..]).unwrap();
            assert!(read.is_mask(), "no preparation for {action:?}");
            assert_eq!(read.command_stamp().unwrap(), stamp);
            let decoded = read.into_command(now, caps).unwrap();
            assert!(matches!(decoded.payload(), Payload::Media(a) if *a == action));
        }
        let mut d = Delivery::new(Epoch(42));
        d.submit_media(MediaAction::Play, now, now + Duration::from_secs(1))
            .unwrap();
        let play = wire(&Frame::command(&d.take_next().unwrap(), now).unwrap());
        // An unknown action, and a place for an action that takes none.
        for (at, value) in [(29, 6), (30, 1)] {
            let mut bytes = play.clone();
            bytes[8 + at] = value;
            let read = Frame::read(&bytes[..]).unwrap();
            assert!(read.into_command(now, caps).is_err(), "byte {at}");
        }
        for level in [
            Level::default(),
            Level {
                percent: 35,
                muted: true,
            },
        ] {
            let mut d = Delivery::new(Epoch(42));
            d.submit_level(level, now, now + Duration::from_secs(1))
                .unwrap();
            let mut bytes = wire(&Frame::command(&d.take_next().unwrap(), now).unwrap());
            let read = |bytes: &[u8]| Frame::read(bytes).unwrap().into_command(now, caps);
            let decoded = read(&bytes).unwrap();
            assert_eq!(decoded.lane(), Lane::Transport);
            assert!(matches!(decoded.payload(), Payload::Level(l) if *l == level));
            bytes[8 + 30] = 101;
            assert!(read(&bytes).is_err(), "louder than full");
        }
        let rows = Transitions {
            clear: Transition::default().with_kind(Kind::Push),
            ..Transitions::default()
        };
        let mut d = Delivery::new(Epoch(42));
        d.submit_transitions(rows, now, now + Duration::from_secs(1))
            .unwrap();
        let mut bytes = wire(&Frame::command(&d.take_next().unwrap(), now).unwrap());
        let read = |bytes: &[u8]| Frame::read(bytes).unwrap().into_command(now, caps);
        assert!(Frame::read(&bytes[..]).unwrap().is_mask(), "never waits");
        let decoded = read(&bytes).unwrap();
        assert_eq!(decoded.lane(), Lane::Transport);
        assert!(matches!(decoded.payload(), Payload::Transitions(r) if *r == rows));
        bytes[8 + 29] = 7;
        assert!(read(&bytes).is_err(), "a kind nobody knows");
    }

    #[test]
    fn each_kind_travels_only_on_its_lanes_and_old_or_unknown_lane_bytes_fail() {
        let now = Instant::now();
        let caps = RendererCapabilities {
            max_texture_dimension: 2048,
        };
        let deadline = now + Duration::from_secs(1);
        let mut d = Delivery::new(Epoch(42));
        d.submit_media(MediaAction::Pause, now, deadline).unwrap();
        let media = wire(&Frame::command(&d.take_next().unwrap(), now).unwrap());
        d.submit_mask(Layer::Black, now, deadline).unwrap();
        let mask = wire(&Frame::command(&d.take_next().unwrap(), now).unwrap());
        let cue = wire(&Frame::command(&command(), now).unwrap());
        let logo = {
            let cue = command().cue().unwrap().clone();
            let mut d = Delivery::new(Epoch(42));
            d.submit_logo(cue, now, deadline).unwrap();
            wire(&Frame::command(&d.take_next().unwrap(), now).unwrap())
        };
        // Lane byte offsets: v1 frames after the 8-byte header, v2 frames
        // after the header and the u32 body length.
        let lane_at = |bytes: &[u8]| if bytes[4] == 2 { 8 + 4 + 24 } else { 8 + 24 };
        let accepted = |bytes: &[u8], lane: u8| {
            let mut bytes = bytes.to_vec();
            let at = lane_at(&bytes);
            bytes[at] = lane;
            let frame = Frame::read(&bytes[..]).unwrap();
            let lane = frame.command_lane().ok();
            let decoded = frame.into_command(now, caps).ok().map(|c| c.lane());
            assert_eq!(lane, decoded, "command_lane and into_command agree");
            decoded
        };
        // MEDIA: Transport only; the Safety byte of the previous revision fails.
        assert_eq!(accepted(&media, 2), Some(Lane::Transport));
        assert_eq!(accepted(&media, 1), None, "old revision's Safety lane");
        assert_eq!(accepted(&media, 0), None);
        // MASK: Safety only.
        assert_eq!(accepted(&mask, 1), Some(Lane::Safety));
        assert_eq!(accepted(&mask, 2), None);
        assert_eq!(accepted(&mask, 0), None);
        // Slides: Cue or the Safety replacement lane, never Transport.
        assert_eq!(accepted(&cue, 0), Some(Lane::Cue));
        assert_eq!(accepted(&cue, 1), Some(Lane::Safety));
        assert_eq!(accepted(&cue, 2), None);
        // The logo: Cue only.
        assert_eq!(accepted(&logo, 0), Some(Lane::Cue));
        assert_eq!(accepted(&logo, 1), None);
        assert_eq!(accepted(&logo, 2), None);
        for bytes in [&media, &mask, &cue, &logo] {
            for lane in [3, 0x7f, 0xff] {
                assert_eq!(accepted(bytes, lane), None, "unknown lane {lane}");
            }
        }
        // The sender refuses what the receiver would refuse.
        for (lane, payload) in [
            (Lane::Safety, Payload::Media(MediaAction::Play)),
            (Lane::Transport, Payload::Mask(Layer::Clear)),
            (
                Lane::Transport,
                Payload::Scene(command().cue().unwrap().clone()),
            ),
            (
                Lane::Safety,
                Payload::Logo(command().cue().unwrap().clone()),
            ),
        ] {
            let command = Command::from_wire(command().stamp(), lane, payload, deadline);
            assert!(Frame::command(&command, now).is_err(), "{lane:?}");
        }
    }

    #[test]
    fn status_frames_round_trip_and_reject_unknown_states() {
        let status = MediaStatus {
            scene: ContentVersion {
                id: u128::MAX - 3,
                revision: 9,
            },
            state: PlayState::Playing,
            position: Duration::from_millis(61_250),
            duration: Some(Duration::from_secs(90)),
            audio: AudioState::NoDevice,
        };
        let bytes = wire(&Frame::status(Epoch(5), status));
        let frame = Frame::read(&bytes[..]).unwrap();
        assert!(frame.is_status() && !frame.is_acknowledgment());
        assert!(frame.command_stamp().is_err(), "never a command");
        assert_eq!(frame.into_status().unwrap(), (Epoch(5), status));
        let unknown = MediaStatus {
            duration: None,
            ..status
        };
        let bytes = wire(&Frame::status(Epoch(5), unknown));
        assert_eq!(
            Frame::read(&bytes[..]).unwrap().into_status().unwrap().1,
            unknown
        );
        let mut bad = bytes.clone();
        bad[8 + 40] = 5;
        assert!(Frame::read(&bad[..]).unwrap().into_status().is_err());
        let mut bad_audio = bytes.clone();
        bad_audio[8 + 49] = 4;
        assert!(Frame::read(&bad_audio[..]).unwrap().into_status().is_err());
        assert!(
            Frame::read(&wire(&Frame::ready(Epoch(5), 8))[..])
                .unwrap()
                .into_status()
                .is_err()
        );
    }

    #[test]
    fn a_status_offer_is_written_without_a_receipt_slot_and_latest_wins() {
        struct Sink(Arc<std::sync::Mutex<Vec<u8>>>);
        impl Write for Sink {
            fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
                self.0.lock().unwrap().extend_from_slice(buf);
                Ok(buf.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let written = Arc::new(std::sync::Mutex::new(Vec::new()));
        let workers = PipeWorkers::with_wake(io::empty(), Sink(written.clone()), || {}).unwrap();
        let status = |ms| MediaStatus {
            scene: ContentVersion { id: 1, revision: 1 },
            state: PlayState::Playing,
            position: Duration::from_millis(ms),
            duration: None,
            audio: AudioState::None,
        };
        // Offered faster than the writer looks: only the latest is written.
        workers.offer_status(Frame::status(Epoch(1), status(1)));
        workers.offer_status(Frame::status(Epoch(1), status(2)));
        // Receipts keep all four queue slots.
        for _ in 0..4 {
            let _ = workers.try_send(Frame::ready(Epoch(1), 8));
        }
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let bytes = written.lock().unwrap().clone();
            let mut reader = &bytes[..];
            let mut frames = Vec::new();
            while let Ok(frame) = Frame::read(&mut reader) {
                frames.push(frame);
            }
            let statuses: Vec<_> = frames
                .into_iter()
                .filter(Frame::is_status)
                .map(|f| f.into_status().unwrap().1.position)
                .collect();
            if !statuses.is_empty() {
                assert_eq!(statuses, [Duration::from_millis(2)]);
                break;
            }
            assert!(Instant::now() < deadline, "status written");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn alert_lists_round_trip_and_out_of_bounds_lists_are_refused() {
        let now = Instant::now();
        let caps = RendererCapabilities {
            max_texture_dimension: 2048,
        };
        let countdown = |target, format, overrun| Timer::Countdown {
            target,
            format,
            overrun,
        };
        let timers = vec![
            Timer::Clock("\u{1F552}".repeat(clocks::MAX_PATTERN)),
            countdown(Target::At(1 << 33), clocks::Format::HoursMinutes, true),
            countdown(
                Target::Service(
                    Part::Either,
                    Moment {
                        start: 1 << 32,
                        end: (1 << 32) + 1,
                    },
                    Language::Indonesian,
                ),
                clocks::Format::MinutesSeconds,
                true,
            ),
            countdown(
                Target::After(300),
                clocks::Format::HoursMinutesSeconds,
                false,
            ),
        ];
        let text =
            "\u{1F697}".repeat(alerts::MAX_MESSAGE_CHARS - 4) + &alerts::MARK.to_string().repeat(4);
        let list = AlertList {
            revision: 0x0102_0304_0506,
            extent: Extent {
                width: 1920,
                height: 1080,
            },
            look: Look {
                nursery: Backing {
                    color: [1, 2, 3],
                    opacity: 40,
                },
                corner: Corner::BottomLeft,
                message: Backing {
                    color: [4, 5, 6],
                    opacity: 70,
                },
                edge: Edge::Top,
                speed: 9,
            },
            // Every count and text at its bound still fits one frame.
            nursery: (1..=8)
                .map(|id| Nursery {
                    id,
                    text: "\u{1F6BC}".repeat(alerts::MAX_NURSERY_CHARS),
                    lifetime: (id > 1).then(|| Duration::from_millis(u64::from(id) * 1500)),
                })
                .collect(),
            messages: (9..=16)
                .map(|id| Message {
                    passes: (id > 9).then_some(id as u8),
                    display: Display::ALL[id as usize % 3],
                    style: alerts::template::Style {
                        color: Some([id as u8, 0, 1]),
                        italic: true,
                        underline: id % 2 == 0,
                        shadow: true,
                        outline: true,
                        ..Default::default()
                    }
                    .text([0; 3], crate::format::Align::Right),
                    timers: timers.clone(),
                    until: (id == 9).then_some(2),
                    ..Message::simple(id, text.clone(), [0; 3])
                })
                .collect(),
            hidden: true,
            jump: Some(Jump { turn: 77, id: 12 }),
        };
        let encode = |list: &AlertList| {
            let mut d = Delivery::new(Epoch(42));
            d.submit_alerts(Arc::new(list.clone()), now, now + Duration::from_secs(2))
                .unwrap();
            Frame::command(&d.take_next().unwrap(), now)
        };
        let decode = |bytes: &[u8]| Frame::read(bytes)?.into_command(now, caps);
        let bytes = wire(&encode(&list).unwrap());
        let frame = Frame::read(&bytes[..]).unwrap();
        assert!(frame.is_alerts() && !frame.is_mask());
        let command = decode(&bytes).unwrap();
        assert_eq!(command.lane(), Lane::Alerts);
        let Payload::Alerts(got) = command.payload() else {
            panic!("alerts");
        };
        assert_eq!(**got, list);

        for cut in 0..bytes.len() {
            assert!(decode(&bytes[..cut]).is_err(), "cut at {cut}");
        }
        // Stream wire: 8-byte header, 4-byte length, 29 bytes of command,
        // then revision (8), extent (8), nursery box (4), corner, message box
        // (4), edge, speed, hidden, jump (8) and the nursery count.
        let look = 8 + 4 + 29 + 16;
        for (at, value, what) in [
            (8 + 24, 1, "another lane"),
            (look + 3, 101, "nursery opacity"),
            (look + 4, 4, "corner"),
            (look + 10, 0, "speed"),
            (look + 11, 2, "hidden"),
            (look + 20, 9, "nursery count"),
        ] {
            let mut bad = bytes.clone();
            bad[at + if at == 8 + 24 { 4 } else { 0 }] = value;
            assert!(decode(&bad).is_err(), "{what}");
        }
        let mut trailing = bytes.clone();
        trailing.push(0);
        let size = (trailing.len() - 12) as u32;
        trailing[8..12].copy_from_slice(&size.to_le_bytes());
        assert!(decode(&trailing).is_err(), "trailing bytes");
        let mut same = list.clone();
        same.messages[0].id = 1;
        assert!(encode(&same).is_err(), "an id used twice is not even sent");
        for (what, edit) in [
            (
                "a mark without its timer",
                (|m| drop(m.timers.pop())) as fn(&mut Message),
            ),
            ("no such timer to wait for", |m| m.until = Some(4)),
            ("a count and a timer to wait for", |m| m.passes = Some(1)),
        ] {
            let mut bad = list.clone();
            edit(&mut bad.messages[0]);
            assert!(encode(&bad).is_err(), "{what}");
        }

        // A font travels once, however many messages use it.
        let mut fonts = list.clone();
        let format = |bold| crate::format::SlideFormat {
            bold: Some(bold),
            ..Default::default()
        };
        let face = |bold| {
            let face = crate::fonts::Resolved::bundled(&format(bold));
            Some(face.face().clone())
        };
        fonts.messages[1].face = face(false);
        fonts.messages[2].face = face(true);
        fonts.messages[5].face = face(false);
        let sent = wire(&encode(&fonts).unwrap());
        let faces = crate::fonts::BUNDLED.len() + crate::fonts::BUNDLED_BOLD.len();
        assert_eq!(sent.len(), bytes.len() + faces + 2 * (16 + 8 + 4 + 4));
        let command = decode(&sent).unwrap();
        let Payload::Alerts(got) = command.payload() else {
            panic!("alerts");
        };
        assert_eq!(**got, fonts);
        let face = got.messages[2].face.as_ref().unwrap();
        assert_eq!(face.bytes(), crate::fonts::BUNDLED_BOLD);
        let small = RendererCapabilities {
            max_texture_dimension: 1024,
        };
        assert!(frame.into_command(now, small).is_err());
    }

    #[test]
    fn alert_reports_round_trip_and_do_not_displace_a_video_report() {
        let report = Report {
            revision: 9,
            current: 70_000,
            expired: 0b101,
            done: [1, 2, 3, 4, 5, 6, 7, 8],
            over: 0b1000_0010,
        };
        let bytes = wire(&Frame::alert_report(Epoch(42), report));
        let read = || Frame::read(&bytes[..]).unwrap();
        assert_eq!(read().into_alert_report().unwrap(), (Epoch(42), report));
        assert!(read().into_status().is_err());

        #[derive(Clone, Default)]
        struct Shared(Arc<std::sync::Mutex<Vec<u8>>>);
        impl Write for Shared {
            fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
                self.0.lock().unwrap().extend_from_slice(buf);
                Ok(buf.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let written = Shared::default();
        let workers = PipeWorkers::new(io::empty(), written.clone()).unwrap();
        let status = MediaStatus {
            scene: ContentVersion { id: 1, revision: 1 },
            state: PlayState::Playing,
            position: Duration::ZERO,
            duration: None,
            audio: AudioState::None,
        };
        workers.offer_status(Frame::status(Epoch(42), status));
        workers.offer_status(Frame::alert_report(Epoch(42), report));
        let end = Instant::now() + Duration::from_secs(5);
        let both = 2 * HEADER + 50 + 38;
        while written.0.lock().unwrap().len() < both {
            assert!(Instant::now() < end, "both reports are written");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}
