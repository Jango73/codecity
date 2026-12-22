// Native app shell: top-left Open and recent menu, bottom-right layout and
// night buttons, right-side preview drawer, and the dirty canvas view.
use std::path::PathBuf;

use eframe::egui::{
    self, Button, Color32, Event, Key, Layout, MouseWheelUnit, PointerButton, Pos2, Rect, RichText,
    Shape, Ui, Vec2,
};
use native_dialog::DialogBuilder;

use crate::history;
use crate::i18n;
use crate::layout::layout_code_city;
use crate::model::{Camera, CityModel, FileKind, FileSample, LayoutKind, ScreenPoint, Viewport};
use crate::projection::{
    VIEW_MARGIN_FRACTION, fit_scale_for_city, orbit_camera, pan_camera, zoom_camera_toward,
};
use crate::render::{HoverTarget, draw_city};
use crate::scan;

const IGNORE: [&str; 2] = ["package.json", "package-lock.json"];
const PREVIEW_WIDTH_FRACTION: f32 = 0.35;
const BUTTON_FONT_SIZE: f32 = 12.0;
const BUTTON_PADDING: Vec2 = Vec2::new(10.0, 4.0);
const ACTIVE_FILL: Color32 = Color32::from_rgb(0, 212, 170);
const ACTIVE_TEXT: Color32 = Color32::from_rgb(17, 17, 19);
const IDLE_FILL: Color32 = Color32::from_rgb(17, 17, 19);
const IDLE_TEXT: Color32 = Color32::from_rgb(228, 228, 231);
const WHEEL_LINE_UNITS: f64 = 120.0;
const WHEEL_POINT_GAIN: f64 = 4.0;
const KEY_ZOOM_DELTA: f64 = 60.0;
const KEY_PAN_SPEED_PIXELS: f64 = 600.0;
const CLICK_DRAG_THRESHOLD_PIXELS: f64 = 4.0;

#[derive(Clone)]
struct PreviewFile {
    id: String,
    kind: FileKind,
    lines: usize,
    preview: String,
}

#[derive(Default)]
struct InputSnapshot {
    hover: Option<Pos2>,
    delta: Vec2,
    primary_pressed: bool,
    secondary_pressed: bool,
    middle_pressed: bool,
    primary_down: bool,
    secondary_down: bool,
    middle_down: bool,
    primary_released: bool,
    shift: bool,
    wheel: f64,
    zoom_in: bool,
    zoom_out: bool,
    key_pan: Vec2,
}

pub struct CityApp {
    samples: Vec<FileSample>,
    model: CityModel,
    camera: Camera,
    kind: LayoutKind,
    night: bool,
    perspective: bool,
    recent: Vec<String>,
    current_path: Option<PathBuf>,
    status: Option<String>,
    dirty: bool,
    shapes: Vec<Shape>,
    canvas_rect: Option<Rect>,
    hovered_id: Option<String>,
    hover_pos: Option<Vec2>,
    hover_targets: Vec<HoverTarget>,
    dragging_button: Option<PointerButton>,
    down_pos: Option<Vec2>,
    preview: Option<PreviewFile>,
    lang: &'static str,
}

impl CityApp {
    pub fn new(samples: Vec<FileSample>, path: PathBuf, kind: LayoutKind) -> Self {
        let recent = history::remember(&path);
        let ignore: Vec<String> = IGNORE.iter().map(|entry| (*entry).to_string()).collect();
        let model = layout_code_city(&samples, kind, &ignore);
        let camera = Camera {
            perspective_distance: model.perspective_distance(),
            ..Default::default()
        };
        let lang = history::load_lang()
            .as_deref()
            .map(i18n::normalize)
            .unwrap_or_else(i18n::detect);
        Self {
            samples,
            model,
            camera,
            kind,
            night: false,
            perspective: false,
            recent,
            current_path: Some(path),
            status: None,
            dirty: true,
            shapes: Vec::new(),
            canvas_rect: None,
            hovered_id: None,
            hover_pos: None,
            hover_targets: Vec::new(),
            dragging_button: None,
            down_pos: None,
            preview: None,
            lang,
        }
    }

    fn open_path(&mut self, path: PathBuf) {
        if !path.is_dir() {
            self.status = Some(format!(
                "{}: {}",
                i18n::t(self.lang, "not_directory"),
                path.to_string_lossy()
            ));
            return;
        }
        let samples = scan::collect_samples(&path);
        let ignore: Vec<String> = IGNORE.iter().map(|entry| (*entry).to_string()).collect();
        self.model = layout_code_city(&samples, self.kind, &ignore);
        self.samples = samples;
        self.current_path = Some(path.clone());
        self.recent = history::remember(&path);
        self.camera = Camera::default();
        self.camera.perspective = self.perspective;
        self.camera.perspective_distance = self.model.perspective_distance();
        self.preview = None;
        self.hovered_id = None;
        self.hover_pos = None;
        self.dragging_button = None;
        self.status = Some(format!(
            "{} {} — {} {}",
            i18n::t(self.lang, "opened"),
            path.to_string_lossy(),
            self.model.boxes.len(),
            i18n::t(self.lang, "files")
        ));
        self.dirty = true;
    }

