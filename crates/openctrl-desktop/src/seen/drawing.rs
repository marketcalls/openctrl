//! Where one can draw, and how a drawing becomes movements of the mouse.

use super::page::overlap;
use super::tree::{Node, above, is_frame, is_usable};
use super::words::Part;
use openctrl_core::drawing::{Drawing, Spot};
use openctrl_core::screen::{Place, Role, Trouble};
use std::time::Duration;

/// Anything smaller is a symbol or a small picture.
const SMALLEST: (f32, f32) = (200.0, 120.0);
/// Some pages hide texts for screen readers in a single point.
const DOT: f32 = 6.0;
/// The most things over one area. With more it is no area to draw in.
const MOST_OVER: usize = 80;
/// Of one window. A page full of photos has many large pictures, and nobody draws in those.
const MOST_AREAS: usize = 3;

const MOST_TEXTS: usize = 100;

/// From one movement to the next, so that an app that draws once for each picture of the screen still sees a curve.
const STEP: f32 = 8.0;
pub const PAUSE: Duration = Duration::from_millis(8);
/// Of a whole drawing, so half a minute. A longer one gets longer steps.
const MOST_STEPS: f32 = 4_000.0;
/// Of one movement from one point to another, so at most about two seconds.
const MOST_ON_THE_WAY: f32 = 250.0;

/// The largest areas in which nothing can be read or pressed.
pub fn areas(nodes: &[Node]) -> Vec<usize> {
    let size = |it: &usize| nodes[*it].place.width * nodes[*it].place.height;
    let mut found: Vec<_> = (0..nodes.len())
        .filter(|&it| free(nodes, it).is_some())
        .collect();
    found.sort_by(|a, b| size(b).total_cmp(&size(a)));
    found.truncate(MOST_AREAS);
    found
}

/// The largest part of this area that nothing lies over, such as a toolbar. Nothing if it is not a large area in which nothing can
/// be read or pressed.
pub fn free(nodes: &[Node], index: usize) -> Option<Place> {
    if !is_sheet(nodes, index) {
        return None;
    }
    // Of several layers over each other only the last one gets the mouse.
    let is_covered = (nodes[index].end..nodes.len())
        .any(|other| is_sheet(nodes, other) && covers(nodes[other].place, nodes[index].place));
    if is_covered {
        return None;
    }
    // On a page, what is around something can be smaller than it.
    let limits = above(nodes, index).filter(|&it| {
        nodes[it].part == Part::Page || !above(nodes, it).any(|it| nodes[it].part == Part::Page)
    });
    let mut seen = nodes[index].place;
    for limit in limits.map(|it| nodes[it].place).filter(has_size) {
        seen = overlap(seen, limit)?;
    }
    let is_over = |&other: &usize| {
        let node = &nodes[other];
        let is_around = (other..node.end).contains(&index);
        !is_around && (is_usable(node.role) || !node.name.is_empty())
    };
    let over = (0..nodes.len()).filter(is_over).map(|it| nodes[it].place);
    let over: Vec<_> = over
        .filter(|it| it.width > DOT && it.height > DOT)
        .filter_map(|it| overlap(it, seen))
        .collect();
    largest_free(seen, &over).filter(is_large)
}

/// The area in whose free part this point is. What the mouse hits there is often a layer over it that says nothing.
pub fn under(nodes: &[Node], (x, y): Spot) -> Option<usize> {
    let holds = |&it: &usize| free(nodes, it).is_some_and(|free| free.has(x, y));
    areas(nodes).into_iter().find(holds)
}

/// What the app itself calls the thing at this point, although it is no control that can be used. `usable` is what around it can
/// be. A button has its own name, but a row does something else than a picture in it.
pub fn name_there(nodes: &[Node], index: usize, usable: Option<usize>) -> Option<String> {
    let row = usable.filter(|&it| nodes[it].role == Role::Row);
    if usable != row {
        return None;
    }
    let holds_more = |it: usize| {
        let mut inside = nodes[it + 1..nodes[it].end].iter();
        inside.any(|it| is_usable(it.role) || it.part == Part::Row)
    };
    let around = std::iter::once(index).chain(above(nodes, index));
    let around = around.take_while(|&it| !is_frame(&nodes[it]) && !holds_more(it));
    let mut around = around.filter(|&it| row.is_none() || nodes[it].role == Role::Image);
    around.find_map(|it| {
        let name = nodes[it].name.trim();
        (!name.is_empty()).then(|| name.to_owned())
    })
}

