// Shared height sizing: raw proportional height with a visibility floor, so
// grid-family and treemap agree on what one line means before capping.
const MIN_BOX_HEIGHT: f64 = 0.3;

pub fn raw_height_for_lines(lines: usize, height_per_line: f64) -> f64 {
    if lines == 0 {
        MIN_BOX_HEIGHT
    } else {
        (lines as f64 * height_per_line).max(MIN_BOX_HEIGHT)
    }
}
