// Zoom-driven label filter: directories first, files at deeper zoom, biggest
// on screen first, culled to the viewport and decluttered greedily.
use crate::model::{CityModel, Label, Viewport};
use crate::projection::project_point;

const DIRECTORY_LABEL_MIN_ZOOM: f64 = 1.4;
const FILE_LABEL_MIN_ZOOM: f64 = 3.2;
const MIN_LABEL_SIZE_PIXELS: f64 = 26.0;
const MAX_LABEL_COUNT: usize = 800;
const VIEWPORT_MARGIN_PIXELS: f64 = 120.0;
const LABEL_CHAR_WIDTH_PIXELS: f64 = 6.0;
const LABEL_HEIGHT_PIXELS: f64 = 12.0;

struct Candidate {
    label: Label,
    priority: f64,
}

#[derive(Clone, Copy)]
struct Bounds {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

pub fn visible_labels(
    model: &CityModel,
    camera: &crate::model::Camera,
    viewport: Viewport,
    base_scale: f64,
) -> Vec<Label> {
    let mut candidates = Vec::new();
    let on_screen = |x: f64, y: f64| {
        x >= -VIEWPORT_MARGIN_PIXELS
            && x <= viewport.width_pixels + VIEWPORT_MARGIN_PIXELS
            && y >= -VIEWPORT_MARGIN_PIXELS
            && y <= viewport.height_pixels + VIEWPORT_MARGIN_PIXELS
    };

    if camera.zoom >= DIRECTORY_LABEL_MIN_ZOOM {
        for plate in &model.plates {
            let center = project_point(
                plate.rect.x + plate.rect.width / 2.0,
                0.0,
                plate.rect.z + plate.rect.depth / 2.0,
                camera,
                viewport,
                base_scale,
            );
            let size = plate.rect.width.min(plate.rect.depth) * base_scale * camera.zoom;
            let text = plate.id.rsplit('/').next().unwrap_or(&plate.id).to_string();
            if size >= MIN_LABEL_SIZE_PIXELS && on_screen(center.x, center.y) {
                candidates.push(Candidate {
                    label: Label {
                        text,
                        x: center.x,
                        y: center.y,
                        directory: true,
                    },
                    priority: size,
                });
            }
        }
    }

    if camera.zoom >= FILE_LABEL_MIN_ZOOM {
        for box_item in &model.boxes {
            let top = project_point(
                box_item.x,
                box_item.height,
                box_item.z,
                camera,
                viewport,
                base_scale,
            );
            let bottom = project_point(box_item.x, 0.0, box_item.z, camera, viewport, base_scale);
            let left = project_point(
                box_item.x - box_item.half_width,
                box_item.height / 2.0,
                box_item.z,
                camera,
                viewport,
                base_scale,
            );
            let right = project_point(
                box_item.x + box_item.half_width,
                box_item.height / 2.0,
                box_item.z,
                camera,
                viewport,
                base_scale,
            );
            let screen_width = (right.x - left.x).abs().max((top.x - bottom.x).abs());
            let screen_height = (top.y - bottom.y).abs();
            let size = screen_width.max(screen_height);
            if size >= MIN_LABEL_SIZE_PIXELS && on_screen(top.x, top.y) {
                let text = box_item
                    .id
                    .rsplit('/')
                    .next()
                    .unwrap_or(&box_item.id)
                    .to_string();
                candidates.push(Candidate {
                    label: Label {
                        text,
                        x: top.x,
                        y: top.y,
                        directory: false,
                    },
                    priority: size,
                });
            }
        }
    }

    candidates.sort_by(|first, second| second.priority.total_cmp(&first.priority));
    let mut placed: Vec<Bounds> = Vec::new();
    let mut accepted: Vec<Label> = Vec::new();
    for candidate in candidates {
        if accepted.len() >= MAX_LABEL_COUNT {
            break;
        }
        let half_width =
            candidate.label.text.chars().count() as f64 * LABEL_CHAR_WIDTH_PIXELS / 2.0;
        let rect = Bounds {
            left: candidate.label.x - half_width,
            top: candidate.label.y - LABEL_HEIGHT_PIXELS,
            right: candidate.label.x + half_width,
            bottom: candidate.label.y,
        };
        let collides = placed.iter().any(|other| {
            rect.left < other.right
                && rect.right > other.left
                && rect.top < other.bottom
                && rect.bottom > other.top
        });
        if !collides {
            placed.push(rect);
            accepted.push(candidate.label);
        }
    }
    accepted
}
