//! Edges and centers that something can snap to while it is moved.

use openctrl_core::editor::{Area, Point};

#[derive(Default)]
pub struct Lines {
    across: Vec<f32>,
    down: Vec<f32>,
    /// To which something snaps right now.
    at: (Option<f32>, Option<f32>),
}

impl Lines {
    /// The left, the center and the right of each, and the same from the top to the bottom.
    pub fn of(areas: impl Iterator<Item = Area>) -> Lines {
        let mut lines = Lines::default();
        for area in areas {
            let center = area.center();
            lines.across.extend([area.x, center.x, area.right()]);
            lines.down.extend([area.y, center.y, area.bottom()]);
        }
        lines
    }

    pub fn let_go(&mut self) {
        self.at = (None, None);
    }

    /// How far a box has to go so that one of its edges or its center lies on a line, or else on the grid. Zero if nothing is
    /// closer than `reach`.
    pub fn for_box(&mut self, area: &Area, reach: f32, grid: Option<f32>) -> (f32, f32) {
        let center = area.center();
        let across = nearest(&self.across, [area.x, center.x, area.right()], reach);
        let down = nearest(&self.down, [area.y, center.y, area.bottom()], reach);
        self.at = (across.map(|it| it.1), down.map(|it| it.1));
        let to_grid = |place: f32| grid.map_or(0.0, |grid| (place / grid).round() * grid - place);
        (
            across.map_or_else(|| to_grid(area.x), |it| it.0),
            down.map_or_else(|| to_grid(area.y), |it| it.0),
        )
    }

    /// From one edge of the picture to the other.
    pub fn shown(&self, picture: &Area) -> Vec<(Point, Point)> {
        let across = self.at.0.map(|x| {
            let end = Point {
                x,
                y: picture.height,
            };
            (Point { x, y: 0.0 }, end)
        });
        let down = self.at.1.map(|y| {
            let end = Point {
                x: picture.width,
                y,
            };
            (Point { x: 0.0, y }, end)
        });
        across.into_iter().chain(down).collect()
    }
}

/// The way to the nearest line, and where that is.
fn nearest(lines: &[f32], places: [f32; 3], reach: f32) -> Option<(f32, f32)> {
    let all = lines
        .iter()
        .flat_map(|line| places.map(|place| (line - place, *line)));
    let near = all.filter(|(way, _)| way.abs() <= reach);
    near.min_by(|one, other| one.0.abs().total_cmp(&other.0.abs()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOX: Area = Area {
        x: 100.0,
        y: 50.0,
        width: 40.0,
        height: 20.0,
    };

    fn at(x: f32, y: f32) -> Area {
        Area { x, y, ..BOX }
    }

    #[test]
    fn the_nearest_edge_or_center_wins() {
        let mut lines = Lines::of([BOX].into_iter());
        assert_eq!(lines.for_box(&at(103.0, 200.0), 5.0, None), (-3.0, 0.0));
        assert_eq!(lines.shown(&BOX.grown(50.0)).len(), 1);
        // Its left edge beside the right one of the other.
        assert_eq!(lines.for_box(&at(138.0, 200.0), 5.0, None), (2.0, 0.0));
        assert_eq!(lines.for_box(&at(300.0, 200.0), 5.0, None), (0.0, 0.0));
        assert!(lines.shown(&BOX).is_empty());
    }

    #[test]
    fn the_grid_counts_where_no_line_is_near() {
        let mut lines = Lines::of([BOX].into_iter());
        let way = lines.for_box(&at(103.0, 208.0), 5.0, Some(10.0));
        assert_eq!(way, (-3.0, 2.0));
    }

    #[test]
    fn without_lines_nothing_snaps() {
        let mut lines = Lines::default();
        assert_eq!(lines.for_box(&BOX, 1000.0, None), (0.0, 0.0));
    }
}
