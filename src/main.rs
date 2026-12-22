// Native entry point: parses --path/--layout, falls back to the most recent
// repository, scans it and starts the egui window.
use std::env;
use std::path::PathBuf;

use eframe::egui;

use crate::app::CityApp;
use crate::model::LayoutKind;

const USAGE: &str = "usage: codecity [--path <directory>] [--layout grid|spiral|manhattan|compact|treemap]\n\nWith no --path, the most recently opened existing repository is used, or the current directory.";

fn setup_fonts(ctx: &egui::Context) {
    let candidates = [
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.otf",
        "C:\\Windows\\Fonts\\msyh.ttc",
        "C:\\Windows\\Fonts\\msyh.ttf",
        "C:\\Windows\\Fonts\\msjh.ttc",
        "C:\\Windows\\Fonts\\simhei.ttf",
        "C:\\Windows\\Fonts\\simsun.ttc",
        "/System/Library/Fonts/PingFang.ttc",
        "/System/Library/Fonts/STHeiti Light.ttc",
        "/Library/Fonts/Arial Unicode.ttf",
    ];
    let Some(bytes) = candidates.iter().find_map(|path| std::fs::read(path).ok()) else {
        return;
    };
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "cjk".to_owned(),
        std::sync::Arc::new(egui::FontData::from_owned(bytes)),
    );
    if let Some(family) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
        family.push("cjk".to_owned());
    }
    if let Some(family) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
        family.push("cjk".to_owned());
    }
    ctx.set_fonts(fonts);
}

fn main() -> eframe::Result<()> {
    let mut path_arg: Option<String> = None;
    let mut kind = LayoutKind::Compact;
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--path" => {
                path_arg = Some(args.next().unwrap_or_else(|| {
                    eprintln!("--path needs a directory");
                    std::process::exit(1);
                }));
            }
            "--layout" => {
                let value = args.next().unwrap_or_else(|| {
                    eprintln!("--layout needs grid, spiral, manhattan, compact or treemap");
                    std::process::exit(1);
                });
                if let Some(parsed) = LayoutKind::from_name(&value) {
                    kind = parsed;
                } else {
                    eprintln!("unknown layout: {value}");
                    std::process::exit(1);
                }
            }
            "--help" | "-h" => {
                println!("{USAGE}");
                return Ok(());
            }
            other if !other.starts_with("--") => path_arg = Some(other.to_string()),
            other => {
                eprintln!("unknown argument: {other} (see --help)");
                std::process::exit(1);
            }
        }
    }

    let recent = history::load_recent();
    let target = resolve_target(path_arg, &recent);
    let samples = scan::collect_samples(&target);
    let app = CityApp::new(samples, target, kind);

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("CodeCity")
            .with_inner_size([1280.0, 800.0]),
        ..Default::default()
    };
    eframe::run_native(
        "CodeCity",
        options,
        Box::new(|cc| {
            setup_fonts(&cc.egui_ctx);
            Ok(Box::new(app))
        }),
    )
}

fn resolve_target(path_arg: Option<String>, recent: &[String]) -> PathBuf {
    if let Some(path) = path_arg {
        return PathBuf::from(path);
    }
    if let Some(path) = recent.iter().map(PathBuf::from).find(|path| path.is_dir()) {
        return path;
    }
    env::current_dir().unwrap_or_default()
}

mod app;
mod colors;
mod facade;
mod history;
mod i18n;
mod kind;
mod labels;
mod layout;
mod model;
mod projection;
mod render;
mod scan;
mod sizing;
mod tree;
mod treemap;

#[cfg(test)]
mod tests {
    use std::env;
    use std::path::PathBuf;

    use crate::colors::depth_of_path;
    use crate::layout::layout_code_city;
    use crate::model::{Camera, FileSample, LayoutKind, Rect, Viewport};
    use crate::projection::{ground_point_at_screen, orbit_camera, project_point, zoom_camera};
    use crate::treemap::squarify_tiles;

    #[test]
    fn resolves_existing_recent_or_current_dir() {
        let temp = env::temp_dir();
        let missing = temp.join("codecity-missing-recent-directory");
        let recent = vec![
            missing.to_string_lossy().into_owned(),
            temp.to_string_lossy().into_owned(),
        ];
        assert_eq!(crate::resolve_target(None, &recent), temp);
        assert_eq!(
            crate::resolve_target(Some("/some/explicit/path".to_string()), &recent),
            PathBuf::from("/some/explicit/path")
        );
        assert_eq!(
            crate::resolve_target(None, &[]),
            env::current_dir().unwrap()
        );
    }

