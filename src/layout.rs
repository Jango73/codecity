// Isometric layout: one block per directory in a recursive packing, one
// square cuboid per file. Past three times the mean height the extra lines
// spread into the footprint instead of raising an endless tower.
use std::cmp::Ordering;
use std::collections::HashMap;

use crate::colors::{
    PALETTE_SHADE_FACTOR, depth_of_path, district_color, plate_colors_for,
    shade_hex_color_from_rgb, top_name_of,
};
use crate::kind::file_style_for;
use crate::model::{Box, CityModel, FileSample, LayoutKind, Plate, Rect};
use crate::sizing::raw_height_for_lines;
use crate::tree::DirectoryNode;
use crate::tree::{build_tree, count_tree_files};
use crate::treemap::{TREEMAP_MIN_WEIGHT_FRACTION, layout_treemap_directory};

const FILE_FOOTPRINT: f64 = 2.0;
const STREET_WIDTH: f64 = 0.24;
const BLOCK_INSET: f64 = 0.3;
const GROUND_MARGIN_FRACTION: f64 = 0.06;
const GROUND_MIN_MARGIN: f64 = 1.5;
pub const PLATE_HEIGHT: f64 = 0.1;
const STANDARD_BOX_HEIGHT: f64 = 4.0;
const TOWER_WIDEN_MULTIPLE: f64 = 3.0;
const TOWER_WIDEN_HEIGHT: f64 = STANDARD_BOX_HEIGHT * TOWER_WIDEN_MULTIPLE;

#[derive(Clone, Copy, Debug)]
struct Size {
    width: f64,
    depth: f64,
}

#[derive(Clone, Copy, Debug)]
struct CellOrder {
    column: usize,
    row: usize,
}

struct PlacedChild<'a> {
    id: String,
    weight: f64,
    node: Option<&'a DirectoryNode>,
    file: Option<&'a FileSample>,
    width: f64,
    depth: f64,
}

struct GridGeometry {
    column_widths: Vec<f64>,
    row_depths: Vec<f64>,
    total_width: f64,
    total_depth: f64,
    cells: Vec<CellOrder>,
}

struct PackedChildren {
    origins: Vec<(f64, f64)>,
    total_width: f64,
    total_depth: f64,
}

fn descending(first: f64, second: f64) -> Ordering {
    second.total_cmp(&first)
}

pub fn footprint_side_for_lines(lines: usize, height_per_line: f64) -> f64 {
    if lines == 0 || lines as f64 * height_per_line <= TOWER_WIDEN_HEIGHT {
        FILE_FOOTPRINT
    } else {
        FILE_FOOTPRINT
            * (lines as f64 * height_per_line / TOWER_WIDEN_HEIGHT)
                .sqrt()
                .ceil()
    }
}

pub fn height_for_lines(lines: usize, height_per_line: f64) -> f64 {
    let side = footprint_side_for_lines(lines, height_per_line);
    let spread = side * side / (FILE_FOOTPRINT * FILE_FOOTPRINT);
    raw_height_for_lines(lines, height_per_line) / spread
}

fn height_per_line_for_samples(count: usize, total_lines: usize) -> f64 {
    if count == 0 || total_lines == 0 {
        1.0
    } else {
        STANDARD_BOX_HEIGHT / (total_lines as f64 / count as f64)
    }
}

pub fn is_ignored(path: &str, ignore: &[String]) -> bool {
    let basename = path.rsplit('/').next().unwrap_or(path);
    ignore
        .iter()
        .any(|entry| entry == basename || entry == path)
}

fn compare_children(first: &PlacedChild<'_>, second: &PlacedChild<'_>) -> Ordering {
    descending(first.weight, second.weight).then_with(|| first.id.cmp(&second.id))
}

fn row_major_cell_order(columns: usize, _rows: usize, count: usize) -> Vec<CellOrder> {
    (0..count)
        .map(|index| CellOrder {
            column: index % columns,
            row: index / columns,
        })
        .collect()
}