    fn relayout(&mut self) {
        let ignore: Vec<String> = IGNORE.iter().map(|entry| (*entry).to_string()).collect();
        self.model = layout_code_city(&self.samples, self.kind, &ignore);
        self.camera.perspective_distance = self.model.perspective_distance();
        self.hovered_id = None;
        self.preview = None;
        self.dirty = true;
    }

    fn top_bar(&mut self, ui: &mut Ui) {
        egui::Panel::top("top").show(ui, |ui| {
            ui.horizontal(|ui| {
                if ui.button(i18n::t(self.lang, "open")).clicked() {
                    if let Ok(Some(folder)) = DialogBuilder::file().open_single_dir().show() {
                        self.open_path(folder);
                    }
                }
                ui.menu_button(i18n::t(self.lang, "recent"), |ui| {
                    if self.recent.is_empty() {
                        ui.label(i18n::t(self.lang, "none"));
                        return;
                    }
                    let mut picked: Option<String> = None;
                    for path in &self.recent {
                        if ui.button(path.as_str()).clicked() {
                            picked = Some(path.clone());
                        }
                    }
                    if let Some(path) = picked {
                        self.open_path(PathBuf::from(path));
                    }
                });
                ui.menu_button(i18n::t(self.lang, "settings"), |ui| {
                    ui.menu_button(i18n::t(self.lang, "language"), |ui| {
                        for (code, label) in i18n::LANGUAGES {
                            let selected = *code == self.lang;
                            if ui.selectable_label(selected, *label).clicked() {
                                self.lang = code;
                                history::save_lang(code);
                                self.dirty = true;
                                ui.close();
                            }
                        }
                    });
                });
                ui.label(format!("{} {}", self.model.boxes.len(), i18n::t(self.lang, "files")));
                if let Some(path) = &self.current_path {
                    ui.label(path.to_string_lossy());
                }
                if let Some(status) = &self.status {
                    ui.label(status);
                }
            });
        });
    }