    #[test]
    fn depth_counts_slashes() {
        assert_eq!(depth_of_path(""), 0);
        assert_eq!(depth_of_path("src"), 0);
        assert_eq!(depth_of_path("src/lib"), 1);
        assert_eq!(depth_of_path("src/lib/main.rs"), 2);
    }

    #[test]
    fn layout_is_deterministic_and_framed() {
        let samples = vec![
            FileSample {
                path: "src/main.rs".to_string(),
                lines: 120,
                binary: false,
                text: "fn main() {}".to_string(),
            },
            FileSample {
                path: "docs/readme.md".to_string(),
                lines: 40,
                binary: false,
                text: "# docs".to_string(),
            },
        ];
        let first = layout_code_city(&samples, LayoutKind::Compact, &[]);
        let second = layout_code_city(&samples, LayoutKind::Compact, &[]);
        assert_eq!(first.boxes.len(), samples.len());
        assert_eq!(first.extent.width, second.extent.width);
        assert_eq!(first.extent.depth, second.extent.depth);
        assert!(first.max_height > 0.0);
    }

    #[test]
    fn projection_roundtrips_ground_point() {
        let camera = Camera::default();
        let viewport = Viewport::new(800.0, 600.0);
        let base_scale = 50.0;
        let point = project_point(12.0, 0.0, -7.0, &camera, viewport, base_scale);
        let ground =
            ground_point_at_screen(&camera, point.x, point.y, viewport, base_scale).unwrap();
        assert!((ground.0 - 12.0).abs() < 1e-6);
        assert!((ground.1 + 7.0).abs() < 1e-6);
    }

    #[test]
    fn projection_roundtrips_ground_point_in_perspective() {
        let camera = Camera {
            yaw_radians: 0.4,
            perspective: true,
            perspective_distance: 150.0,
            ..Default::default()
        };
        let viewport = Viewport::new(800.0, 600.0);
        let base_scale = 50.0;
        let point = project_point(12.0, 0.0, -7.0, &camera, viewport, base_scale);
        let ground =
            ground_point_at_screen(&camera, point.x, point.y, viewport, base_scale).unwrap();
        assert!((ground.0 - 12.0).abs() < 1e-6);
        assert!((ground.1 + 7.0).abs() < 1e-6);
    }

    #[test]
    fn orbit_keeps_ground_anchor_centered() {
        for perspective in [false, true] {
            let mut camera = Camera {
                yaw_radians: -0.785,
                perspective,
                perspective_distance: 150.0,
                ..Default::default()
            };
            let viewport = Viewport::new(800.0, 600.0);
            let base_scale = 50.0;
            let center = (viewport.width_pixels / 2.0, viewport.height_pixels / 2.0);
            let anchor =
                ground_point_at_screen(&camera, center.0, center.1, viewport, base_scale).unwrap();
            orbit_camera(&mut camera, 120.0, 40.0, viewport, base_scale);
            let projected = project_point(anchor.0, 0.0, anchor.1, &camera, viewport, base_scale);
            assert!((projected.x - center.0).abs() < 1e-6);
            assert!((projected.y - center.1).abs() < 1e-6);
        }
    }

    #[test]
    fn wheel_up_zooms_in_strongly() {
        let mut camera = Camera::default();
        zoom_camera(&mut camera, 120.0);
        assert!(camera.zoom > 1.3 && camera.zoom < 1.4);
        zoom_camera(&mut camera, -240.0);
        assert!(camera.zoom < 0.8);
    }

    #[test]
    fn layout_builds_ground_larger_than_plates() {
        let samples = vec![FileSample {
            path: "src/main.rs".to_string(),
            lines: 120,
            binary: false,
            text: "fn main() {}".to_string(),
        }];
        let model = layout_code_city(&samples, LayoutKind::Compact, &[]);
        for plate in &model.plates {
            assert!(model.ground.x < plate.rect.x);
            assert!(model.ground.z < plate.rect.z);
            assert!(model.ground.x + model.ground.width > plate.rect.x + plate.rect.width);
            assert!(model.ground.z + model.ground.depth > plate.rect.z + plate.rect.depth);
        }
    }

    #[test]
    fn squarify_tiles_cover_rect() {
        let rect = Rect {
            x: 0.0,
            z: 0.0,
            width: 10.0,
            depth: 8.0,
        };
        let tiles = squarify_tiles(&[4.0, 2.0, 1.0], rect);
        let area: f64 = tiles.iter().map(|tile| tile.width * tile.depth).sum();
        assert!((area - 80.0).abs() < 1e-6);
    }
}
