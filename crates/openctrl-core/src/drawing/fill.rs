//! Fills a closed line with color, line by line, as a person does it with a thick pen.

use super::Spot;

/// How much of the pen's thickness lies between two lines. The rest overlaps, so that nothing shows between them.
const NEXT: f32 = 0.8;

/// The ways of a pen of this thickness inside a closed line. Nothing if it is not closed, or thinner than the pen.
pub(super) fn fill(line: &[Spot], pen: f32) -> Vec<Vec<Spot>> {
    if line.len() < 4 || line.first() != line.last() {
        return vec![];
    }
    let ys = || line.iter().map(|spot| spot.1);
    let (top, bottom) = (ys().fold(f32::MAX, f32::min), ys().fold(f32::MIN, f32::max));
    let (first, last) = (top + pen / 2.0, bottom - pen / 2.0);
    if last < first {
        return vec![];
    }
    let rows = ((last - first) / (pen * NEXT)).ceil();
    let y = |row: u16| match rows > 0.0 {
        true => first + (last - first) * f32::from(row) / rows,
        false => first,
    };
    let mut ways: Vec<Vec<Spot>> = vec![];
    // Where a shape has one part in each row, the pen stays down and goes to and fro.
    let mut was_whole = false;
    for row in 0..=rows as u16 {
        let y = y(row);
        let parts = inside(line, y, pen);
        let is_whole = parts.len() == 1;
        for (from, to) in parts {
            let there = [(from, y), (to, y)];
            match ways.last_mut().filter(|_| was_whole && is_whole) {
                Some(way) => {
                    let end = way[way.len() - 1].0;
                    let is_nearer = (end - from).abs() <= (end - to).abs();
                    way.extend(if is_nearer {
                        there
                    } else {
                        [there[1], there[0]]
                    });
                }
                None => ways.push(there.to_vec()),
            }
        }
        was_whole = is_whole;
    }
    ways
}

/// The parts of this row that lie inside, without half of the pen at each end.
fn inside(line: &[Spot], y: f32, pen: f32) -> Vec<(f32, f32)> {
    let crosses = |two: &[Spot]| {
        let ((ax, ay), (bx, by)) = (two[0], two[1]);
        ((ay <= y) != (by <= y)).then_some(ax + (bx - ax) * (y - ay) / (by - ay))
    };
    let mut at: Vec<f32> = line.windows(2).filter_map(crosses).collect();
    at.sort_by(f32::total_cmp);
    let parts = at.as_chunks().0.iter().map(|[from, to]| (*from, *to));
    let parts = parts.filter(|(from, to)| to - from >= pen);
    parts
        .map(|(from, to)| (from + pen / 2.0, to - pen / 2.0))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SQUARE: [Spot; 5] = [
        (0.0, 0.0),
        (100.0, 0.0),
        (100.0, 50.0),
        (0.0, 50.0),
        (0.0, 0.0),
    ];

    #[test]
    fn a_square_is_filled_without_lifting_the_pen_and_without_a_gap() {
        let ways = fill(&SQUARE, 10.0);
        assert_eq!(ways.len(), 1);
        let way = &ways[0];
        assert_eq!(way[0], (5.0, 5.0));
        assert_eq!(way[1], (95.0, 5.0));
        // It goes on where it is, and not from the left again.
        assert_eq!(way[2].0, 95.0);
        assert_eq!(way[3].0, 5.0);
        assert_eq!(way.last().unwrap().1, 45.0);
        for two in way.windows(2) {
            assert!(two[1].1 - two[0].1 <= 8.0, "{two:?}");
        }
        let is_inside = |(x, y): &Spot| (5.0..=95.0).contains(x) && (5.0..=45.0).contains(y);
        assert!(way.iter().all(is_inside), "{way:?}");
    }

    #[test]
    fn where_a_shape_has_two_parts_the_pen_is_lifted() {
        // The letter U.
        let u = [
            (0.0, 0.0),
            (30.0, 0.0),
            (30.0, 60.0),
            (70.0, 60.0),
            (70.0, 0.0),
            (100.0, 0.0),
            (100.0, 100.0),
            (0.0, 100.0),
            (0.0, 0.0),
        ];
        let ways = fill(&u, 10.0);
        let is_between = |way: &Vec<Spot>| {
            let mut ends = way.windows(2);
            ends.any(|two| two[0].1 < 60.0 && two[0].0 < 35.0 && two[1].0 > 65.0)
        };
        assert!(!ways.iter().any(is_between), "{ways:?}");
        assert!(ways.len() > 10);
        let is_over = |way: &Vec<Spot>| way.iter().any(|spot| spot.1 > 90.0);
        assert!(ways.iter().any(is_over));
    }

    #[test]
    fn what_is_open_or_thinner_than_the_pen_stays_empty() {
        assert_eq!(fill(&SQUARE[..4], 10.0), Vec::<Vec<Spot>>::new());
        assert_eq!(fill(&SQUARE, 60.0), Vec::<Vec<Spot>>::new());
        // As thick as the shape is high: one line through the middle.
        assert_eq!(fill(&SQUARE, 50.0), [[(25.0, 25.0), (75.0, 25.0)]]);
    }
}
