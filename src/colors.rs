// Deterministic earth tones per top-level folder, shared by every layout
// and kept independent of the UI toolkit.
use crate::model::Rgb;

const DISTRICT_PALETTE: [&str; 12] = [
    "#c4956a", "#8a9e6c", "#7a8fb0", "#b0846d", "#9b8bb0", "#6d9e8f", "#b09a6d", "#9e6d6d",
    "#6d7f9e", "#8f9e6d", "#9e7f6d", "#6d9e9e",
];
pub const PALETTE_SHADE_FACTOR: f64 = 0.62;
const PLATE_DEPTH_SHADE_STEP: f64 = 0.9;

fn hash_name(name: &str) -> u32 {
    let mut hash: i32 = 0;
    for character in name.chars() {
        hash = hash.wrapping_mul(31).wrapping_add(character as i32);
    }
    hash.unsigned_abs()
}

fn channel(value: f64) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}

fn parse_hex(hex: &str) -> Rgb {
    Rgb {
        r: u8::from_str_radix(&hex[1..3], 16).unwrap_or(0),
        g: u8::from_str_radix(&hex[3..5], 16).unwrap_or(0),
        b: u8::from_str_radix(&hex[5..7], 16).unwrap_or(0),
    }
}

pub fn shade_hex_color(hex: &str, factor: f64) -> Rgb {
    let color = parse_hex(hex);
    Rgb {
        r: channel(f64::from(color.r) * factor),
        g: channel(f64::from(color.g) * factor),
        b: channel(f64::from(color.b) * factor),
    }
}

pub fn district_color(top_name: &str) -> String {
    DISTRICT_PALETTE[(hash_name(top_name) as usize) % DISTRICT_PALETTE.len()].to_string()
}

pub fn top_name_of(path: &str) -> &str {
    path.split_once('/').map_or(path, |(top, _)| top)
}

pub fn depth_of_path(path: &str) -> usize {
    if path.is_empty() {
        0
    } else {
        path.matches('/').count()
    }
}

pub fn plate_colors_for(district: &str, depth: usize) -> (Rgb, Rgb) {
    let roof = shade_hex_color(district, PLATE_DEPTH_SHADE_STEP.powi(depth as i32));
    let wall = shade_hex_color_from_rgb(roof, PALETTE_SHADE_FACTOR);
    (wall, roof)
}

pub fn shade_hex_color_from_rgb(color: Rgb, factor: f64) -> Rgb {
    Rgb {
        r: channel(f64::from(color.r) * factor),
        g: channel(f64::from(color.g) * factor),
        b: channel(f64::from(color.b) * factor),
    }
}