fn spiral_cell_order(columns: usize, rows: usize, _count: usize) -> Vec<CellOrder> {
    let mut seen = vec![vec![false; columns]; rows];
    let mut order: Vec<CellOrder> = Vec::new();
    let take = |column: i64, row: i64, seen: &mut [Vec<bool>], order: &mut Vec<CellOrder>| {
        if column >= 0
            && (column as usize) < columns
            && row >= 0
            && (row as usize) < rows
            && !seen[row as usize][column as usize]
        {
            seen[row as usize][column as usize] = true;
            order.push(CellOrder {
                column: column as usize,
                row: row as usize,
            });
        }
    };
    let mut column: i64 = (columns as i64 - 1) / 2;
    let mut row: i64 = (rows as i64 - 1) / 2;
    take(column, row, &mut seen, &mut order);
    let steps: [(i64, i64); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];
    let mut direction: usize = 0;
    let mut run_length: i64 = 1;
    let mut guard = (columns * rows * 4 + 16) as i64;
    while order.len() < columns * rows && guard > 0 {
        guard -= 1;
        for _ in 0..2 {
            if order.len() >= columns * rows {
                break;
            }
            for _ in 0..run_length {
                if order.len() >= columns * rows {
                    break;
                }
                let (step_x, step_z) = steps[direction % 4];
                column += step_x;
                row += step_z;
                take(column, row, &mut seen, &mut order);
            }
            direction += 1;
        }
        run_length += 1;
    }
    order
}

fn geometry_for_columns(
    sizes: &[Size],
    columns: usize,
    order_for: fn(usize, usize, usize) -> Vec<CellOrder>,
) -> GridGeometry {
    let rows = sizes.len().div_ceil(columns);
    let order = order_for(columns, rows, sizes.len());
    let mut column_widths: Vec<f64> = vec![0.0; columns];
    let mut row_depths: Vec<f64> = vec![0.0; rows];
    for (index, cell) in order.iter().enumerate().take(sizes.len()) {
        column_widths[cell.column] = column_widths[cell.column].max(sizes[index].width);
        row_depths[cell.row] = row_depths[cell.row].max(sizes[index].depth);
    }
    let total_width: f64 =
        column_widths.iter().sum::<f64>() + STREET_WIDTH * (columns.saturating_sub(1)) as f64;
    let total_depth: f64 =
        row_depths.iter().sum::<f64>() + STREET_WIDTH * (rows.saturating_sub(1)) as f64;
    GridGeometry {
        column_widths,
        row_depths,
        total_width,
        total_depth,
        cells: order,
    }
}

fn grid_geometry(sizes: &[Size], kind: LayoutKind) -> GridGeometry {
    if sizes.is_empty() {
        return GridGeometry {
            column_widths: Vec::new(),
            row_depths: Vec::new(),
            total_width: 0.0,
            total_depth: 0.0,
            cells: Vec::new(),
        };
    }
    if kind == LayoutKind::Manhattan {
        let columns = (sizes.len() as f64).sqrt().ceil() as usize;
        return geometry_for_columns(sizes, columns, row_major_cell_order);
    }
    let mut best: Option<GridGeometry> = None;
    let mut best_aspect = f64::INFINITY;
    for columns in 1..=sizes.len() {
        let order = if kind == LayoutKind::Spiral {
            spiral_cell_order
        } else {
            row_major_cell_order
        };
        let candidate = geometry_for_columns(sizes, columns, order);
        let aspect = if candidate.total_width > 0.0 && candidate.total_depth > 0.0 {
            (candidate.total_width / candidate.total_depth).ln().abs()
        } else {
            f64::INFINITY
        };
        if aspect < best_aspect {
            best_aspect = aspect;
            best = Some(candidate);
        }
    }
    best.unwrap_or_else(|| geometry_for_columns(sizes, 1, row_major_cell_order))
}

