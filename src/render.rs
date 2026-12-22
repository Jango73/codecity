// egui canvas renderer: plates and cuboids with an orbit camera, painter
// ordering, zoom-gated facades, labels, readout and hover tooltip. It builds
// a shape list only when the caller marks the view dirty, so idle frames
// replay cached shapes instead of recomputing the scene.
use eframe::egui::{Align2, Color32, FontId, Pos2, Rect, Shape, Stroke, Ui, Vec2, pos2};

use crate::colors::shade_hex_color_from_rgb;
use crate::i18n;
use crate::labels::visible_labels;
use crate::layout::PLATE_HEIGHT;
use crate::model::{Camera, CityModel, FileKind, Rgb, ScreenPoint, Viewport};
use crate::projection::{VIEW_MARGIN_FRACTION, fit_scale_for_city, project_point, rotated_point};

const OUTLINE_STROKE: Stroke = Stroke {
    width: 1.0,
    color: Color32::BLACK,
};
const HOVER_STROKE: Stroke = Stroke {
    width: 2.0,
    color: Color32::WHITE,
};
const HOVER_RADIUS: f32 = 5.0;
const LABEL_STROKE_OFFSET: f32 = 1.0;
const TOOLTIP_FONT: f32 = 12.0;
const TOOLTIP_HEIGHT: f32 = 20.0;
const TOOLTIP_PADDING: f32 = 6.0;
const TOOLTIP_OFFSET_Y: f32 = 14.0;
const FACADE_MIN_ZOOM: f64 = 5.0;
const FACADE_MIN_SCREEN_HEIGHT: f64 = 120.0;
const FACADE_MAX_COUNT: usize = 100;
const FACADE_LINES_PER_ROW: usize = 2;
const FACADE_MAX_ROWS: usize = 80;
const FACADE_WINDOW_COLUMNS: usize = 4;
const FACADE_WINDOW_SIZE_FRACTION: f64 = 0.5;
const FACADE_WINDOW_LIT_FRACTION: f64 = 0.55;
const NIGHT_SHADE_FACTOR: f64 = 1.0 / 3.0;
const GROUND_BASE_Y: f64 = -0.12;
const GROUND_ROOF: Rgb = Rgb {
    r: 62,
    g: 59,
    b: 54,
};
const GROUND_WALL: Rgb = Rgb {
    r: 40,
    g: 38,
    b: 35,
};
const MIN_FACE_AREA: f32 = 0.5;
const MIN_FACE_THICKNESS: f32 = 0.75;

#[derive(Clone)]
pub struct HoverTarget {
    pub id: String,
    pub kind: FileKind,
    pub lines: usize,
    pub preview: String,
    pub roof: [ScreenPoint; 4],
}

struct DrawFace {
    corners: Vec<Pos2>,
    fill: Rgb,
    wall: bool,
}

struct DrawnItem {
    id: String,
    kind: Option<FileKind>,
    lines: usize,
    top: Pos2,
    faces: Vec<DrawFace>,
    sort_depth: f64,
    screen_height: f64,
}

struct BlockGeometry {
    center_x: f64,
    base_y: f64,
    center_z: f64,
    half_width: f64,
    half_depth: f64,
    height: f64,
    wall: Rgb,
    roof: Rgb,
}

struct Scene<'a> {
    ui: &'a Ui,
    shapes: Vec<Shape>,
}

impl Scene<'_> {
    fn polygon(&mut self, corners: Vec<Pos2>, fill: Color32, stroke: Stroke) {
        self.shapes
            .push(Shape::convex_polygon(corners, fill, stroke));
    }

    fn circle(&mut self, center: Pos2, radius: f32, stroke: Stroke) {
        self.shapes
            .push(Shape::circle_stroke(center, radius, stroke));
    }

    fn rect(&mut self, rect: Rect, fill: Color32) {
        self.shapes.push(Shape::rect_filled(rect, 0.0, fill));
    }

    fn text(&mut self, pos: Pos2, text: &str, font: FontId, color: Color32) {
        self.text_at(pos, text, font, color, Align2::LEFT_BOTTOM);
    }

    fn text_at(&mut self, pos: Pos2, text: &str, font: FontId, color: Color32, anchor: Align2) {
        let shape = self
            .ui
            .fonts_mut(|fonts| Shape::text(fonts, pos, anchor, text.to_string(), font, color));
        self.shapes.push(shape);
    }

    fn text_width(&self, text: &str, font: FontId) -> f32 {
        self.ui.fonts_mut(|fonts| {
            fonts
                .layout_no_wrap(text.to_string(), font, Color32::WHITE)
                .size()
                .x
        })
    }
}

