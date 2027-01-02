//! Which parts of the output have to be put together again.
//!
//! The output is divided into tiles. A frame around the whole picture changes only those along its edge, and everything in the middle
//! stays as it is.

use super::layer::{Kept, Region};

/// How many pixels a tile is wide and high.
const SIDE: i32 = 64;

pub struct Damage {
    limit: Region,
    columns: usize,
    tiles: Vec<bool>,
}

impl Damage {
    /// Nothing is damaged yet. `limit` is the whole output.
    pub fn new(limit: Region) -> Damage {
        let count = |pixels: u32| (pixels as usize).div_ceil(SIDE as usize);
        let columns = count(limit.width());
        Damage {
            limit,
            columns,
            tiles: vec![false; columns * count(limit.height())],
        }
    }

    pub fn add(&mut self, region: &Region) {
        let region = region.shared(&self.limit);
        if region.is_empty() {
            return;
        }
        for row in self.rows(region.top, region.bottom) {
            self.add_along(row, region.left, region.right);
        }
    }

    /// Only where it shows something.
    pub fn add_layers(&mut self, layers: &[Kept]) {
        for (y, left, right) in layers.iter().flat_map(Kept::runs) {
            self.add_along((y - self.limit.top) as usize / SIDE as usize, left, right);
        }
    }

    pub fn touches(&self, region: &Region) -> bool {
        let region = region.shared(&self.limit);
        if region.is_empty() {
            return false;
        }
        let mut rows = self.rows(region.top, region.bottom);
        rows.any(|row| self.tiles[self.along(row, region.left, region.right)].contains(&true))
    }

    /// Damaged tiles side by side are one region.
    pub fn regions(&self) -> Vec<Region> {
        let mut regions = Vec::new();
        for (row, tiles) in self.tiles.chunks(self.columns.max(1)).enumerate() {
            let top = self.limit.top + row as i32 * SIDE;
            let mut column = 0;
            for same in tiles.chunk_by(|one, other| one == other) {
                let left = self.limit.left + column * SIDE;
                column += same.len() as i32;
                if same[0] {
                    let region = Region {
                        left,
                        top,
                        right: left + same.len() as i32 * SIDE,
                        bottom: top + SIDE,
                    };
                    regions.push(region.shared(&self.limit));
                }
            }
        }
        regions
    }

    fn add_along(&mut self, row: usize, left: i32, right: i32) {
        let tiles = self.along(row, left, right);
        self.tiles[tiles].fill(true);
    }

    fn rows(&self, top: i32, bottom: i32) -> std::ops::Range<usize> {
        let (top, bottom) = (top - self.limit.top, bottom - self.limit.top);
        (top / SIDE) as usize..(bottom as usize).div_ceil(SIDE as usize)
    }

    fn along(&self, row: usize, left: i32, right: i32) -> std::ops::Range<usize> {
        let (left, right) = (left - self.limit.left, right - self.limit.left);
        let start = row * self.columns;
        start + (left / SIDE) as usize..start + (right as usize).div_ceil(SIDE as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_damaged_tiles_are_put_together_again() {
        let mut damage = Damage::new(Region::new(200, 130));
        assert!(damage.regions().is_empty());
        damage.add(&Region::new(10, 10).moved(-50, -50));
        assert!(damage.regions().is_empty(), "outside");
        damage.add(&Region::new(2, 1).moved(63, 129));
        let all = damage.regions();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0], Region::new(128, 2).moved(0, 128));
        assert!(damage.touches(&Region::new(1, 1).moved(0, 128)));
        assert!(!damage.touches(&Region::new(200, 128)));
        assert!(!damage.touches(&Region::default()));
    }
}