fn shelf_geometry(sizes: &[Size]) -> PackedChildren {
    if sizes.is_empty() {
        return PackedChildren {
            origins: Vec::new(),
            total_width: 0.0,
            total_depth: 0.0,
        };
    }
    let total_area: f64 = sizes.iter().map(|size| size.width * size.depth).sum();
    let target_width = total_area.sqrt();
    let mut rows: Vec<Vec<usize>> = Vec::new();
    let mut current: Vec<usize> = Vec::new();
    let mut current_width = 0.0;
    for (index, size) in sizes.iter().enumerate() {
        let wanted = if current.is_empty() {
            size.width
        } else {
            current_width + STREET_WIDTH + size.width
        };
        if !current.is_empty() && wanted > target_width {
            rows.push(std::mem::take(&mut current));
            current_width = 0.0;
        }
        current_width = if current.is_empty() {
            size.width
        } else {
            current_width + STREET_WIDTH + size.width
        };
        current.push(index);
    }
    if !current.is_empty() {
        rows.push(current);
    }
    let mut row_widths = Vec::new();
    let mut row_depths = Vec::new();
    for row in &rows {
        let mut width: f64 = 0.0;
        let mut depth: f64 = 0.0;
        for index in row {
            width += if width == 0.0 { 0.0 } else { STREET_WIDTH } + sizes[*index].width;
            depth = depth.max(sizes[*index].depth);
        }
        row_widths.push(width);
        row_depths.push(depth);
    }
    let mut total_width: f64 = 0.0;
    for width in &row_widths {
        total_width = total_width.max(*width);
    }
    let mut total_depth: f64 = row_depths.iter().sum();
    total_depth += STREET_WIDTH * (rows.len().saturating_sub(1)) as f64;
    let mut origins = vec![(0.0, 0.0); sizes.len()];
    let mut cursor_z = 0.0;
    for (row_index, row) in rows.iter().enumerate() {
        let mut cursor_x = (total_width - row_widths[row_index]) / 2.0;
        for index in row {
            origins[*index] = (cursor_x, cursor_z);
            cursor_x += sizes[*index].width + STREET_WIDTH;
        }
        cursor_z += row_depths[row_index] + STREET_WIDTH;
    }
    PackedChildren {
        origins,
        total_width,
        total_depth,
    }
}

fn pack_children(sizes: &[Size], kind: LayoutKind) -> PackedChildren {
    if kind == LayoutKind::Compact {
        return shelf_geometry(sizes);
    }
    let grid = grid_geometry(sizes, kind);
    let mut origins = vec![(0.0, 0.0); sizes.len()];
    let mut column_offsets = Vec::new();
    let mut cursor_x = 0.0;
    for width in &grid.column_widths {
        column_offsets.push(cursor_x);
        cursor_x += *width + STREET_WIDTH;
    }
    let mut row_offsets = Vec::new();
    let mut cursor_z = 0.0;
    for depth in &grid.row_depths {
        row_offsets.push(cursor_z);
        cursor_z += *depth + STREET_WIDTH;
    }
    for (index, cell) in grid.cells.iter().enumerate().take(sizes.len()) {
        origins[index] = (
            column_offsets[cell.column]
                + (grid.column_widths[cell.column] - sizes[index].width) / 2.0,
            row_offsets[cell.row] + (grid.row_depths[cell.row] - sizes[index].depth) / 2.0,
        );
    }
    PackedChildren {
        origins,
        total_width: grid.total_width,
        total_depth: grid.total_depth,
    }
}