fn color(rgb: Rgb, night: bool) -> Color32 {
    let shaded = if night {
        shade_hex_color_from_rgb(rgb, NIGHT_SHADE_FACTOR)
    } else {
        rgb
    };
    Color32::from_rgb(shaded.r, shaded.g, shaded.b)
}

fn face_visible(
    normal_x: f64,
    normal_y: f64,
    normal_z: f64,
    center_x: f64,
    center_y: f64,
    center_z: f64,
    camera: &Camera,
) -> bool {
    let (nx, ny, nz) = rotated_point(normal_x, normal_y, normal_z, camera);
    if !camera.perspective {
        return nz > 0.001;
    }
    let (rx, ry, rd) = rotated_point(center_x, center_y, center_z, camera);
    -rx * nx - ry * ny + (camera.perspective_distance - rd) * nz > 0.001
}

fn polygon_is_solid(corners: &[Pos2]) -> bool {
    let mut area = 0.0f32;
    let mut longest_edge = 0.0f32;
    for index in 0..corners.len() {
        let first = corners[index];
        let second = corners[(index + 1) % corners.len()];
        area += first.x * second.y - second.x * first.y;
        longest_edge = longest_edge.max((second - first).length());
    }
    let area = (area * 0.5).abs();
    area >= MIN_FACE_AREA && longest_edge > 0.0 && area / longest_edge >= MIN_FACE_THICKNESS
}

fn project_faces(
    geometry: BlockGeometry,
    camera: &Camera,
    viewport: Viewport,
    base_scale: f64,
    origin: Pos2,
) -> Vec<DrawFace> {
    let BlockGeometry {
        center_x,
        base_y,
        center_z,
        half_width,
        half_depth,
        height,
        wall,
        roof,
    } = geometry;
    let corner = |x: f64, y: f64, z: f64| {
        to_screen(project_point(x, y, z, camera, viewport, base_scale), origin)
    };
    let (x0, x1) = (center_x - half_width, center_x + half_width);
    let (z0, z1) = (center_z - half_depth, center_z + half_depth);
    let (y0, y1) = (base_y, base_y + height);
    let mid_y = (y0 + y1) / 2.0;
    let mut faces = Vec::new();
    let mut push = |nx: f64,
                    ny: f64,
                    nz: f64,
                    face_x: f64,
                    face_y: f64,
                    face_z: f64,
                    fill: Rgb,
                    corners: [Pos2; 4],
                    is_wall: bool| {
        if face_visible(nx, ny, nz, face_x, face_y, face_z, camera) && polygon_is_solid(&corners) {
            faces.push(DrawFace {
                corners: corners.to_vec(),
                fill,
                wall: is_wall,
            });
        }
    };
    push(
        0.0,
        1.0,
        0.0,
        center_x,
        y1,
        center_z,
        roof,
        [
            corner(x0, y1, z0),
            corner(x1, y1, z0),
            corner(x1, y1, z1),
            corner(x0, y1, z1),
        ],
        false,
    );
    push(
        0.0,
        0.0,
        1.0,
        center_x,
        mid_y,
        z1,
        wall,
        [
            corner(x0, y0, z1),
            corner(x1, y0, z1),
            corner(x1, y1, z1),
            corner(x0, y1, z1),
        ],
        true,
    );
    push(
        1.0,
        0.0,
        0.0,
        x1,
        mid_y,
        center_z,
        wall,
        [
            corner(x1, y0, z0),
            corner(x1, y0, z1),
            corner(x1, y1, z1),
            corner(x1, y1, z0),
        ],
        true,
    );
    push(
        0.0,
        0.0,
        -1.0,
        center_x,
        mid_y,
        z0,
        wall,
        [
            corner(x1, y0, z0),
            corner(x0, y0, z0),
            corner(x0, y1, z0),
            corner(x1, y1, z0),
        ],
        true,
    );
    push(
        -1.0,
        0.0,
        0.0,
        x0,
        mid_y,
        center_z,
        wall,
        [
            corner(x0, y0, z1),
            corner(x0, y0, z0),
            corner(x0, y1, z0),
            corner(x0, y1, z1),
        ],
        true,
    );
    push(
        0.0,
        -1.0,
        0.0,
        center_x,
        y0,
        center_z,
        wall,
        [
            corner(x0, y0, z0),
            corner(x1, y0, z0),
            corner(x1, y0, z1),
            corner(x0, y0, z1),
        ],
        false,
    );
    faces
}

