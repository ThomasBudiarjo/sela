//! sRGB bytes and linear light: everything a slide shows is mixed in the latter,
//! as the output's textures are.
use std::sync::OnceLock;

/// sRGB byte to linear light, matching how an sRGB texture decodes.
pub fn linear(value: u8) -> f32 {
    static TABLE: OnceLock<[f32; 256]> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        std::array::from_fn(|value| {
            let c = value as f32 / 255.;
            if c <= 0.040_45 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        })
    });
    table[usize::from(value)]
}

/// Linear light to an sRGB byte, matching how the target texture encodes.
pub fn srgb(light: f32) -> u8 {
    // The byte at the start of each cell, and the light from which on the next
    // byte is nearer. The cells are narrower than the steps between bytes.
    static TABLE: OnceLock<([u8; CELLS + 1], [f32; 256])> = OnceLock::new();
    const CELLS: usize = 4096;
    let (starts, next) = TABLE.get_or_init(|| {
        let next = std::array::from_fn(|value| {
            let c = (value as f64 + 0.5) / 255.;
            let light = match c <= 0.040_45 {
                true => c / 12.92,
                false => ((c + 0.055) / 1.055).powf(2.4),
            };
            if value == 255 { 2. } else { light as f32 }
        });
        let start = |cell| {
            let light = cell as f32 / CELLS as f32;
            next.iter()
                .take_while(|next: &&f32| **next <= light)
                .count() as u8
        };
        (std::array::from_fn(start), next)
    });
    let light = light.clamp(0., 1.);
    let start = starts[(light * CELLS as f32) as usize];
    start + u8::from(light >= next[usize::from(start)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_gives_the_nearest_srgb_byte() {
        for byte in 0..=255 {
            assert_eq!(srgb(linear(byte)), byte);
        }
        for step in 0..=1_000_000 {
            let light = step as f64 / 1e6;
            let c = match light <= 0.003_130_8 {
                true => light * 12.92,
                false => 1.055 * light.powf(1. / 2.4) - 0.055,
            };
            assert_eq!(srgb(light as f32), (c * 255.).round() as u8, "{light}");
        }
        assert_eq!((srgb(-1.), srgb(7.)), (0, 255));
    }
}