fn collect_children<'a>(
    node: &'a DirectoryNode,
    cache: &mut HashMap<String, Size>,
    kind: LayoutKind,
    height_per_line: f64,
) -> Vec<PlacedChild<'a>> {
    let mut children = Vec::new();
    for child in &node.subdirectories {
        let measured = measure_directory(child, cache, kind, height_per_line);
        let weight = count_tree_files(child).max(1) as f64;
        children.push(PlacedChild {
            id: child.path.clone(),
            weight,
            node: Some(child),
            file: None,
            width: measured.width,
            depth: measured.depth,
        });
    }
    for file in &node.files {
        let side = footprint_side_for_lines(file.lines, height_per_line);
        children.push(PlacedChild {
            id: file.path.clone(),
            weight: 1.0,
            node: None,
            file: Some(file),
            width: side,
            depth: side,
        });
    }
    children.sort_by(compare_children);
    children
}

fn measure_directory(
    node: &DirectoryNode,
    cache: &mut HashMap<String, Size>,
    kind: LayoutKind,
    height_per_line: f64,
) -> Size {
    if let Some(cached) = cache.get(&node.path) {
        return *cached;
    }
    let children = collect_children(node, cache, kind, height_per_line);
    if children.is_empty() {
        return Size {
            width: 0.0,
            depth: 0.0,
        };
    }
    let sizes: Vec<Size> = children
        .iter()
        .map(|child| Size {
            width: child.width,
            depth: child.depth,
        })
        .collect();
    let packed = pack_children(&sizes, kind);
    let measured = Size {
        width: packed.total_width + BLOCK_INSET * 2.0,
        depth: packed.total_depth + BLOCK_INSET * 2.0,
    };
    cache.insert(node.path.clone(), measured);
    measured
}

fn layout_directory(
    node: &DirectoryNode,
    origin_x: f64,
    origin_z: f64,
    plates: &mut Vec<Plate>,
    boxes: &mut Vec<Box>,
    cache: &mut HashMap<String, Size>,
    kind: LayoutKind,
    height_per_line: f64,
) -> Size {
    let children = collect_children(node, cache, kind, height_per_line);
    if children.is_empty() {
        return Size {
            width: 0.0,
            depth: 0.0,
        };
    }
    let sizes: Vec<Size> = children
        .iter()
        .map(|child| Size {
            width: child.width,
            depth: child.depth,
        })
        .collect();
    let packed = pack_children(&sizes, kind);
    for (index, child) in children.iter().enumerate() {
        let child_x = origin_x + BLOCK_INSET + packed.origins[index].0;
        let child_z = origin_z + BLOCK_INSET + packed.origins[index].1;
        if let Some(directory) = child.node {
            let (wall, roof) = plate_colors_for(
                &district_color(top_name_of(&directory.path)),
                depth_of_path(&directory.path),
            );
            let placed = layout_directory(
                directory,
                child_x,
                child_z,
                plates,
                boxes,
                cache,
                kind,
                height_per_line,
            );
            plates.push(Plate {
                id: directory.path.clone(),
                rect: Rect {
                    x: child_x,
                    z: child_z,
                    width: placed.width,
                    depth: placed.depth,
                },
                wall,
                roof,
            });
        } else if let Some(file) = child.file {
            let (kind, roof) = file_style_for(&file.path, file.binary);
            let half = footprint_side_for_lines(file.lines, height_per_line) / 2.0;
            boxes.push(Box {
                id: file.path.clone(),
                kind,
                preview: file.text.clone(),
                x: child_x + half,
                z: child_z + half,
                half_width: half,
                half_depth: half,
                height: height_for_lines(file.lines, height_per_line),
                lines: file.lines,
                wall: shade_hex_color_from_rgb(roof_rgb(roof), PALETTE_SHADE_FACTOR),
                roof: roof_rgb(roof),
            });
        }
    }
    Size {
        width: packed.total_width + BLOCK_INSET * 2.0,
        depth: packed.total_depth + BLOCK_INSET * 2.0,
    }
}

fn roof_rgb(hex: &str) -> crate::model::Rgb {
    crate::colors::shade_hex_color(hex, 1.0)
}

