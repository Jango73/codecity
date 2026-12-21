// Squarified treemap: directories tile their rectangle by line count,
// files become cuboids with area and height both encoding size. A weight
// floor keeps tiny files visible instead of slivers.
use crate::colors::{
    PALETTE_SHADE_FACTOR, depth_of_path, district_color, plate_colors_for,
    shade_hex_color_from_rgb, top_name_of,
};
use crate::kind::file_style_for;
use crate::model::{Box, FileSample, Plate, Rect};
use crate::sizing::raw_height_for_lines;
use crate::tree::DirectoryNode;

const TREEMAP_DIR_INSET: f64 = 0.3;
pub const TREEMAP_MIN_WEIGHT_FRACTION: f64 = 0.05;

struct TreemapChild<'a> {
    id: String,
    weight: f64,
    node: Option<&'a DirectoryNode>,
    file: Option<&'a FileSample>,
}

fn subtree_weight(node: &DirectoryNode, floor: f64) -> f64 {
    node.files
        .iter()
        .map(|file| file.lines as f64)
        .map(|lines| lines.max(floor))
        .sum::<f64>()
        + node
            .subdirectories
            .iter()
            .map(|child| subtree_weight(child, floor))
            .sum::<f64>()
}

fn row_worst(row: &[f64], row_sum: f64, side: f64) -> f64 {
    if row.is_empty() || row_sum <= 0.0 {
        return 0.0;
    }
    let largest = row.iter().copied().fold(0.0_f64, f64::max);
    let smallest = row.iter().copied().fold(f64::INFINITY, f64::min);
    if smallest <= 0.0 {
        return f64::INFINITY;
    }
    let squared = side * side;
    let scaled = row_sum * row_sum;
    (squared * largest / scaled).max(scaled / (squared * smallest))
}

pub fn squarify_tiles(weights: &[f64], rect: Rect) -> Vec<Rect> {
    let mut tiles = vec![Rect::default(); weights.len()];
    let total: f64 = weights.iter().sum();
    if total <= 0.0 {
        let tile_count = tiles.len();
        let share = if tile_count == 0 {
            0.0
        } else {
            rect.width / tile_count as f64
        };
        for (index, tile) in tiles.iter_mut().enumerate() {
            tile.x = rect.x + share * index as f64;
            tile.z = rect.z;
            tile.width = if index == tile_count - 1 {
                rect.x + rect.width - tile.x
            } else {
                share
            };
            tile.depth = rect.depth;
        }
        return tiles;
    }

    let mut ranked: Vec<(usize, f64)> = weights.iter().copied().enumerate().collect();
    ranked.sort_by(|first, second| second.1.total_cmp(&first.1));
    let mut rest = rect;
    let mut rest_weight = total;
    let mut row: Vec<(usize, f64)> = Vec::new();
    let mut row_sum = 0.0;

    for item in ranked {
        let candidate: Vec<f64> = row
            .iter()
            .map(|entry| entry.1)
            .chain(std::iter::once(item.1))
            .collect();
        let candidate_sum = row_sum + item.1;
        let side = rest.width.max(rest.depth);
        if !row.is_empty()
            && row_worst(&candidate, candidate_sum, side)
                > row_worst(
                    &row.iter().map(|entry| entry.1).collect::<Vec<_>>(),
                    row_sum,
                    side,
                )
        {
            lay_row(
                &mut tiles,
                &mut rest,
                &mut rest_weight,
                &mut row,
                &mut row_sum,
            );
        }
        row.push(item);
        row_sum += item.1;
    }
    if !row.is_empty() {
        lay_row(
            &mut tiles,
            &mut rest,
            &mut rest_weight,
            &mut row,
            &mut row_sum,
        );
    }
    tiles
}