fn draw_faces(scene: &mut Scene<'_>, faces: &[DrawFace], outline: bool, night: bool) {
    let stroke = if outline {
        OUTLINE_STROKE
    } else {
        Stroke::NONE
    };
    for face in faces {
        scene.polygon(face.corners.clone(), color(face.fill, night), stroke);
    }
}

fn hash_facade_fraction(id: &str, index: usize) -> f64 {
    let mut hash: u32 = 2_166_136_261;
    for byte in id.bytes() {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(16_777_619);
    }
    hash ^= (index as u32 + 1).wrapping_mul(2_654_435_761);
    hash = hash.wrapping_mul(16_777_619);
    f64::from(hash % 1000) / 1000.0
}

fn draw_facade_stripes(scene: &mut Scene<'_>, faces: &[DrawFace], id: &str, lines: usize) {
    let row_count = FACADE_MAX_ROWS.min(lines.div_ceil(FACADE_LINES_PER_ROW));
    if row_count == 0 {
        return;
    }
    let margin = (1.0 - FACADE_WINDOW_SIZE_FRACTION) / 2.0;
    for face in faces.iter().filter(|face| face.wall) {
        let bottom_left = face.corners[0];
        let bottom_right = face.corners[1];
        let top_right = face.corners[2];
        let top_left = face.corners[3];
        let point_at = |t: f64, v: f64| {
            let left_x = bottom_left.x + (top_left.x - bottom_left.x) * v as f32;
            let left_y = bottom_left.y + (top_left.y - bottom_left.y) * v as f32;
            let right_x = bottom_right.x + (top_right.x - bottom_right.x) * v as f32;
            let right_y = bottom_right.y + (top_right.y - bottom_right.y) * v as f32;
            pos2(
                left_x + (right_x - left_x) * t as f32,
                left_y + (right_y - left_y) * t as f32,
            )
        };
        for row in 0..row_count {
            let cell_low = row as f64 / row_count as f64;
            let cell_high = (row + 1) as f64 / row_count as f64;
            let low = cell_low + (cell_high - cell_low) * margin;
            let high = cell_high - (cell_high - cell_low) * margin;
            for column in 0..FACADE_WINDOW_COLUMNS {
                if hash_facade_fraction(id, row * FACADE_WINDOW_COLUMNS + column)
                    >= FACADE_WINDOW_LIT_FRACTION
                {
                    continue;
                }
                let cell_left = column as f64 / FACADE_WINDOW_COLUMNS as f64;
                let cell_right = (column + 1) as f64 / FACADE_WINDOW_COLUMNS as f64;
                let left = cell_left + (cell_right - cell_left) * margin;
                let right = cell_right - (cell_right - cell_left) * margin;
                let quad = vec![
                    point_at(left, low),
                    point_at(right, low),
                    point_at(right, high),
                    point_at(left, high),
                ];
                scene.polygon(quad, Color32::from_white_alpha(82), Stroke::NONE);
            }
        }
    }
}

fn to_screen(point: ScreenPoint, origin: Pos2) -> Pos2 {
    pos2(origin.x + point.x as f32, origin.y + point.y as f32)
}

fn outlined_text(
    scene: &mut Scene<'_>,
    pos: Pos2,
    text: &str,
    font: FontId,
    color: Color32,
    centered: bool,
) {
    let anchor = if centered {
        Align2::CENTER_BOTTOM
    } else {
        Align2::LEFT_BOTTOM
    };
    for (dx, dy) in [
        (-LABEL_STROKE_OFFSET, 0.0),
        (LABEL_STROKE_OFFSET, 0.0),
        (0.0, -LABEL_STROKE_OFFSET),
        (0.0, LABEL_STROKE_OFFSET),
    ] {
        scene.text_at(
            pos + Vec2::new(dx, dy),
            text,
            font.clone(),
            Color32::from_black_alpha(180),
            anchor,
        );
    }
    scene.text_at(pos, text, font, color, anchor);
}

