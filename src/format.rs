//! Per-slide text formatting (EW8-OBS-028..030, EW8-OBS-033) and slide timing
//! (EW8-OBS-105), which a theme may give like the rest. No GPUI types.
//!
//! Every field is an override: `None` keeps the default look, so a song
//! without formatting renders exactly as before. Some values are explicit
//! "off" settings (`Outline { enabled: false, .. }`) that stay distinct from
//! `None` so a later theme default cannot turn them back on.

use crate::{capitals::Capitals, timing::Timing};

/// Largest family name kept; installed names are far shorter.
pub const MAX_FONT_NAME: usize = 128;
/// Same cap as the audience text preparer.
pub const MAX_FIXED_SIZE: u16 = 288;
pub const MAX_OUTLINE_SIZE: u8 = 50;
pub const MAX_SHADOW_OFFSET: u8 = 100;
pub const MAX_SHADOW_BLUR: u8 = 50;
pub const MAX_OPACITY: u8 = 100;
/// Largest text margin, in 1080-reference px per side (themes, M1-08). Two
/// opposite margins still leave 280 of 1080 lines and 1120 of 1920 columns.
pub const MAX_MARGIN: u16 = 400;
/// Encoded size bound, checked by storage before decoding.
pub const MAX_ENCODED: usize = 256;

