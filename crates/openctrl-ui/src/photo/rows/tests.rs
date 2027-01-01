use super::*;
use crate::photo::tests::sheet;
use openctrl_core::editor::{Cover, ShadowSetting, Tip};

/// The words of the rows, in their order.
fn words(rows: &[Row]) -> Vec<String> {
    rows.iter()
        .map(|row| match row {
            Row::Ready(all) => format!("{} ready", all.len()),
            Row::Inks { label, .. } | Row::Strip { label, .. } | Row::Do { label, .. } => {
                (*label).into()
            }
            Row::Slide(slide) => slide.label.into(),
            Row::Switches(all) => {
                let labels: Vec<_> = all.iter().map(|one| one.label).collect();
                labels.join(" | ")
            }
            Row::Note(_) => "note".into(),
            Row::Effect(effect, _) => effect.name().into(),
            row => format!("{row:?}"),
        })
        .collect()
}

fn rows(tool: Tool, change: impl FnOnce(&mut Style, &mut Ways)) -> Vec<Row> {
    let (mut style, mut ways) = (Style::of(tool), Ways::default());
    change(&mut style, &mut ways);
    let sheet = sheet(780, 520);
    of_tool(
        tool,
        &Now {
            style: &style,
            sheet: &sheet,
            ways: &ways,
            paper: Paper::new(false),
            own_pictures: &[],
            chosen: 0,
        },
    )
}

#[test]
fn an_arrow_has_the_settings_of_the_design() {
    let usual = words(&rows(Tool::Arrow, |_, _| {}));
    let design = [
        "12 ready",
        "Color",
        "Start",
        "End",
        "Line",
        "Width",
        "Head",
        "See-through",
        "Curved | Shadow",
    ];
    assert_eq!(usual, design);
    // Each end has its own size as soon as both have a tip.
    let both = words(&rows(Tool::Arrow, |style, _| style.start = Tip::Dot));
    assert!(both.contains(&"Start size".into()) && both.contains(&"End size".into()));
    let none = words(&rows(Tool::Arrow, |style, _| style.end = Tip::Plain));
    assert!(!none.contains(&"Head".into()));
}

#[test]
fn every_tool_has_settings_except_the_styles_of_the_person() {
    for tool in Tool::ALL {
        let rows = words(&rows(tool, |_, _| {}));
        assert_eq!(rows.is_empty(), tool == Tool::MyStyles, "{tool:?}");
        for (place, row) in rows.iter().enumerate() {
            let first = rows.iter().position(|other| other == row);
            assert_eq!(first, Some(place), "{tool:?} has {row} twice");
        }
    }
}

#[test]
fn the_rows_of_each_tool_are_those_of_the_design() {
    let of = |tool| words(&rows(tool, |_, _| {})).join(", ");
    for (tool, design) in [
        (
            Tool::Move,
            "Find things in the picture by itself, Snap to edges and centers",
        ),
        (Tool::Area, ", Left behind, Snap to what is there"),
        (
            Tool::SameColor,
            "How alike, Left behind, In the whole picture",
        ),
        (Tool::Crop, "Shape, Width, Height"),
        (Tool::CutOut, "6 ready, Direction, Gap"),
        (
            Tool::Line,
            "12 ready, Color, Ends, Line, Width, See-through, Curved | Shadow",
        ),
        (
            Tool::Pen,
            "6 ready, Color, Tip, Width, See-through, Smooth the line, Shadow",
        ),
        (
            Tool::Marker,
            "6 ready, See-through, Follow the line of text",
        ),
        (
            Tool::Shape,
            "12 ready, Inside, Edge, Edge line, Width, See-through, Shadow",
        ),
        (
            Tool::Symbol,
            "Collection, 12 ready, Size, See-through, Shadow",
        ),
        (Tool::Magnify, "6 ready, Form, Bigger by, Edge width"),
        (Tool::Hide, "6 ready, , note"),
        (
            Tool::Simplify,
            "6 ready, Color, Colors from the picture, The whole picture at once",
        ),
        (
            Tool::Fill,
            "6 ready, How alike, See-through, Take a color from the picture",
        ),
        (Tool::Eraser, "6 ready, Width, See-through, Soft edge"),
    ] {
        assert_eq!(of(tool), design, "{tool:?}");
    }
}

#[test]
fn a_blur_can_be_stronger_but_black_cannot() {
    let black = words(&rows(Tool::Hide, |_, _| {}));
    assert!(!black.contains(&"How strong".into()));
    let blur = words(&rows(Tool::Hide, |style, _| style.cover = Cover::Blur));
    assert!(blur.contains(&"How strong".into()));
}

#[test]
fn a_press_on_a_label_unfolds_more_below_it() {
    let closed = words(&rows(Tool::Text, |_, _| {}));
    let open = words(&rows(Tool::Text, |_, ways| {
        ways.any_color = Some(Ink::Edge)
    }));
    let edge = open.iter().position(|row| row == "Edge").unwrap();
    assert!(open[edge + 1].starts_with("AnyColor(Edge"));
    let below = ["Lighter", "Stronger", "Take a color from the picture"];
    assert_eq!(open[edge + 2..edge + 5], below);
    assert_eq!(open.len(), closed.len() + 4);
    // The shadow only as long as there is one.
    let about = |on: bool| {
        words(&rows(Tool::Shape, |style, ways| {
            style.shadow = on.then(openctrl_picture::Shadow::default);
            ways.more_about_shadow = true;
        }))
    };
    assert!(about(true).contains(&"FallsTo".into()));
    assert!(!about(false).contains(&"FallsTo".into()));
}