pub fn draw_city(
    ui: &Ui,
    rect: Rect,
    model: &CityModel,
    camera: &Camera,
    night: bool,
    hovered_id: Option<&str>,
    targets: &mut Vec<HoverTarget>,
    lang: &str,
) -> Vec<Shape> {
    let viewport = Viewport::new(rect.width(), rect.height());
    let framing_camera = Camera {
        perspective_distance: camera.perspective_distance,
        ..Default::default()
    };
    let scale = fit_scale_for_city(
        model.extent.width,
        model.extent.depth,
        model.max_height,
        &framing_camera,
        viewport,
        VIEW_MARGIN_FRACTION,
    );
    let origin = rect.min;
    let mut scene = Scene {
        ui,
        shapes: Vec::new(),
    };

    if model.ground.width > 0.0 && model.ground.depth > 0.0 {
        let ground_faces = project_faces(
            BlockGeometry {
                center_x: model.ground.x + model.ground.width / 2.0,
                base_y: GROUND_BASE_Y,
                center_z: model.ground.z + model.ground.depth / 2.0,
                half_width: model.ground.width / 2.0,
                half_depth: model.ground.depth / 2.0,
                height: -GROUND_BASE_Y,
                wall: GROUND_WALL,
                roof: GROUND_ROOF,
            },
            camera,
            viewport,
            scale,
            origin,
        );
        draw_faces(&mut scene, &ground_faces, false, night);
    }

    let mut plate_items = Vec::new();
    for plate in &model.plates {
        let faces = project_faces(
            BlockGeometry {
                center_x: plate.rect.x + plate.rect.width / 2.0,
                base_y: 0.0,
                center_z: plate.rect.z + plate.rect.depth / 2.0,
                half_width: plate.rect.width / 2.0,
                half_depth: plate.rect.depth / 2.0,
                height: PLATE_HEIGHT,
                wall: plate.wall,
                roof: plate.roof,
            },
            camera,
            viewport,
            scale,
            origin,
        );
        let top = to_screen(
            project_point(
                plate.rect.x + plate.rect.width / 2.0,
                PLATE_HEIGHT,
                plate.rect.z + plate.rect.depth / 2.0,
                camera,
                viewport,
                scale,
            ),
            origin,
        );
        plate_items.push(DrawnItem {
            id: plate.id.clone(),
            kind: None,
            lines: 0,
            top,
            faces,
            sort_depth: plate.rect.width * plate.rect.depth,
            screen_height: 0.0,
        });
    }
    plate_items.sort_by(|first, second| second.sort_depth.total_cmp(&first.sort_depth));

    let mut box_items = Vec::new();
    let mut roofs = Vec::new();
    for box_item in &model.boxes {
        let faces = project_faces(
            BlockGeometry {
                center_x: box_item.x,
                base_y: PLATE_HEIGHT,
                center_z: box_item.z,
                half_width: box_item.half_width,
                half_depth: box_item.half_depth,
                height: box_item.height,
                wall: box_item.wall,
                roof: box_item.roof,
            },
            camera,
            viewport,
            scale,
            origin,
        );
        let top = to_screen(
            project_point(
                box_item.x,
                PLATE_HEIGHT + box_item.height,
                box_item.z,
                camera,
                viewport,
                scale,
            ),
            origin,
        );
        let base = project_point(box_item.x, 0.0, box_item.z, camera, viewport, scale);
        let screen_height = (top.y - to_screen(base, origin).y).abs() as f64;
        box_items.push(DrawnItem {
            id: box_item.id.clone(),
            kind: Some(box_item.kind),
            lines: box_item.lines,
            top,
            faces,
            sort_depth: base.depth,
            screen_height,
        });
        let y = PLATE_HEIGHT + box_item.height;
        let roof = [
            project_point(
                box_item.x - box_item.half_width,
                y,
                box_item.z - box_item.half_depth,
                camera,
                viewport,
                scale,
            ),
            project_point(
                box_item.x + box_item.half_width,
                y,
                box_item.z - box_item.half_depth,
                camera,
                viewport,
                scale,
            ),
            project_point(
                box_item.x + box_item.half_width,
                y,
                box_item.z + box_item.half_depth,
                camera,
                viewport,
                scale,
            ),
            project_point(
                box_item.x - box_item.half_width,
                y,
                box_item.z + box_item.half_depth,
                camera,
                viewport,
                scale,
            ),
        ];
        roofs.push((
            base.depth,
            HoverTarget {
                id: box_item.id.clone(),
                kind: box_item.kind,
                lines: box_item.lines,
                preview: box_item.preview.clone(),
                roof,
            },
        ));
    }
    box_items.sort_by(|first, second| first.sort_depth.total_cmp(&second.sort_depth));
    roofs.sort_by(|first, second| first.0.total_cmp(&second.0));
    *targets = roofs.into_iter().map(|entry| entry.1).collect();

    for item in &plate_items {
        draw_faces(&mut scene, &item.faces, false, night);
    }
    let mut facade_ids = std::collections::HashSet::new();
    if camera.zoom >= FACADE_MIN_ZOOM {
        let mut ranked: Vec<&DrawnItem> = box_items
            .iter()
            .filter(|item| {
                matches!(item.kind, Some(FileKind::Code) | Some(FileKind::Shell))
                    && item.screen_height >= FACADE_MIN_SCREEN_HEIGHT
            })
            .collect();
        ranked.sort_by(|first, second| second.screen_height.total_cmp(&first.screen_height));
        for item in ranked.into_iter().take(FACADE_MAX_COUNT) {
            facade_ids.insert(item.id.as_str());
        }
    }
    for item in &box_items {
        draw_faces(&mut scene, &item.faces, true, night);
        if facade_ids.contains(item.id.as_str()) {
            draw_facade_stripes(&mut scene, &item.faces, &item.id, item.lines);
        }
        if hovered_id == Some(item.id.as_str()) {
            scene.circle(item.top, HOVER_RADIUS, HOVER_STROKE);
        }
    }

    for label in visible_labels(model, camera, viewport, scale) {
        let pos = pos2(origin.x + label.x as f32, origin.y + label.y as f32 - 4.0);
        if label.directory {
            outlined_text(
                &mut scene,
                pos + Vec2::new(4.0, 0.0),
                &label.text,
                FontId::proportional(12.0),
                Color32::from_rgb(0, 212, 170),
                false,
            );
        } else {
            outlined_text(
                &mut scene,
                pos,
                &label.text,
                FontId::monospace(10.0),
                Color32::from_rgb(228, 228, 231),
                true,
            );
        }
    }

    if let Some(hovered) = hovered_id {
        if let Some(target) = targets.iter().find(|target| target.id == hovered) {
            let suffix = match target.kind {
                FileKind::Code => String::new(),
                FileKind::Shell => format!(" · {}", i18n::t(lang, "shell")),
                FileKind::Config => format!(" · {}", i18n::t(lang, "config")),
                FileKind::Text => format!(" · {}", i18n::t(lang, "text")),
                FileKind::Binary => format!(" · {}", i18n::t(lang, "binary")),
            };
            let text = format!(
                "{} — {} {}{}",
                target.id,
                target.lines,
                i18n::t(lang, "lines"),
                suffix
            );
            let width =
                scene.text_width(&text, FontId::monospace(TOOLTIP_FONT)) + TOOLTIP_PADDING * 2.0;
            let hover = ui
                .input(|input| input.pointer.hover_pos())
                .unwrap_or(origin);
            let mut x = hover.x - width / 2.0;
            x = x.clamp(
                origin.x + 4.0,
                (origin.x + rect.width() - width - 4.0).max(origin.x + 4.0),
            );
            let mut y = hover.y - TOOLTIP_OFFSET_Y - TOOLTIP_HEIGHT;
            if y < origin.y + 4.0 {
                y = hover.y + TOOLTIP_OFFSET_Y;
            }
            scene.rect(
                Rect::from_min_size(pos2(x, y), Vec2::new(width, TOOLTIP_HEIGHT)),
                Color32::from_black_alpha(217),
            );
            scene.text(
                pos2(x + TOOLTIP_PADDING, y + 14.0),
                &text,
                FontId::monospace(TOOLTIP_FONT),
                Color32::WHITE,
            );
        }
    }

    scene.shapes
}