fn is_sheet(nodes: &[Node], index: usize) -> bool {
    let is_plain = |node: &Node| {
        node.part == Part::Plain && matches!(node.role, Role::Image | Role::Group | Role::Other)
    };
    let node = &nodes[index];
    // Large pictures that are links or part of a list.
    let is_part = || {
        let mut around = above(nodes, index).map(|it| &nodes[it]);
        around.any(|it| is_usable(it.role) || matches!(it.part, Part::Row | Part::Menu))
    };
    // A larger thing with a sheet in it is what the sheet lies in.
    let is_nothing = |it: &Node| {
        let says_nothing = it.name.trim().is_empty() && it.value.is_none();
        is_plain(it) && says_nothing && !is_large(&it.place)
    };
    is_plain(node)
        && !node.disabled
        && is_large(&node.place)
        && nodes[index + 1..node.end].iter().all(is_nothing)
        && !is_part()
}

fn is_large(place: &Place) -> bool {
    place.width >= SMALLEST.0 && place.height >= SMALLEST.1
}

fn has_size(place: &Place) -> bool {
    place.width > 0.0 && place.height > 0.0
}

/// Whether `a` is where `b` is, or nearly.
pub fn covers(a: Place, b: Place) -> bool {
    const NEARLY: f32 = 0.9;
    let both = overlap(a, b).map_or(0.0, |it| it.width * it.height);
    both > 0.0 && both >= NEARLY * b.width * b.height
}

/// The largest rectangle in `whole` that touches none of these.
fn largest_free(whole: Place, over: &[Place]) -> Option<Place> {
    if over.len() > MOST_OVER {
        return None;
    }
    let bottom = |it: &Place| it.y + it.height;
    let mut edges: Vec<f32> = over.iter().flat_map(|it| [it.x, it.x + it.width]).collect();
    edges.extend([whole.x, whole.x + whole.width]);
    edges.sort_by(f32::total_cmp);
    edges.dedup();
    let mut over: Vec<_> = over.to_vec();
    over.sort_by(|a, b| a.y.total_cmp(&b.y));
    let mut best: Option<Place> = None;
    for (at, &left) in edges.iter().enumerate() {
        for &right in &edges[at + 1..] {
            // From the top down, the gaps between what is in this column.
            let mut from = whole.y;
            let inside = over
                .iter()
                .filter(|it| it.x < right && it.x + it.width > left);
            let ends = inside.map(|it| (it.y, bottom(it)));
            for (top, end) in ends.chain([(bottom(&whole), bottom(&whole))]) {
                let gap = Place {
                    x: left,
                    y: from,
                    width: right - left,
                    height: top - from,
                };
                let size = |it: &Place| it.width * it.height;
                if gap.height > 0.0 && best.as_ref().is_none_or(|best| size(&gap) > size(best)) {
                    best = Some(gap);
                }
                from = from.max(end);
            }
        }
    }
    best
}

/// What stands beside this area, such as "Sign here". Not what a toolbar says.
pub fn beside(nodes: &[Node], index: usize) -> Vec<String> {
    let is_text = |it: &usize| {
        let node = &nodes[*it];
        let in_a_bar = || above(nodes, *it).any(|it| nodes[it].part == Part::Toolbar);
        matches!(node.role, Role::Text | Role::Heading) && !node.name.is_empty() && !in_a_bar()
    };
    let mut around = above(nodes, index).map(|it| (it..nodes[it].end).filter(is_text));
    let texts = around.find_map(|mut texts| {
        let first = texts.next()?;
        Some(std::iter::once(first).chain(texts))
    });
    let texts = texts.into_iter().flatten().take(MOST_TEXTS);
    texts.map(|it| nodes[it].name.clone()).collect()
}

/// The way of the mouse from one point to another in small parts, because an app that sees only the ends notices no movement. And
/// a moment over the end of it, because apps look there before they take something.
pub fn way(from: Spot, to: Spot) -> Result<Vec<Spot>, Trouble> {
    /// Less than this is a click with a trembling hand.
    const SHORTEST: f32 = 3.0;
    let (x, y) = (to.0 - from.0, to.1 - from.1);
    let length = x.hypot(y);
    if length < SHORTEST {
        return Err(same_place());
    }
    let steps = (length / STEP).ceil().clamp(1.0, MOST_ON_THE_WAY);
    let part = |it: u16| {
        let part = f32::from(it) / steps;
        (from.0 + x * part, from.1 + y * part)
    };
    let mut line: Vec<Spot> = (0..steps as u16).map(part).collect();
    let beside = (to.0 + 1.0, to.1);
    line.extend([to, beside, to, beside, to]);
    Ok(line)
}

