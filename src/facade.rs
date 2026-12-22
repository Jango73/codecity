use eframe::egui::{Pos2, pos2};

use crate::model::{Camera, Viewport};
use crate::projection::project_point;

const WINDOW_WIDTH: f64 = 0.144;
const WINDOW_RATIO: (f64, f64) = (2.0, 3.0);
const WINDOW_HEIGHT: f64 = WINDOW_WIDTH * WINDOW_RATIO.1 / WINDOW_RATIO.0;
const WINDOW_GAP_U: f64 = 0.1;
const WINDOW_GAP_V: f64 = 0.1;
const WALL_BORDER: f64 = 0.12;
const LIT_FRACTION: f64 = 0.55;
const MAX_COLUMNS: usize = 16;
const MAX_ROWS: usize = 32;
const MIN_SCREEN_EDGE_PX: f32 = 1.5;

#[derive(Clone, Copy)]
pub struct Wall {
    pub face_index: usize,
    pub origin: (f64, f64, f64),
    pub along: (f64, f64, f64),
    pub span: f64,
    pub height: f64,
}

struct Cell {
    u0: f64,
    u1: f64,
    v0: f64,
    v1: f64,
    column: usize,
    row: usize,
}

pub fn lit_windows(
    wall: &Wall,
    id: &str,
    camera: &Camera,
    viewport: Viewport,
    scale: f64,
) -> Vec<[Pos2; 4]> {
    let mut quads = Vec::new();
    for cell in window_cells(wall) {
        if !is_lit(id, wall.face_index, cell.column, cell.row) {
            continue;
        }
        let point = |u: f64, v: f64| {
            let projected = project_point(
                wall.origin.0 + wall.along.0 * u,
                wall.origin.1 + v,
                wall.origin.2 + wall.along.2 * u,
                camera,
                viewport,
                scale,
            );
            pos2(projected.x as f32, projected.y as f32)
        };
        let quad = [
            point(cell.u0, cell.v0),
            point(cell.u1, cell.v0),
            point(cell.u1, cell.v1),
            point(cell.u0, cell.v1),
        ];
        if (quad[1] - quad[0]).length() >= MIN_SCREEN_EDGE_PX
            && (quad[3] - quad[0]).length() >= MIN_SCREEN_EDGE_PX
        {
            quads.push(quad);
        }
    }
    quads
}

fn window_cells(wall: &Wall) -> Vec<Cell> {
    let columns = (((wall.span - 2.0 * WALL_BORDER + WINDOW_GAP_U) / (WINDOW_WIDTH + WINDOW_GAP_U))
        .floor()
        .max(0.0)) as usize;
    let rows = (((wall.height - 2.0 * WALL_BORDER + WINDOW_GAP_V) / (WINDOW_HEIGHT + WINDOW_GAP_V))
        .floor()
        .max(0.0)) as usize;
    let columns = columns.min(MAX_COLUMNS);
    let rows = rows.min(MAX_ROWS);
    if columns == 0 || rows == 0 {
        return Vec::new();
    }
    let grid_width =
        columns as f64 * WINDOW_WIDTH + columns.saturating_sub(1) as f64 * WINDOW_GAP_U;
    let grid_height = rows as f64 * WINDOW_HEIGHT + rows.saturating_sub(1) as f64 * WINDOW_GAP_V;
    let start_u = (wall.span - grid_width) / 2.0;
    let start_v = (wall.height - grid_height) / 2.0;

    let mut cells = Vec::with_capacity(columns * rows);
    for row in 0..rows {
        let v0 = start_v + row as f64 * (WINDOW_HEIGHT + WINDOW_GAP_V);
        for column in 0..columns {
            let u0 = start_u + column as f64 * (WINDOW_WIDTH + WINDOW_GAP_U);
            cells.push(Cell {
                u0,
                u1: u0 + WINDOW_WIDTH,
                v0,
                v1: v0 + WINDOW_HEIGHT,
                column,
                row,
            });
        }
    }
    cells
}

fn is_lit(id: &str, face_index: usize, column: usize, row: usize) -> bool {
    let mut hash: u32 = 2_166_136_261;
    for byte in id.bytes() {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(16_777_619);
    }
    for part in [face_index as u32 + 1, column as u32, row as u32] {
        hash ^= part.wrapping_mul(2_654_435_761);
        hash = hash.wrapping_mul(16_777_619);
    }
    f64::from(hash % 1000) / 1000.0 < LIT_FRACTION
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wall(height: f64) -> Wall {
        Wall {
            face_index: 1,
            origin: (0.0, 0.0, 1.0),
            along: (1.0, 0.0, 0.0),
            span: 2.0,
            height,
        }
    }

    #[test]
    fn windows_have_fixed_world_size_and_portrait_ratio() {
        let sample = wall(4.0);
        let cells = window_cells(&sample);
        assert!(!cells.is_empty());
        let short = cells[0].u1 - cells[0].u0;
        let long = cells[0].v1 - cells[0].v0;
        assert!((short - WINDOW_WIDTH).abs() < 1e-9);
        assert!((long - WINDOW_HEIGHT).abs() < 1e-9);
        assert!((short / long - 2.0 / 3.0).abs() < 1e-9);
        for cell in cells {
            assert!((cell.u1 - cell.u0 - WINDOW_WIDTH).abs() < 1e-9);
            assert!((cell.v1 - cell.v0 - WINDOW_HEIGHT).abs() < 1e-9);
            assert!(cell.u0 >= 0.0 && cell.u1 <= sample.span);
            assert!(cell.v0 >= 0.0 && cell.v1 <= sample.height);
        }
        let tall_cells = window_cells(&wall(10.0));
        assert!((tall_cells[0].u1 - tall_cells[0].u0 - WINDOW_WIDTH).abs() < 1e-9);
        assert!((tall_cells[0].v1 - tall_cells[0].v0 - WINDOW_HEIGHT).abs() < 1e-9);
    }

    #[test]
    fn windows_follow_isometric_projection_and_are_deterministic() {
        let camera = Camera::default();
        let viewport = Viewport::new(800.0, 600.0);
        let scale = 100.0;
        let first = lit_windows(&wall(4.0), "src/main.rs", &camera, viewport, scale);
        assert!(!first.is_empty());
        assert_eq!(
            first,
            lit_windows(&wall(4.0), "src/main.rs", &camera, viewport, scale)
        );
        assert!(first.iter().any(|quad| {
            (quad[1].x - quad[0].x).abs() > 0.5 && (quad[1].y - quad[0].y).abs() > 0.5
        }));
    }

    #[test]
    fn tiny_walls_get_no_windows() {
        assert!(window_cells(&wall(0.3)).is_empty());
    }
}
