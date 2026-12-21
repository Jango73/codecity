// Shared vocabulary of the native code-city module: samples, model, camera
// and projection primitives. Everything here stays UI-free and deterministic.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct FileSample {
    pub path: String,
    pub lines: usize,
    #[serde(default)]
    pub binary: bool,
    #[serde(default)]
    pub text: String,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Rect {
    pub x: f64,
    pub z: f64,
    pub width: f64,
    pub depth: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FileKind {
    Code,
    Shell,
    Config,
    Text,
    #[default]
    Binary,
}

#[derive(Clone, Debug)]
pub struct Plate {
    pub id: String,
    pub rect: Rect,
    pub wall: Rgb,
    pub roof: Rgb,
}

#[derive(Clone, Debug)]
pub struct Box {
    pub id: String,
    pub kind: FileKind,
    pub preview: String,
    pub x: f64,
    pub z: f64,
    pub half_width: f64,
    pub half_depth: f64,
    pub height: f64,
    pub lines: usize,
    pub wall: Rgb,
    pub roof: Rgb,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LayoutKind {
    Grid,
    Spiral,
    Manhattan,
    #[default]
    Compact,
    Treemap,
}

impl LayoutKind {
    pub const ALL: [Self; 5] = [
        Self::Grid,
        Self::Spiral,
        Self::Manhattan,
        Self::Compact,
        Self::Treemap,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Grid => "grid",
            Self::Spiral => "spiral",
            Self::Manhattan => "manhattan",
            Self::Compact => "compact",
            Self::Treemap => "treemap",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }
}

#[derive(Clone, Debug, Default)]
pub struct CityModel {
    pub plates: Vec<Plate>,
    pub boxes: Vec<Box>,
    pub ground: Rect,
    pub extent: Rect,
    pub max_height: f64,
}

impl CityModel {
    pub fn perspective_distance(&self) -> f64 {
        let radius = (self.extent.width.hypot(self.extent.depth) + self.max_height) / 2.0;
        radius * 3.0
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub yaw_radians: f64,
    pub pitch_radians: f64,
    pub zoom: f64,
    pub pan_x_pixels: f64,
    pub pan_y_pixels: f64,
    pub perspective: bool,
    pub perspective_distance: f64,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            yaw_radians: -0.785,
            pitch_radians: 0.62,
            zoom: 1.0,
            pan_x_pixels: 0.0,
            pan_y_pixels: 0.0,
            perspective: false,
            perspective_distance: 200.0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ScreenPoint {
    pub x: f64,
    pub y: f64,
    pub depth: f64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Viewport {
    pub width_pixels: f64,
    pub height_pixels: f64,
}

impl Viewport {
    pub fn new(width_pixels: f32, height_pixels: f32) -> Self {
        Self {
            width_pixels: f64::from(width_pixels),
            height_pixels: f64::from(height_pixels),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Label {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub directory: bool,
}