pub fn layout_code_city(samples: &[FileSample], kind: LayoutKind, ignore: &[String]) -> CityModel {
    let kept: Vec<FileSample> = samples
        .iter()
        .filter(|sample| !is_ignored(&sample.path, ignore))
        .cloned()
        .collect();
    let tree = build_tree(&kept);
    let mut plates = Vec::new();
    let mut boxes = Vec::new();
    let mut cache = HashMap::new();
    let total_lines: usize = kept.iter().map(|sample| sample.lines).sum();
    let height_per_line = height_per_line_for_samples(kept.len(), total_lines);
    let root_size;

    if kind == LayoutKind::Treemap {
        let mean_lines = if kept.is_empty() {
            0.0
        } else {
            total_lines as f64 / kept.len() as f64
        };
        let weight_floor = mean_lines * TREEMAP_MIN_WEIGHT_FRACTION;
        let total_weight: f64 = kept
            .iter()
            .map(|sample| (sample.lines as f64).max(weight_floor))
            .sum();
        let side = total_weight.sqrt();
        root_size = Size {
            width: side,
            depth: side,
        };
        layout_treemap_directory(
            &tree,
            Rect {
                x: 0.0,
                z: 0.0,
                width: side,
                depth: side,
            },
            &mut plates,
            &mut boxes,
            height_per_line,
            weight_floor,
        );
    } else {
        root_size = layout_directory(
            &tree,
            0.0,
            0.0,
            &mut plates,
            &mut boxes,
            &mut cache,
            kind,
            height_per_line,
        );
    }

    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_z = f64::INFINITY;
    let mut max_z = f64::NEG_INFINITY;
    let mut max_height: f64 = 0.0;
    for box_item in &boxes {
        min_x = min_x.min(box_item.x - box_item.half_width);
        max_x = max_x.max(box_item.x + box_item.half_width);
        min_z = min_z.min(box_item.z - box_item.half_depth);
        max_z = max_z.max(box_item.z + box_item.half_depth);
        max_height = max_height.max(box_item.height);
    }
    if boxes.is_empty() {
        min_x = 0.0;
        max_x = root_size.width;
        min_z = 0.0;
        max_z = root_size.depth;
    }
    let shift_x = -(min_x + max_x) / 2.0;
    let shift_z = -(min_z + max_z) / 2.0;
    for box_item in &mut boxes {
        box_item.x += shift_x;
        box_item.z += shift_z;
    }
    for plate in &mut plates {
        plate.rect.x += shift_x;
        plate.rect.z += shift_z;
    }

    let mut ground_min_x = f64::INFINITY;
    let mut ground_max_x = f64::NEG_INFINITY;
    let mut ground_min_z = f64::INFINITY;
    let mut ground_max_z = f64::NEG_INFINITY;
    for plate in &plates {
        ground_min_x = ground_min_x.min(plate.rect.x);
        ground_max_x = ground_max_x.max(plate.rect.x + plate.rect.width);
        ground_min_z = ground_min_z.min(plate.rect.z);
        ground_max_z = ground_max_z.max(plate.rect.z + plate.rect.depth);
    }
    if plates.is_empty() {
        ground_min_x = min_x + shift_x;
        ground_max_x = max_x + shift_x;
        ground_min_z = min_z + shift_z;
        ground_max_z = max_z + shift_z;
    }
    let span = (ground_max_x - ground_min_x).max(ground_max_z - ground_min_z);
    let margin = GROUND_MIN_MARGIN.max(span * GROUND_MARGIN_FRACTION);
    let ground = Rect {
        x: ground_min_x - margin,
        z: ground_min_z - margin,
        width: ground_max_x - ground_min_x + margin * 2.0,
        depth: ground_max_z - ground_min_z + margin * 2.0,
    };

    CityModel {
        plates,
        boxes,
        ground,
        extent: Rect {
            x: min_x + shift_x,
            z: min_z + shift_z,
            width: max_x - min_x,
            depth: max_z - min_z,
        },
        max_height,
    }
}
