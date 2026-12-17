//! Small colour helpers used to keep generated projects from sharing exact colours.

/// Shift a `#RRGGBB` colour around the colour wheel by `hue_degrees` and make it
/// lighter or darker by `tone_percent` points. Returns `None` for any other text.
pub fn shift_hex(text: &str, hue_degrees: i64, tone_percent: i64) -> Option<String> {
    let (r, g, b) = parse_hex(text)?;
    let (hue, saturation, lightness) = rgb_to_hsl(r, g, b);
    let hue = (hue + hue_degrees as f64).rem_euclid(360.0);
    let lightness = (lightness + tone_percent as f64 / 100.0).clamp(0.04, 0.96);
    let (r, g, b) = hsl_to_rgb(hue, saturation, lightness);
    Some(format!("#{r:02X}{g:02X}{b:02X}"))
}

fn parse_hex(text: &str) -> Option<(u8, u8, u8)> {
    let hex = text.strip_prefix('#')?;
    if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let channel = |range: std::ops::Range<usize>| u8::from_str_radix(&hex[range], 16).ok();
    Some((channel(0..2)?, channel(2..4)?, channel(4..6)?))
}

fn rgb_to_hsl(r: u8, g: u8, b: u8) -> (f64, f64, f64) {
    let (r, g, b) = (
        f64::from(r) / 255.0,
        f64::from(g) / 255.0,
        f64::from(b) / 255.0,
    );
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let lightness = (max + min) / 2.0;
    let delta = max - min;
    if delta == 0.0 {
        return (0.0, 0.0, lightness);
    }
    let saturation = delta / (1.0 - (2.0 * lightness - 1.0).abs());
    let hue = if max == r {
        ((g - b) / delta).rem_euclid(6.0)
    } else if max == g {
        (b - r) / delta + 2.0
    } else {
        (r - g) / delta + 4.0
    };
    (hue * 60.0, saturation, lightness)
}

fn hsl_to_rgb(hue: f64, saturation: f64, lightness: f64) -> (u8, u8, u8) {
    let chroma = (1.0 - (2.0 * lightness - 1.0).abs()) * saturation;
    let sector = hue / 60.0;
    let x = chroma * (1.0 - (sector.rem_euclid(2.0) - 1.0).abs());
    let (r, g, b) = match sector as u32 {
        0 => (chroma, x, 0.0),
        1 => (x, chroma, 0.0),
        2 => (0.0, chroma, x),
        3 => (0.0, x, chroma),
        4 => (x, 0.0, chroma),
        _ => (chroma, 0.0, x),
    };
    let offset = lightness - chroma / 2.0;
    let to_byte = |value: f64| ((value + offset) * 255.0).round().clamp(0.0, 255.0) as u8;
    (to_byte(r), to_byte(g), to_byte(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_shift_keeps_the_colour() {
        for colour in ["#FFB000", "#00FFAA", "#1A1200", "#808080"] {
            assert_eq!(shift_hex(colour, 0, 0).as_deref(), Some(colour));
        }
    }

    #[test]
    fn shifting_changes_the_colour_and_stays_valid() {
        let shifted = shift_hex("#FFB000", 24, 3).expect("valid colour");
        assert_ne!(shifted, "#FFB000");
        assert_eq!(shifted.len(), 7);
        assert!(shifted.starts_with('#'));
    }

    #[test]
    fn a_full_turn_returns_to_the_start() {
        assert_eq!(shift_hex("#38BDF8", 360, 0).as_deref(), Some("#38BDF8"));
    }

    #[test]
    fn other_text_is_not_a_colour() {
        assert_eq!(shift_hex("Square", 10, 0), None);
        assert_eq!(shift_hex("#12345", 10, 0), None);
    }
}