/// Down and up at the same place is a click.
pub fn same_place() -> Trouble {
    Trouble::Failed("Both are at the same place.".into())
}

pub fn no_sheet() -> Trouble {
    Trouble::Failed("One cannot draw there. Take an area that can be drawn in.".into())
}

/// Where the mouse goes, line by line, on the screen. `free` is the part of the area that the AI saw, and `moved` how far the window
/// has moved since then.
pub fn strokes(drawing: &Drawing, free: Place, moved: Spot) -> Vec<Vec<Spot>> {
    let far = |a: Spot, b: Spot| (b.0 - a.0).hypot(b.1 - a.1);
    let pairs = drawing.lines().iter().flat_map(|line| line.windows(2));
    let length: f32 = pairs.map(|two| far(two[0], two[1])).sum();
    let step = STEP.max(length / MOST_STEPS);
    let place = |(x, y): Spot| (free.x + moved.0 + x, free.y + moved.1 + y);
    let walk = |line: &Vec<Spot>| {
        let mut way = vec![place(line[0])];
        for two in line.windows(2) {
            let steps = (far(two[0], two[1]) / step).ceil().max(1.0) as usize;
            for part in 1..=steps {
                let part = part as f32 / steps as f32;
                let between = |a: f32, b: f32| a + (b - a) * part;
                way.push(place((
                    between(two[0].0, two[1].0),
                    between(two[0].1, two[1].1),
                )));
            }
        }
        way
    };
    drawing.lines().iter().map(walk).collect()
}

/// `free` is the part that the AI saw. Nothing if there was none.
pub fn fits(drawing: &Drawing, free: Option<Place>) -> Result<Place, Trouble> {
    let free = free.ok_or_else(no_sheet)?;
    if drawing.fits(free.width, free.height) {
        return Ok(free);
    }
    Err(Trouble::Failed(format!(
        "The drawing does not fit. The area is {} by {} points, and its top left corner is 0 0.",
        free.width.floor(),
        free.height.floor()
    )))
}