const CODEC: u8 = 1;
const FIELDS: u16 = 12;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Size {
    /// EW "Resize text to fit element".
    Auto,
    /// EW "Do not auto size text" with this point size.
    Fixed(u16),
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum VAlign {
    Top,
    Middle,
    Bottom,
}

/// EW outline type None/Outer/Center/Inner (`edge`).
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub struct Outline {
    pub enabled: bool,
    pub color: [u8; 3],
    pub size: u8,
    pub opacity: u8,
    /// Left out of `encode`, as `SlideFormat::capitals` is.
    pub edge: LineEdge,
}

/// Where an outline is drawn, and its corners.
#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq)]
pub struct LineEdge {
    pub place: LinePlace,
    pub join: Join,
}

impl LineEdge {
    pub const OUTER: Self = Self {
        place: LinePlace::Outer,
        join: Join::Round,
    };
}

/// On which side of the edge of the letters.
#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq)]
pub enum LinePlace {
    #[default]
    Outer,
    /// Half of it on each side.
    Center,
    Inner,
}

impl LinePlace {
    pub const ALL: [Self; 3] = [Self::Outer, Self::Center, Self::Inner];
}

#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq)]
pub enum Join {
    #[default]
    Round,
    Bevel,
    Miter,
}

impl Join {
    pub const ALL: [Self; 3] = [Self::Round, Self::Bevel, Self::Miter];
}

/// Superscript and Subscript of the words as a whole.
#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq)]
pub enum Script {
    #[default]
    Normal,
    Super,
    Sub,
}

impl Script {
    pub const ALL: [Self; 3] = [Self::Normal, Self::Super, Self::Sub];

    /// How large its letters are, in the size of the words.
    pub fn share(self) -> f32 {
        match self {
            Self::Normal => 1.,
            _ => 0.65,
        }
    }

    /// How far they are above the middle of their line, in the size of the words.
    /// Either way they stay inside the line.
    pub fn lift(self) -> f32 {
        match self {
            Self::Normal => 0.,
            Self::Super => 0.2,
            Self::Sub => -0.22,
        }
    }
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub struct Shadow {
    pub enabled: bool,
    pub color: [u8; 3],
    /// Degrees, EW dial convention (315 = down-right on the observed theme).
    pub angle: u16,
    pub offset: u8,
    pub blur: u8,
    pub opacity: u8,
}

/// Text › Layout margins (EW8-OBS-030), in 1080-reference px: the text box
/// is the canvas inset by these on each side. `None` on a format keeps
/// Sela's fixed 32 px renderer inset.
#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq)]
pub struct Margins {
    pub left: u16,
    pub right: u16,
    pub top: u16,
    pub bottom: u16,
}

impl Margins {
    pub fn is_valid(&self) -> bool {
        [self.left, self.right, self.top, self.bottom]
            .iter()
            .all(|m| *m <= MAX_MARGIN)
    }
}

#[derive(Clone, Debug, Default, Hash, PartialEq, Eq)]
pub struct SlideFormat {
    pub font: Option<String>,
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub underline: Option<bool>,
    pub size: Option<Size>,
    pub color: Option<[u8; 3]>,
    pub align: Option<Align>,
    pub valign: Option<VAlign>,
    pub outline: Option<Outline>,
    pub shadow: Option<Shadow>,
    /// Text box margins (M1-08 theme layout; field 10 of the codec).
    pub margins: Option<Margins>,
    /// When the next slide follows by itself; `None` is On Click.
    pub timing: Option<Timing>,
    /// Only the fonts of Options say it so far (M1-16a), and `settings` has keys of
    /// its own for it: `encode` leaves it out. So it is with the three below.
    pub capitals: Option<Capitals>,
    pub script: Option<Script>,
    /// Of the letters, in percent. Outline and shadow have their own.
    pub opacity: Option<u8>,
    /// Long lines are broken where the box ends. Lines of Bible verses always are.
    pub wrap: Option<bool>,
}

impl SlideFormat {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// The words are written in capitals, so they are wider than in the song.
    pub fn in_capitals(&self) -> bool {
        self.capitals.is_some_and(|how| how != Capitals::AsWritten)
    }

    /// Only how words stand in their box: size, vertical place and margins.
    pub fn placement(&self) -> Self {
        Self {
            size: self.size,
            valign: self.valign,
            margins: self.margins,
            ..Self::default()
        }
    }

    /// What it says of words wherever they stand: not their size, their place in a
    /// box or its margins.
    pub(crate) fn text_look(&self) -> Self {
        Self {
            size: None,
            valign: None,
            margins: None,
            timing: None,
            ..self.clone()
        }
    }

    /// This format's fields over `base`: every field set here wins, every
    /// unset field takes `base`'s value. Lays a slide's own format over its
    /// theme, field by field (M1-08 inheritance).
    pub fn over(&self, base: &SlideFormat) -> SlideFormat {
        SlideFormat {
            font: self.font.clone().or_else(|| base.font.clone()),
            bold: self.bold.or(base.bold),
            italic: self.italic.or(base.italic),
            underline: self.underline.or(base.underline),
            size: self.size.or(base.size),
            color: self.color.or(base.color),
            align: self.align.or(base.align),
            valign: self.valign.or(base.valign),
            outline: self.outline.or(base.outline),
            shadow: self.shadow.or(base.shadow),
            margins: self.margins.or(base.margins),
            timing: self.timing.or(base.timing),
            capitals: self.capitals.or(base.capitals),
            script: self.script.or(base.script),
            opacity: self.opacity.or(base.opacity),
            wrap: self.wrap.or(base.wrap),
        }
    }

    /// What `encode` keeps.
    pub fn stored(&self) -> Self {
        Self {
            capitals: None,
            script: None,
            opacity: None,
            wrap: None,
            outline: self.outline.map(|outline| Outline {
                edge: LineEdge::default(),
                ..outline
            }),
            ..self.clone()
        }
    }

    pub fn is_valid(&self) -> bool {
        let font = self.font.as_deref().is_none_or(|name| {
            !name.trim().is_empty()
                && name.len() <= MAX_FONT_NAME
                && !name.chars().any(char::is_control)
        });
        let size = !matches!(self.size, Some(Size::Fixed(s)) if !(1..=MAX_FIXED_SIZE).contains(&s));
        let outline = self
            .outline
            .is_none_or(|o| (1..=MAX_OUTLINE_SIZE).contains(&o.size) && o.opacity <= MAX_OPACITY);
        let shadow = self.shadow.is_none_or(|s| {
            s.angle < 360
                && s.offset <= MAX_SHADOW_OFFSET
                && s.blur <= MAX_SHADOW_BLUR
                && s.opacity <= MAX_OPACITY
        });
        let margins = self.margins.is_none_or(|m| m.is_valid());
        let timing = self.timing.is_none_or(|t| t.is_valid());
        let opacity = self.opacity.is_none_or(|o| o <= MAX_OPACITY);
        font && size && outline && shadow && margins && timing && opacity
    }

    /// Canonical bytes: codec, presence mask, then present fields in order.
    /// Callers store nothing for the default format.
    pub fn encode(&self) -> Vec<u8> {
        let mut mask = 0u16;
        let mut body = Vec::new();
        let mut field = |bit: u16, present: bool| {
            if present {
                mask |= 1 << bit;
            }
            present
        };
        if field(0, self.font.is_some()) {
            let name = self.font.as_deref().unwrap_or_default().as_bytes();
            body.push(name.len() as u8);
            body.extend_from_slice(name);
        }
        for (bit, flag) in [(1, self.bold), (2, self.italic), (3, self.underline)] {
            if field(bit, flag.is_some()) {
                body.push(u8::from(flag == Some(true)));
            }
        }
        if field(4, self.size.is_some()) {
            match self.size {
                Some(Size::Fixed(size)) => {
                    body.push(1);
                    body.extend_from_slice(&size.to_le_bytes());
                }
                _ => body.push(0),
            }
        }
        if let Some(color) = self.color.filter(|_| field(5, true)) {
            body.extend_from_slice(&color);
        }
        if let Some(align) = self.align.filter(|_| field(6, true)) {
            body.push(align as u8);
        }
        if let Some(valign) = self.valign.filter(|_| field(7, true)) {
            body.push(valign as u8);
        }
        if let Some(o) = self.outline.filter(|_| field(8, true)) {
            body.push(u8::from(o.enabled));
            body.extend_from_slice(&o.color);
            body.extend_from_slice(&[o.size, o.opacity]);
        }
        if let Some(s) = self.shadow.filter(|_| field(9, true)) {
            body.push(u8::from(s.enabled));
            body.extend_from_slice(&s.color);
            body.extend_from_slice(&s.angle.to_le_bytes());
            body.extend_from_slice(&[s.offset, s.blur, s.opacity]);
        }
        if let Some(m) = self.margins.filter(|_| field(10, true)) {
            for side in [m.left, m.right, m.top, m.bottom] {
                body.extend_from_slice(&side.to_le_bytes());
            }
        }
        if let Some(timing) = self.timing.filter(|_| field(11, true)) {
            body.extend_from_slice(&timing.to_bytes());
        }
        let mut out = vec![CODEC];
        out.extend_from_slice(&mask.to_le_bytes());
        out.extend_from_slice(&body);
        out
    }

    /// Strict inverse of `encode`: unknown codec or fields, trailing bytes,
    /// out-of-range values and the (never stored) default are all rejected.
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        if bytes.len() > MAX_ENCODED {
            return None;
        }
        let mut r = Reader(bytes);
        if r.u8()? != CODEC {
            return None;
        }
        let mask = u16::from_le_bytes(r.take(2)?.try_into().ok()?);
        if mask == 0 || mask >> FIELDS != 0 {
            return None;
        }
        let has = |bit: u16| mask & (1 << bit) != 0;
        let mut format = Self::default();
        if has(0) {
            let len = usize::from(r.u8()?);
            format.font = Some(std::str::from_utf8(r.take(len)?).ok()?.to_owned());
        }
        for bit in 1..=3 {
            if has(bit) {
                let value = Some(r.flag()?);
                match bit {
                    1 => format.bold = value,
                    2 => format.italic = value,
                    _ => format.underline = value,
                }
            }
        }
        if has(4) {
            format.size = Some(match r.u8()? {
                0 => Size::Auto,
                1 => Size::Fixed(u16::from_le_bytes(r.take(2)?.try_into().ok()?)),
                _ => return None,
            });
        }
        if has(5) {
            format.color = Some(r.rgb()?);
        }
        if has(6) {
            format.align = Some(match r.u8()? {
                0 => Align::Left,
                1 => Align::Center,
                2 => Align::Right,
                _ => return None,
            });
        }
        if has(7) {
            format.valign = Some(match r.u8()? {
                0 => VAlign::Top,
                1 => VAlign::Middle,
                2 => VAlign::Bottom,
                _ => return None,
            });
        }
        if has(8) {
            format.outline = Some(Outline {
                enabled: r.flag()?,
                color: r.rgb()?,
                size: r.u8()?,
                opacity: r.u8()?,
                edge: LineEdge::default(),
            });
        }
        if has(9) {
            format.shadow = Some(Shadow {
                enabled: r.flag()?,
                color: r.rgb()?,
                angle: u16::from_le_bytes(r.take(2)?.try_into().ok()?),
                offset: r.u8()?,
                blur: r.u8()?,
                opacity: r.u8()?,
            });
        }
        if has(10) {
            format.margins = Some(Margins {
                left: r.u16()?,
                right: r.u16()?,
                top: r.u16()?,
                bottom: r.u16()?,
            });
        }
        if has(11) {
            let bytes = r.take(Timing::BYTES)?.try_into().ok()?;
            format.timing = Some(Timing::from_bytes(bytes)?);
        }
        (r.0.is_empty() && format.is_valid()).then_some(format)
    }
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take(&mut self, len: usize) -> Option<&[u8]> {
        let (head, rest) = self.0.split_at_checked(len)?;
        self.0 = rest;
        Some(head)
    }
    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    fn flag(&mut self) -> Option<bool> {
        match self.u8()? {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }
    fn rgb(&mut self) -> Option<[u8; 3]> {
        self.take(3)?.try_into().ok()
    }
    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn full() -> SlideFormat {
        SlideFormat {
            font: Some("Tahoma".into()),
            bold: Some(true),
            italic: Some(false),
            underline: Some(true),
            size: Some(Size::Fixed(78)),
            color: Some([255, 128, 0]),
            align: Some(Align::Right),
            valign: Some(VAlign::Bottom),
            outline: Some(Outline {
                enabled: true,
                color: [0, 0, 0],
                size: 7,
                opacity: 100,
                edge: LineEdge::default(),
            }),
            shadow: Some(Shadow {
                enabled: true,
                color: [0, 0, 0],
                angle: 315,
                offset: 18,
                blur: 9,
                opacity: 90,
            }),
            margins: Some(Margins {
                left: 23,
                right: 23,
                top: 14,
                bottom: 14,
            }),
            timing: Some(Timing {
                advance: crate::timing::Advance::Fixed,
                delay: 5000,
                looped: false,
            }),
            capitals: None,
            script: None,
            opacity: None,
            wrap: None,
        }
    }

    #[test]
    fn over_takes_each_set_field_and_falls_back_per_field() {
        let theme = full();
        let slide = SlideFormat {
            italic: Some(true),
            outline: Some(Outline {
                enabled: false,
                ..theme.outline.unwrap()
            }),
            margins: Some(Margins::default()),
            ..Default::default()
        };
        let merged = slide.over(&theme);
        assert_eq!(merged.italic, Some(true), "slide wins");
        assert_eq!(merged.font, theme.font, "theme fills the gap");
        assert_eq!(merged.bold, theme.bold);
        // An explicit "off" on the slide is not re-enabled by the theme.
        assert!(!merged.outline.unwrap().enabled);
        assert_eq!(merged.margins, Some(Margins::default()));
        // What only Options say, each way around.
        let font = SlideFormat {
            capitals: Some(Capitals::Lines),
            script: Some(Script::Super),
            opacity: Some(40),
            wrap: Some(true),
            ..Default::default()
        };
        assert_eq!(SlideFormat::default().over(&font), font);
        assert_eq!(font.over(&SlideFormat::default()), font);
        assert!(font.stored().is_default());
        assert_eq!(SlideFormat::default().over(&theme), theme);
        assert_eq!(theme.over(&SlideFormat::default()), theme);
        assert_eq!(slide.over(&SlideFormat::default()), slide);
    }

    #[test]
    fn every_field_round_trips_alone_and_together() {
        let all = full();
        assert_eq!(SlideFormat::decode(&all.encode()), Some(all.clone()));
        let singles = [
            SlideFormat {
                font: all.font.clone(),
                ..Default::default()
            },
            SlideFormat {
                bold: Some(false),
                ..Default::default()
            },
            SlideFormat {
                italic: Some(true),
                ..Default::default()
            },
            SlideFormat {
                underline: Some(false),
                ..Default::default()
            },
            SlideFormat {
                size: Some(Size::Auto),
                ..Default::default()
            },
            SlideFormat {
                color: all.color,
                ..Default::default()
            },
            SlideFormat {
                align: Some(Align::Left),
                ..Default::default()
            },
            SlideFormat {
                valign: Some(VAlign::Top),
                ..Default::default()
            },
            SlideFormat {
                outline: Some(Outline {
                    enabled: false,
                    ..all.outline.unwrap()
                }),
                ..Default::default()
            },
            SlideFormat {
                shadow: all.shadow,
                ..Default::default()
            },
            SlideFormat {
                margins: all.margins,
                ..Default::default()
            },
            SlideFormat {
                timing: all.timing,
                ..Default::default()
            },
        ];
        for (bit, format) in singles.iter().enumerate() {
            let bytes = format.encode();
            assert_eq!(u16::from_le_bytes([bytes[1], bytes[2]]), 1 << bit);
            assert_eq!(SlideFormat::decode(&bytes).as_ref(), Some(format));
        }
        let unicode = SlideFormat {
            font: Some("思源黑体 Ünïcode".into()),
            ..Default::default()
        };
        assert_eq!(SlideFormat::decode(&unicode.encode()), Some(unicode));
    }

    #[test]
    fn decode_rejects_default_unknown_truncated_trailing_and_out_of_range() {
        let bytes = full().encode();
        assert_eq!(SlideFormat::decode(&SlideFormat::default().encode()), None);
        assert_eq!(SlideFormat::decode(&[]), None);
        let mut codec = bytes.clone();
        codec[0] = 2;
        assert_eq!(SlideFormat::decode(&codec), None);
        let mut unknown = bytes.clone();
        unknown[2] |= 0x10;
        assert_eq!(SlideFormat::decode(&unknown), None);
        for len in 0..bytes.len() {
            assert_eq!(SlideFormat::decode(&bytes[..len]), None, "{len}");
        }
        let mut trailing = bytes.clone();
        trailing.push(0);
        assert_eq!(SlideFormat::decode(&trailing), None);
        assert_eq!(SlideFormat::decode(&vec![1; MAX_ENCODED + 1]), None);
        // flag 2, alignment 3, size tag 2, fixed size 0 and 289, bad UTF-8.
        for bytes in [
            vec![1, 0b10, 0, 2],
            vec![1, 0b100_0000, 0, 3],
            vec![1, 0b1_0000, 0, 2],
            vec![1, 0b1_0000, 0, 1, 0, 0],
            vec![1, 0b1_0000, 0, 1, 33, 1],
            vec![1, 1, 0, 2, 0xff, 0xfe],
        ] {
            assert_eq!(SlideFormat::decode(&bytes), None, "{bytes:?}");
        }
    }

    #[test]
    fn validation_bounds() {
        let base = full();
        assert!(base.is_valid());
        let invalid = [
            SlideFormat {
                font: Some(" ".into()),
                ..base.clone()
            },
            SlideFormat {
                font: Some("a".repeat(MAX_FONT_NAME + 1)),
                ..base.clone()
            },
            SlideFormat {
                font: Some("Tab\tName".into()),
                ..base.clone()
            },
            SlideFormat {
                size: Some(Size::Fixed(0)),
                ..base.clone()
            },
            SlideFormat {
                size: Some(Size::Fixed(MAX_FIXED_SIZE + 1)),
                ..base.clone()
            },
            SlideFormat {
                outline: Some(Outline {
                    size: 0,
                    ..base.outline.unwrap()
                }),
                ..base.clone()
            },
            SlideFormat {
                outline: Some(Outline {
                    opacity: MAX_OPACITY + 1,
                    ..base.outline.unwrap()
                }),
                ..base.clone()
            },
            SlideFormat {
                shadow: Some(Shadow {
                    angle: 360,
                    ..base.shadow.unwrap()
                }),
                ..base.clone()
            },
            SlideFormat {
                shadow: Some(Shadow {
                    offset: MAX_SHADOW_OFFSET + 1,
                    ..base.shadow.unwrap()
                }),
                ..base.clone()
            },
            SlideFormat {
                shadow: Some(Shadow {
                    blur: MAX_SHADOW_BLUR + 1,
                    ..base.shadow.unwrap()
                }),
                ..base.clone()
            },
            SlideFormat {
                margins: Some(Margins {
                    left: MAX_MARGIN + 1,
                    ..Margins::default()
                }),
                ..base.clone()
            },
            SlideFormat {
                timing: Some(Timing {
                    delay: Timing::LONGEST + 1,
                    ..base.timing.unwrap()
                }),
                ..base.clone()
            },
        ];
        for format in invalid {
            assert!(!format.is_valid(), "{format:?}");
            assert_eq!(SlideFormat::decode(&format.encode()), None, "{format:?}");
        }
        let clear = |opacity| SlideFormat {
            opacity: Some(opacity),
            ..base.clone()
        };
        assert!(clear(MAX_OPACITY).is_valid() && !clear(MAX_OPACITY + 1).is_valid());
        assert!(full().encode().len() <= MAX_ENCODED);
        let longest = SlideFormat {
            font: Some("a".repeat(MAX_FONT_NAME)),
            ..full()
        };
        assert!(longest.encode().len() <= MAX_ENCODED);
    }
}
