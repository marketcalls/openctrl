//! Where the camera gave no pictures although it was wanted. Its last one would stand there as if the person had frozen, so the video
//! shows none of it. Only computes.

use openctrl_core::film::{Millis, Part};
use std::time::Duration;

/// A camera that works gives pictures all the time, and this is longer than it ever hesitates.
const STANDS: Duration = Duration::from_secs(2);

/// All times are those of the recording.
#[derive(Default)]
pub(super) struct Gaps {
    /// Of the newest picture.
    last: Option<Millis>,
    is_lost: bool,
    over: Vec<Part>,
}

impl Gaps {
    /// A picture of this moment came.
    pub fn picture(&mut self, at: Millis) {
        self.over = self.until(at);
        (self.last, self.is_lost) = (Some(at), false);
    }

    /// The source says that no more will come.
    pub fn lost(&mut self) {
        self.is_lost = true;
    }

    /// If the recording is so long now. As long as it goes on, nobody knows when a gap ends that is still open.
    pub fn now(&self, length: Millis, is_over: bool) -> Vec<Part> {
        let mut all = self.until(length);
        if !is_over
            && all.len() > self.over.len()
            && let Some(open) = all.last_mut()
        {
            open.to = Millis(u64::MAX);
        }
        all
    }

    fn until(&self, now: Millis) -> Vec<Part> {
        let mut all = self.over.clone();
        // Before the first picture one sees that one.
        if let Some(last) = self.last {
            let gap = Part::between(last, now);
            if gap.length() > STANDS.into() || self.is_lost && !gap.is_empty() {
                all.push(gap);
            }
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NEVER: u64 = u64::MAX;

    fn gaps(gaps: &Gaps, length: u64) -> Vec<(u64, u64)> {
        let all = gaps.now(Millis(length), false);
        all.iter().map(|it| (it.from.0, it.to.0)).collect()
    }

    #[test]
    fn a_gap_lasts_from_the_last_picture_to_the_next_one() {
        let mut camera = Gaps::default();
        assert_eq!(gaps(&camera, 9_000), [], "the first one is on its way");
        for at in [300, 333, 1_900, 1_933] {
            camera.picture(Millis(at));
        }
        assert_eq!(gaps(&camera, 2_500), [], "it only hesitates");
        assert_eq!(gaps(&camera, 4_000), [(1_933, NEVER)]);
        camera.picture(Millis(5_000));
        assert_eq!(gaps(&camera, 5_100), [(1_933, 5_000)]);
        // Pulled out, and nobody has to wait to know it.
        camera.lost();
        assert_eq!(gaps(&camera, 5_000), [(1_933, 5_000)]);
        let both = [(1_933, 5_000), (5_000, NEVER)];
        assert_eq!(gaps(&camera, 5_010), both);
        let at_the_end = camera.now(Millis(5_010), true);
        assert_eq!(at_the_end[1].to, Millis(5_010));
        camera.picture(Millis(5_400));
        assert_eq!(gaps(&camera, 5_500), [(1_933, 5_000), (5_000, 5_400)]);
    }
}