/// Something may have come up over the area since the AI saw it, such as the colors of the tool that was just chosen. Found out
/// before the first line, because half a drawing is worse than none.
pub fn still_fits(drawing: &Drawing, seen: Place, moved: Spot, now: Place) -> Result<(), Trouble> {
    /// Of what the systems round.
    const NEARLY: f32 = 1.0;
    let is_in =
        |at: f32, from: f32, length: f32| (from - NEARLY..=from + length + NEARLY).contains(&at);
    let mut spots = drawing.lines().iter().flatten();
    let all = spots.all(|(x, y)| {
        is_in(seen.x + moved.0 + x, now.x, now.width)
            && is_in(seen.y + moved.1 + y, now.y, now.height)
    });
    all.then_some(()).ok_or_else(|| {
        Trouble::Failed(
            "Something lies over that part of the area now, so nothing was drawn. The list shows how large it is now.".into(),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::super::tree::tests::tree;
    use super::*;

    fn at(x: f32, y: f32, width: f32, height: f32) -> Place {
        Place {
            x,
            y,
            width,
            height,
        }
    }

    const WINDOW: Place = Place {
        x: 0.0,
        y: 0.0,
        width: 1000.0,
        height: 800.0,
    };

    #[test]
    fn a_movement_goes_in_small_parts_and_ends_where_it_should() {
        let line = way((10.0, 20.0), (110.0, 20.0)).unwrap();
        assert_eq!(line.first(), Some(&(10.0, 20.0)));
        assert_eq!(line.last(), Some(&(110.0, 20.0)));
        assert!(line.windows(2).all(|two| two[1].0 - two[0].0 <= STEP));
        let long = way((0.0, 0.0), (9_000.0, 0.0)).unwrap();
        assert!(long.len() < 260, "{}", long.len());
        assert!(way((10.0, 20.0), (11.0, 21.0)).is_err());
    }

    /// Each line of the drawing with its place.
    fn window(things: &[(&str, Place)]) -> Vec<Node> {
        let lines: Vec<_> = things.iter().map(|it| it.0).collect();
        let mut nodes = tree(&lines.join("\n"));
        for (node, (_, place)) in nodes.iter_mut().zip(things) {
            node.place = *place;
        }
        nodes
    }

    #[test]
    fn an_empty_picture_is_free_but_for_the_toolbar_over_it() {
        let nodes = window(&[
            ("group", WINDOW),
            ("  image", at(0.0, 100.0, 1000.0, 700.0)),
            ("  bar", at(300.0, 110.0, 400.0, 40.0)),
            ("    button Pencil", at(300.0, 110.0, 200.0, 40.0)),
            ("    button Line", at(500.0, 110.0, 200.0, 40.0)),
            ("  button Zoom", at(20.0, 750.0, 100.0, 30.0)),
        ]);
        assert_eq!(free(&nodes, 1), Some(at(0.0, 150.0, 1000.0, 600.0)));
        assert_eq!(free(&nodes, 0), None, "everything lies in it");
        assert_eq!(areas(&nodes), [1]);
    }

    /// Beside it is the bar, and there a click reaches something else.
    #[test]
    fn a_point_of_the_free_part_belongs_to_the_area() {
        let nodes = window(&[
            ("group", WINDOW),
            ("  image", at(0.0, 100.0, 1000.0, 700.0)),
            ("  bar", at(300.0, 110.0, 400.0, 40.0)),
            ("    button Pencil", at(300.0, 110.0, 200.0, 40.0)),
        ]);
        assert_eq!(under(&nodes, (500.0, 400.0)), Some(1));
        assert_eq!(under(&nodes, (400.0, 120.0)), None);
        assert_eq!(under(&nodes, (500.0, 50.0)), None);
    }

    /// A bin that is only a picture has a name for people who cannot see. What holds more says nothing about the point.
    #[test]
    fn the_name_of_a_picture_that_is_no_button_is_told() {
        let nodes = tree(
            "
group The window
  page Delete everything
    group Tools
      button Save
      image Delete
      group Empty trash
        image
    list Trash
      row Budget
        text Delete old orders
        image Remove
      row Plan",
        );
        let at = |name: &str| nodes.iter().position(|it| it.name == name).unwrap();
        let there = |index, usable| name_there(&nodes, index, usable);
        assert_eq!(there(at("Delete"), None).as_deref(), Some("Delete"));
        let inside = at("Empty trash") + 1;
        assert_eq!(there(inside, None).as_deref(), Some("Empty trash"));
        assert_eq!(there(at("Tools"), None), None, "it holds a button");
        assert_eq!(there(at("Delete everything"), None), None);
        assert_eq!(there(at("Trash"), None), None, "it holds rows");
        assert_eq!(there(at("Save"), Some(at("Save"))), None, "known by itself");
        // The row opens, and the picture in it removes.
        let row = Some(at("Budget"));
        assert_eq!(there(at("Remove"), row).as_deref(), Some("Remove"));
        assert_eq!(
            there(at("Delete old orders"), row),
            None,
            "what it is called"
        );
    }

    #[test]
    fn what_is_out_of_view_is_not_free() {
        let nodes = window(&[
            ("group", WINDOW),
            ("  group", at(100.0, 100.0, 500.0, 400.0)),
            ("    image", at(0.0, 0.0, 3000.0, 3000.0)),
        ]);
        assert_eq!(free(&nodes, 2), Some(at(100.0, 100.0, 500.0, 400.0)));
        // On a page the thing around it may be smaller, and the page is what counts.
        let nodes = window(&[
            ("group", WINDOW),
            ("  page", at(0.0, 80.0, 1000.0, 720.0)),
            ("    group", at(0.0, 80.0, 1000.0, 10.0)),
            ("      image", at(0.0, 0.0, 1000.0, 900.0)),
        ]);
        assert_eq!(free(&nodes, 3), Some(at(0.0, 80.0, 1000.0, 720.0)));
    }

    #[test]
    fn of_several_layers_only_the_last_one_counts() {
        let sheet = at(0.0, 0.0, 800.0, 600.0);
        let nodes = window(&[("group", WINDOW), ("  image", sheet), ("  image", sheet)]);
        assert_eq!(areas(&nodes), [2]);
    }

    /// As a drawing site shows itself: the layer that gets the mouse has a text in it for whoever cannot see it.
    #[test]
    fn a_sheet_under_a_layer_with_a_hidden_text_is_free() {
        let page = at(80.0, 147.0, 1300.0, 763.0);
        let nodes = window(&[
            ("group", at(80.0, 60.0, 1300.0, 850.0)),
            ("  page", page),
            ("    bar", at(500.0, 163.0, 460.0, 44.0)),
            ("      button Pencil", at(500.0, 163.0, 44.0, 44.0)),
            ("    group", page),
            ("      image", page),
            ("    group", page),
            ("      image", page),
            ("    group", page),
            ("      text Drawing canvas", at(80.0, 147.0, 1300.0, 10.0)),
        ]);
        assert_eq!(areas(&nodes), [7]);
        assert_eq!(free(&nodes, 7), Some(at(80.0, 207.0, 1300.0, 703.0)));
    }

    #[test]
    fn what_can_be_read_or_pressed_is_no_area_to_draw_in() {
        let sheet = at(0.0, 0.0, 800.0, 600.0);
        let line = at(10.0, 10.0, 300.0, 20.0);
        for things in [
            &[("group", sheet), ("  text Hello", line)][..],
            &[("group", sheet), ("  button Pay", line)],
            &[("group", sheet), ("  field =Sam", line)],
            &[("list", sheet)],
            &[("area", sheet)],
            &[("button", sheet)],
            &[("page", sheet)],
            &[("dialog", sheet)],
            &[("image", at(0.0, 0.0, 199.0, 600.0))],
            &[("image", at(0.0, 0.0, 800.0, 119.0))],
            &[("link", sheet), ("  image", sheet)],
            &[("entry", sheet), ("  image", sheet)],
        ] {
            assert_eq!(areas(&window(things)), [0; 0], "{things:?}");
        }
        let mut off = window(&[("image", sheet)]);
        assert_eq!(areas(&off), [0]);
        off[0].disabled = true;
        assert_eq!(areas(&off), [0; 0]);
    }

    #[test]
    fn a_covered_area_and_all_but_the_largest_ones_are_left_out() {
        let sheet = at(0.0, 0.0, 800.0, 600.0);
        let nodes = window(&[
            ("group", WINDOW),
            ("  image", sheet),
            ("  area Text", sheet),
        ]);
        assert_eq!(areas(&nodes), [0; 0]);
        let photo = |row: f32, width: f32| at(0.0, row * 150.0, width, 140.0);
        let nodes = window(&[
            ("group", WINDOW),
            ("  image", photo(0.0, 210.0)),
            ("  image", photo(1.0, 230.0)),
            ("  image", photo(2.0, 220.0)),
            ("  image", photo(3.0, 240.0)),
        ]);
        assert_eq!(areas(&nodes), [4, 2, 3]);
    }

    #[test]
    fn a_line_goes_in_small_steps_over_every_corner() {
        let drawing = Drawing::read("M 0 0 H 20 V 4 M 50 50 h 0").unwrap();
        let area = at(100.0, 200.0, 300.0, 200.0);
        let lines = strokes(&drawing, area, (5.0, -5.0));
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].first(), Some(&(105.0, 195.0)));
        assert!(lines[0].contains(&(125.0, 195.0)), "{lines:?}");
        assert_eq!(lines[0].last(), Some(&(125.0, 199.0)));
        assert_eq!(lines[1], [(155.0, 245.0), (155.0, 245.0)]);
        for two in lines[0].windows(2) {
            assert!((two[1].0 - two[0].0).hypot(two[1].1 - two[0].1) <= STEP);
        }
    }

    #[test]
    fn a_drawing_that_does_not_fit_is_refused_with_the_size() {
        let area = at(100.0, 200.0, 300.5, 200.0);
        let wide = Drawing::read("M 0 0 H 301").unwrap();
        let Err(Trouble::Failed(why)) = fits(&wide, Some(area)) else {
            panic!("it fits")
        };
        assert!(why.contains("300 by 200"), "{why}");
        assert!(fits(&Drawing::read("M 0 0 H 300").unwrap(), Some(area)).is_ok());
        assert!(fits(&wide, None).is_err());
    }

    #[test]
    fn a_long_drawing_takes_no_longer_than_half_a_minute() {
        let area = at(0.0, 0.0, 1000.0, 1000.0);
        let path = "M 0 0 H 1000 M 0 9 H 1000 ".repeat(100);
        let lines = strokes(&Drawing::read(&path).unwrap(), area, (0.0, 0.0));
        let steps: usize = lines.iter().map(Vec::len).sum();
        assert!(steps < 4_500, "{steps}");
    }
}