#[test]
fn a_slider_stops_at_its_ends_and_at_its_steps() {
    let gives = |value| set(Setting::Width(Amount::To(value)));
    let slide = |value| Slide::new("Width", value, (0.0, 25.0), gives).step(0.5);
    assert_eq!(slide(7.0).place(), 0.28);
    assert_eq!(slide(900.0).place(), 1.0);
    assert_eq!(slide(f32::NAN).place(), 0.0);
    assert_eq!(slide(7.0).at(0.5), 12.5);
    assert_eq!(slide(7.0).at(-4.0), 0.0);
    assert_eq!(slide(7.0).moved(1.0), 7.5);
    assert_eq!(slide(24.8).moved(1.0), 25.0);
    let nowhere = Slide::new("Width", 1.0, (1.0, 1.0), gives);
    assert_eq!((nowhere.place(), nowhere.at(0.7)), (0.0, 1.0));
}

#[test]
fn numbers_are_written_as_people_write_them() {
    assert_eq!(plainly(7.0), "7");
    assert_eq!(plainly(3.54), "3.5");
    assert_eq!(plainly(-0.01), "0");
    assert_eq!(percent(33.4), "33%");
    assert_eq!([signed(8.0), signed(0.0), signed(-3.2)], ["+8", "0", "-3"]);
}

fn whole(change: impl FnOnce(&mut Ways, &mut Sheet), chosen: usize) -> Vec<Row> {
    let (mut ways, mut sheet) = (Ways::default(), sheet(780, 520));
    change(&mut ways, &mut sheet);
    let style = Style::of(Tool::Move);
    of_whole(&Now {
        style: &style,
        sheet: &sheet,
        ways: &ways,
        paper: Paper::new(false),
        own_pictures: &[],
        chosen,
    })
}

#[test]
fn every_effect_can_be_unfolded_and_shows_how_it_begins() {
    use openctrl_core::editor::Effect;
    for effect in Effect::ALL {
        let rows = whole(|ways, _| ways.open = Some(Part::Effect(effect)), 0);
        let at = rows
            .iter()
            .position(|row| *row == Row::Effect(effect, false))
            .unwrap();
        assert_eq!(rows[at + 1], Row::Preview(effect));
        assert!(!matches!(rows[at + 2], Row::Effect(..)), "{effect:?}");
        assert!(!begins_with(effect).is_empty());
    }
}

#[test]
fn the_small_picture_shows_an_effect_before_it_is_on() {
    use openctrl_core::editor::Effect;
    let sheet = sheet(780, 520);
    for effect in Effect::ALL {
        let with = with_effect(&sheet, effect);
        // Nobody has said yet which color is replaced.
        let shows = effect != Effect::ReplaceColor;
        assert_eq!(with.whole != sheet.whole, shows, "{effect:?}");
        assert_eq!(with_effect(&with, effect).whole, with.whole);
    }
}

#[test]
fn lining_up_needs_marks_that_can_be_lined_up() {
    let has = |chosen, label: &str| words(&whole(|_, _| {}, chosen)).contains(&label.to_string());
    assert!(!has(0, "To the front"));
    assert!(has(1, "To the front") && !has(1, "Line up on the left"));
    assert!(has(2, "Line up on the left") && !has(2, "Same gaps"));
    assert!(has(3, "Same gaps") && has(3, "Group"));
}

#[test]
fn the_size_of_an_empty_picture_does_not_break_the_sliders() {
    for part in [Part::Size, Part::Canvas] {
        let rows = whole(
            |ways, sheet| {
                ways.open = Some(part);
                sheet.ground = std::sync::Arc::new(openctrl_picture::Pixmap::new(1, 1).unwrap());
            },
            0,
        );
        for row in rows {
            if let Row::Slide(slide) = row {
                assert!(slide.at(0.0) >= 1.0 && slide.at(1.0) >= 1.0);
            }
        }
    }
}

#[test]
fn a_shadow_is_switched_with_one_order() {
    let rows = rows(Tool::Shape, |_, _| {});
    let Some(Row::Switches(switches)) = rows.last() else {
        panic!("the last row is the shadow");
    };
    let off = set(Setting::Shadow(ShadowSetting::On(false)));
    assert_eq!(switches[0].press, off);
    assert!(switches[0].on && switches[0].more.is_some());
}

#[test]
fn the_color_with_which_an_effect_begins_has_its_ring() {
    use openctrl_core::editor::Effect;
    for (effect, label, color) in [
        (Effect::Border, "Color", Color::INK),
        (Effect::Background, "Color", Color::AMBER),
        (Effect::ReplaceColor, "New color", Color::BLUE),
    ] {
        let rows = whole(|ways, _| ways.open = Some(Part::Effect(effect)), 0);
        let ringed = rows.iter().find_map(|row| match row {
            Row::Inks {
                label: this, now, ..
            } if *this == label => Some(*now),
            _ => None,
        });
        assert_eq!(ringed, Some(Some(color)), "{effect:?}");
    }
}