    fn bottom_bar(&mut self, ui: &mut Ui) {
        egui::Panel::bottom("bottom").show(ui, |ui| {
            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                let night = self.night;
                let night_button = Button::new(
                    RichText::new(i18n::t(self.lang, "night"))
                        .size(BUTTON_FONT_SIZE)
                        .color(if night { ACTIVE_TEXT } else { IDLE_TEXT }),
                )
                .fill(if night { ACTIVE_FILL } else { IDLE_FILL })
                .min_size(BUTTON_PADDING);
                if ui.add(night_button).clicked() {
                    self.night = !self.night;
                    self.dirty = true;
                }
                let perspective = self.perspective;
                let perspective_button = Button::new(
                    RichText::new(i18n::t(self.lang, "perspective"))
                        .size(BUTTON_FONT_SIZE)
                        .color(if perspective { ACTIVE_TEXT } else { IDLE_TEXT }),
                )
                .fill(if perspective { ACTIVE_FILL } else { IDLE_FILL })
                .min_size(BUTTON_PADDING);
                if ui.add(perspective_button).clicked() {
                    self.perspective = !self.perspective;
                    self.camera.perspective = self.perspective;
                    self.dirty = true;
                }
                for option in LayoutKind::ALL.into_iter().rev() {
                    let selected = option == self.kind;
                    let button = Button::new(
                        RichText::new(i18n::t(self.lang, option.name()))
                            .size(BUTTON_FONT_SIZE)
                            .color(if selected { ACTIVE_TEXT } else { IDLE_TEXT }),
                    )
                    .fill(if selected { ACTIVE_FILL } else { IDLE_FILL })
                    .min_size(BUTTON_PADDING);
                    if ui.add(button).clicked() && option != self.kind {
                        self.kind = option;
                        self.relayout();
                    }
                }
            });
        });
    }

    fn preview_panel(&mut self, ctx: &egui::Context) {
        let Some(file) = self.preview.clone() else {
            return;
        };
        let mut close = false;
        let screen = ctx.content_rect();
        let width = screen.width() * PREVIEW_WIDTH_FRACTION;
        let rect = Rect::from_min_max(Pos2::new(screen.max.x - width, screen.min.y), screen.max);
        egui::Window::new("preview")
            .title_bar(false)
            .resizable(false)
            .fixed_rect(rect)
            .frame(
                egui::Frame::side_top_panel(&ctx.style_of(ctx.theme()))
                    .fill(Color32::from_rgb(24, 24, 27)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(i18n::t(self.lang, "close")).clicked() {
                            close = true;
                        }
                        let kind = match file.kind {
                            FileKind::Code => i18n::t(self.lang, "code"),
                            FileKind::Shell => i18n::t(self.lang, "shell"),
                            FileKind::Config => i18n::t(self.lang, "config"),
                            FileKind::Text => i18n::t(self.lang, "text"),
                            FileKind::Binary => i18n::t(self.lang, "binary"),
                        };
                        ui.label(format!(
                            "{} — {} {} · {}",
                            file.id,
                            file.lines,
                            i18n::t(self.lang, "lines"),
                            kind
                        ));
                    });
                });
                ui.separator();
                egui::ScrollArea::vertical()
                    .auto_shrink([false; 2])
                    .show(ui, |ui| {
                        ui.monospace(if file.preview.is_empty() {
                            i18n::t(self.lang, "no_preview")
                        } else {
                            file.preview.clone()
                        });
                    });
            });
        if close {
            self.preview = None;
            self.dirty = true;
        }
    }

    fn base_scale(&self, rect: Rect) -> f64 {
        let viewport = Viewport::new(rect.width(), rect.height());
        fit_scale_for_city(
            self.model.extent.width,
            self.model.extent.depth,
            self.model.max_height,
            &Camera::default(),
            viewport,
            VIEW_MARGIN_FRACTION,
        )
    }

    fn apply_input(&mut self, ctx: &egui::Context, rect: Rect) {
        let viewport = Viewport::new(rect.width(), rect.height());
        let input = ctx.input(|input| {
            let mut wheel = 0.0;
            for event in &input.events {
                if let Event::MouseWheel { delta, unit, .. } = event {
                    let scale = match unit {
                        MouseWheelUnit::Point => WHEEL_POINT_GAIN,
                        MouseWheelUnit::Line => WHEEL_LINE_UNITS,
                        MouseWheelUnit::Page => viewport.height_pixels,
                    };
                    wheel += f64::from(delta.y) * scale;
                }
            }
            InputSnapshot {
                hover: input.pointer.hover_pos(),
                delta: input.pointer.delta(),
                primary_pressed: input.pointer.button_pressed(PointerButton::Primary),
                secondary_pressed: input.pointer.button_pressed(PointerButton::Secondary),
                middle_pressed: input.pointer.button_pressed(PointerButton::Middle),
                primary_down: input.pointer.button_down(PointerButton::Primary),
                secondary_down: input.pointer.button_down(PointerButton::Secondary),
                middle_down: input.pointer.button_down(PointerButton::Middle),
                primary_released: input.pointer.button_released(PointerButton::Primary),
                shift: input.modifiers.shift,
                wheel,
                zoom_in: input.key_pressed(Key::Plus) || input.key_pressed(Key::Equals),
                zoom_out: input.key_pressed(Key::Minus),
                key_pan: {
                    let mut direction = Vec2::ZERO;
                    if input.keys_down.contains(&Key::ArrowLeft)
                        || input.keys_down.contains(&Key::A)
                    {
                        direction.x -= 1.0;
                    }
                    if input.keys_down.contains(&Key::ArrowRight)
                        || input.keys_down.contains(&Key::D)
                    {
                        direction.x += 1.0;
                    }
                    if input.keys_down.contains(&Key::ArrowUp) || input.keys_down.contains(&Key::W)
                    {
                        direction.y -= 1.0;
                    }
                    if input.keys_down.contains(&Key::ArrowDown)
                        || input.keys_down.contains(&Key::S)
                    {
                        direction.y += 1.0;
                    }
                    direction * (KEY_PAN_SPEED_PIXELS as f32 * input.stable_dt)
                },
            }
        });

        let local = input.hover.map(|point| point - rect.min);
        let inside = local.is_some_and(|point| rect.contains(rect.min + point));
        let scale = self.base_scale(rect);

        if input.key_pan != Vec2::ZERO {
            pan_camera(
                &mut self.camera,
                f64::from(input.key_pan.x),
                f64::from(input.key_pan.y),
            );
            self.dirty = true;
        }

        if inside && self.dragging_button.is_none() {
            let button = if input.primary_pressed {
                Some(PointerButton::Primary)
            } else if input.secondary_pressed {
                Some(PointerButton::Secondary)
            } else if input.middle_pressed {
                Some(PointerButton::Middle)
            } else {
                None
            };
            if let Some(button) = button {
                self.dragging_button = Some(button);
                self.down_pos = local;
            }
        }

        if let Some(button) = self.dragging_button {
            let still_down = match button {
                PointerButton::Primary => input.primary_down,
                PointerButton::Secondary => input.secondary_down,
                PointerButton::Middle => input.middle_down,
                _ => false,
            };
            if still_down {
                let delta_x = f64::from(input.delta.x);
                let delta_y = f64::from(input.delta.y);
                if button == PointerButton::Primary || input.shift {
                    pan_camera(&mut self.camera, delta_x, delta_y);
                } else {
                    orbit_camera(&mut self.camera, delta_x, delta_y, viewport, scale);
                }
                self.dirty = true;
            } else {
                self.dragging_button = None;
            }
        }

        if self.dragging_button.is_none() {
            let mut found = None;
            if let Some(point) = local {
                for target in self.hover_targets.iter().rev() {
                    if point_in_convex_quad(point.x as f64, point.y as f64, &target.roof) {
                        found = Some(target);
                        break;
                    }
                }
            }
            let new_id = found.map(|target| target.id.clone());
            if new_id != self.hovered_id {
                self.hovered_id = new_id;
                self.dirty = true;
            }
            if self.hovered_id.is_some() && self.hover_pos != local {
                self.hover_pos = local;
                self.dirty = true;
            }
        } else if self.hovered_id.is_some() {
            self.hovered_id = None;
            self.dirty = true;
        }

        if inside {
            if input.wheel != 0.0 {
                let pivot = local.unwrap_or_default();
                zoom_camera_toward(
                    &mut self.camera,
                    input.wheel,
                    pivot.x as f64,
                    pivot.y as f64,
                    viewport.width_pixels / 2.0,
                    viewport.height_pixels / 2.0,
                );
                self.dirty = true;
            }
            if input.zoom_in {
                zoom_camera_toward(&mut self.camera, KEY_ZOOM_DELTA, 0.0, 0.0, 0.0, 0.0);
                self.dirty = true;
            }
            if input.zoom_out {
                zoom_camera_toward(&mut self.camera, -KEY_ZOOM_DELTA, 0.0, 0.0, 0.0, 0.0);
                self.dirty = true;
            }
        }

        if input.primary_released {
            if let Some(down) = self.down_pos {
                let released = local.unwrap_or_default();
                if (released - down).length() as f64 <= CLICK_DRAG_THRESHOLD_PIXELS {
                    if let Some(hovered) = self.hovered_id.clone() {
                        if let Some(target) = self
                            .hover_targets
                            .iter()
                            .find(|target| target.id == hovered)
                        {
                            self.preview = Some(PreviewFile {
                                id: target.id.clone(),
                                kind: target.kind,
                                lines: target.lines,
                                preview: target.preview.clone(),
                            });
                            self.dirty = true;
                        }
                    }
                }
                self.down_pos = None;
            }
        }
    }
}

