// Dynamic camera: yaw/pitch orbit, zoom about a screen pivot, and pixel pan
// feed either an orthographic or a perspective projection. Rotation lives here alone.
use crate::model::{Camera, ScreenPoint, Viewport};

const FULL_CIRCLE_RADIANS: f64 = std::f64::consts::PI * 2.0;
const PITCH_CLAMP_RADIANS: f64 = std::f64::consts::PI / 2.0 - 0.02;
pub const MIN_ZOOM: f64 = 0.05;
pub const MAX_ZOOM: f64 = 40.0;
const DRAG_RADIANS_PER_PIXEL: f64 = 0.008;
pub const WHEEL_ZOOM_BASE: f64 = 1.0025;
const GROUND_UNPROJECT_MIN_SIN_PITCH: f64 = 0.05;
const PERSPECTIVE_NEAR_FRACTION: f64 = 0.15;
pub const VIEW_MARGIN_FRACTION: f64 = 0.12;

fn wrap_radians(angle: f64) -> f64 {
    let mut wrapped = angle % FULL_CIRCLE_RADIANS;
    if wrapped > std::f64::consts::PI {
        wrapped -= FULL_CIRCLE_RADIANS;
    }
    if wrapped < -std::f64::consts::PI {
        wrapped += FULL_CIRCLE_RADIANS;
    }
    wrapped
}

pub fn rotate_camera(camera: &mut Camera, delta_x: f64, delta_y: f64) {
    camera.yaw_radians = wrap_radians(camera.yaw_radians + delta_x * DRAG_RADIANS_PER_PIXEL);
    let pitched = camera.pitch_radians + delta_y * DRAG_RADIANS_PER_PIXEL;
    camera.pitch_radians = pitched.clamp(-PITCH_CLAMP_RADIANS, PITCH_CLAMP_RADIANS);
}

pub fn zoom_camera(camera: &mut Camera, wheel_delta: f64) {
    let zoomed = camera.zoom * WHEEL_ZOOM_BASE.powf(wheel_delta);
    camera.zoom = zoomed.clamp(MIN_ZOOM, MAX_ZOOM);
}

pub fn pan_camera(camera: &mut Camera, delta_x: f64, delta_y: f64) {
    camera.pan_x_pixels += delta_x;
    camera.pan_y_pixels += delta_y;
}

pub fn rotated_point(x: f64, y: f64, z: f64, camera: &Camera) -> (f64, f64, f64) {
    let (cos_yaw, sin_yaw) = (camera.yaw_radians.cos(), camera.yaw_radians.sin());
    let yawed_x = x * cos_yaw + z * sin_yaw;
    let yawed_z = -x * sin_yaw + z * cos_yaw;
    let (cos_pitch, sin_pitch) = (camera.pitch_radians.cos(), camera.pitch_radians.sin());
    let pitched_y = y * cos_pitch - yawed_z * sin_pitch;
    let pitched_depth = y * sin_pitch + yawed_z * cos_pitch;
    (yawed_x, pitched_y, pitched_depth)
}

pub fn perspective_factor(depth: f64, camera: &Camera) -> f64 {
    if !camera.perspective {
        return 1.0;
    }
    let distance = camera.perspective_distance.max(1.0);
    distance / (distance - depth).max(distance * PERSPECTIVE_NEAR_FRACTION)
}

pub fn ground_point_at_screen(
    camera: &Camera,
    x: f64,
    y: f64,
    viewport: Viewport,
    base_scale: f64,
) -> Option<(f64, f64)> {
    let sin_pitch = camera.pitch_radians.sin();
    if sin_pitch.abs() < GROUND_UNPROJECT_MIN_SIN_PITCH {
        return None;
    }
    let scale = base_scale * camera.zoom;
    let screen_x = (x - viewport.width_pixels / 2.0 - camera.pan_x_pixels) / scale;
    let screen_y = -(y - viewport.height_pixels / 2.0 - camera.pan_y_pixels) / scale;
    let (yawed_x, yawed_z) = if camera.perspective {
        let distance = camera.perspective_distance.max(1.0);
        let denominator = screen_y * camera.pitch_radians.cos() - sin_pitch * distance;
        if denominator.abs() < 1e-6 {
            return None;
        }
        let yawed_z = screen_y * distance / denominator;
        let factor = perspective_factor(yawed_z * camera.pitch_radians.cos(), camera);
        (screen_x / factor, yawed_z)
    } else {
        (screen_x, -screen_y / sin_pitch)
    };
    let (cos_yaw, sin_yaw) = (camera.yaw_radians.cos(), camera.yaw_radians.sin());
    Some((
        yawed_x * cos_yaw - yawed_z * sin_yaw,
        yawed_x * sin_yaw + yawed_z * cos_yaw,
    ))
}

pub fn orbit_camera(
    camera: &mut Camera,
    delta_x: f64,
    delta_y: f64,
    viewport: Viewport,
    base_scale: f64,
) {
    let center_x = viewport.width_pixels / 2.0;
    let center_y = viewport.height_pixels / 2.0;
    let anchor = ground_point_at_screen(camera, center_x, center_y, viewport, base_scale);
    rotate_camera(camera, delta_x, delta_y);
    let Some((x, z)) = anchor else {
        return;
    };
    let mut flat = *camera;
    flat.pan_x_pixels = 0.0;
    flat.pan_y_pixels = 0.0;
    let projected = project_point(x, 0.0, z, &flat, viewport, base_scale);
    camera.pan_x_pixels = center_x - projected.x;
    camera.pan_y_pixels = center_y - projected.y;
}

pub fn zoom_camera_toward(
    camera: &mut Camera,
    wheel_delta: f64,
    pivot_x: f64,
    pivot_y: f64,
    center_x: f64,
    center_y: f64,
) {
    let previous_zoom = camera.zoom;
    zoom_camera(camera, wheel_delta);
    if previous_zoom <= 0.0 {
        return;
    }
    let ratio = camera.zoom / previous_zoom;
    camera.pan_x_pixels = pivot_x - center_x - (pivot_x - center_x - camera.pan_x_pixels) * ratio;
    camera.pan_y_pixels = pivot_y - center_y - (pivot_y - center_y - camera.pan_y_pixels) * ratio;
}

pub fn project_point(
    x: f64,
    y: f64,
    z: f64,
    camera: &Camera,
    viewport: Viewport,
    base_scale: f64,
) -> ScreenPoint {
    let (yawed_x, pitched_y, pitched_depth) = rotated_point(x, y, z, camera);
    let factor = perspective_factor(pitched_depth, camera);
    let scale = base_scale * camera.zoom * factor;
    ScreenPoint {
        x: viewport.width_pixels / 2.0 + yawed_x * scale + camera.pan_x_pixels,
        y: viewport.height_pixels / 2.0 - pitched_y * scale + camera.pan_y_pixels,
        depth: pitched_depth,
    }
}

pub fn fit_scale_for_city(
    extent_width: f64,
    extent_depth: f64,
    max_height: f64,
    camera: &Camera,
    viewport: Viewport,
    margin_fraction: f64,
) -> f64 {
    let usable_width = viewport.width_pixels * (1.0 - margin_fraction);
    let usable_height = viewport.height_pixels * (1.0 - margin_fraction);
    let vertical_span = extent_depth * camera.pitch_radians.sin().abs()
        + max_height * camera.pitch_radians.cos().abs();
    if extent_width <= 0.0 || vertical_span <= 0.0 {
        1.0
    } else {
        (usable_width / extent_width).min(usable_height / vertical_span)
    }
}