fn lay_row(
    tiles: &mut [Rect],
    rest: &mut Rect,
    rest_weight: &mut f64,
    row: &mut Vec<(usize, f64)>,
    row_sum: &mut f64,
) {
    let horizontal = rest.width >= rest.depth;
    let long_side = rest.width.max(rest.depth);
    let short_side = rest.width.min(rest.depth);
    let last_row = *rest_weight - *row_sum <= 0.0;
    let thickness = if last_row {
        short_side
    } else {
        (*row_sum / *rest_weight) * short_side
    };
    let mut cursor = 0.0;
    for (position, item) in row.iter().enumerate() {
        let length = if position == row.len() - 1 {
            long_side - cursor
        } else {
            item.1 / *row_sum * long_side
        };
        if horizontal {
            tiles[item.0] = Rect {
                x: rest.x + cursor,
                z: rest.z,
                width: length,
                depth: thickness,
            };
        } else {
            tiles[item.0] = Rect {
                x: rest.x,
                z: rest.z + cursor,
                width: thickness,
                depth: length,
            };
        }
        cursor += length;
    }
    if horizontal {
        *rest = Rect {
            x: rest.x,
            z: rest.z + thickness,
            width: rest.width,
            depth: rest.depth - thickness,
        };
    } else {
        *rest = Rect {
            x: rest.x + thickness,
            z: rest.z,
            width: rest.width - thickness,
            depth: rest.depth,
        };
    }
    *rest_weight -= *row_sum;
    row.clear();
    *row_sum = 0.0;
}

fn collect_children<'a>(node: &'a DirectoryNode, floor: f64) -> Vec<TreemapChild<'a>> {
    let mut children: Vec<TreemapChild<'a>> = node
        .subdirectories
        .iter()
        .map(|child| TreemapChild {
            id: child.path.clone(),
            weight: subtree_weight(child, floor),
            node: Some(child),
            file: None,
        })
        .collect();
    children.extend(node.files.iter().map(|file| TreemapChild {
        id: file.path.clone(),
        weight: (file.lines as f64).max(floor),
        node: None,
        file: Some(file),
    }));
    children.sort_by(|first, second| {
        second
            .weight
            .total_cmp(&first.weight)
            .then_with(|| first.id.cmp(&second.id))
    });
    children
}

pub fn layout_treemap_directory(
    node: &DirectoryNode,
    rect: Rect,
    plates: &mut Vec<Plate>,
    boxes: &mut Vec<Box>,
    height_per_line: f64,
    weight_floor: f64,
) {
    let children = collect_children(node, weight_floor);
    if children.is_empty() {
        return;
    }
    let fits_frame = rect.width > TREEMAP_DIR_INSET * 2.0 && rect.depth > TREEMAP_DIR_INSET * 2.0;
    let inner = if fits_frame {
        Rect {
            x: rect.x + TREEMAP_DIR_INSET,
            z: rect.z + TREEMAP_DIR_INSET,
            width: rect.width - TREEMAP_DIR_INSET * 2.0,
            depth: rect.depth - TREEMAP_DIR_INSET * 2.0,
        }
    } else {
        rect
    };
    let weights: Vec<f64> = children.iter().map(|child| child.weight).collect();
    let tiles = squarify_tiles(&weights, inner);
    for (child, tile) in children.iter().zip(tiles) {
        if let Some(node) = child.node {
            let (wall, roof) = plate_colors_for(
                &district_color(top_name_of(&node.path)),
                depth_of_path(&node.path),
            );
            layout_treemap_directory(node, tile, plates, boxes, height_per_line, weight_floor);
            plates.push(Plate {
                id: node.path.clone(),
                rect: tile,
                wall,
                roof,
            });
        } else if let Some(file) = child.file {
            let (kind, roof) = file_style_for(&file.path, file.binary);
            boxes.push(Box {
                id: file.path.clone(),
                kind,
                preview: file.text.clone(),
                x: tile.x + tile.width / 2.0,
                z: tile.z + tile.depth / 2.0,
                half_width: tile.width / 2.0,
                half_depth: tile.depth / 2.0,
                height: raw_height_for_lines(file.lines, height_per_line),
                lines: file.lines,
                wall: shade_hex_color_from_rgb(roof_rgb(roof), PALETTE_SHADE_FACTOR),
                roof: roof_rgb(roof),
            });
        }
    }
}

fn roof_rgb(hex: &str) -> crate::model::Rgb {
    crate::colors::shade_hex_color(hex, 1.0)
}