fn point_in_convex_quad(x: f64, y: f64, corners: &[ScreenPoint; 4]) -> bool {
    let mut sign = 0;
    for index in 0..4 {
        let first = corners[index];
        let second = corners[(index + 1) % 4];
        let cross = (second.x - first.x) * (y - first.y) - (second.y - first.y) * (x - first.x);
        if cross != 0.0 {
            let current = if cross > 0.0 { 1 } else { -1 };
            if sign != 0 && current != sign {
                return false;
            }
            sign = current;
        }
    }
    true
}

impl eframe::App for CityApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.top_bar(ui);
        self.bottom_bar(ui);

        egui::CentralPanel::default().show(ui, |ui| {
            let rect = ui.max_rect();
            if self.canvas_rect != Some(rect) {
                self.canvas_rect = Some(rect);
                self.dirty = true;
            }
            self.apply_input(&ctx, rect);
            if self.dirty {
            self.shapes = draw_city(
                ui,
                rect,
                &self.model,
                &self.camera,
                self.night,
                self.hovered_id.as_deref(),
                &mut self.hover_targets,
                self.lang,
            );
                self.dirty = false;
            }
            for shape in &self.shapes {
                ui.painter().add(shape.clone());
            }
        });
        self.preview_panel(&ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_panel_renders_source_text() {
        let ctx = egui::Context::default();
        let mut app = CityApp::new(Vec::new(), PathBuf::from("."), LayoutKind::Compact);
        app.lang = "en";
        app.preview = Some(PreviewFile {
            id: "src/main.rs".to_string(),
            kind: FileKind::Code,
            lines: 1,
            preview: "fn unique_preview_token() {}".to_string(),
        });
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0))),
            ..Default::default()
        };
        let mut first = ctx.run_ui(input.clone(), |ctx| app.preview_panel(ctx));
        first.textures_delta.clear();
        let mut second = ctx.run_ui(input, |ctx| app.preview_panel(ctx));
        second.textures_delta.clear();
        let rendered: String = second
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                Shape::Text(text) => Some(text.galley.job.text.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(rendered.contains("unique_preview_token"), "{rendered}");
        assert!(rendered.contains("close ×"), "{rendered}");
    }
}
