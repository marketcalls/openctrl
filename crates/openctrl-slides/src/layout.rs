//! The layouts that the app offers for a new slide, and the places in each of them. A slide takes the places of its layout, so its
//! texts show up in the outline, and "reset" in the app finds its way back.

use crate::role::Role;
use openctrl_core::editor::Area;
use openctrl_core::slides::look;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    First,
    Points,
    TwoColumns,
    ThreeColumns,
    Number,
    Table,
    Picture,
    /// Only a title, with a line below it.
    Title,
}

/// What belongs into a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Content {
    Text(Role),
    Table,
    Picture,
}

pub struct Place {
    pub content: Content,
    /// The kind of the place in the words of the format. Nothing where anything may go.
    pub kind: Option<&'static str>,
    /// Ties the place on the slide to the one in the layout. The title has none, because there is only one.
    pub index: Option<u32>,
    pub area: Area,
}

/// The indices of the places at the bottom are the ones that the app itself gives them.
pub const DATE: u32 = 10;
pub const NAME: u32 = 11;
pub const SLIDE_NUMBER: u32 = 12;
const UNDER: u32 = 13;
const FIRST_FREE: u32 = 14;

pub const WIDTH: f32 = look::SHEET.0 - 2.0 * look::EDGE;
/// Where the foot begins, and what stands in the middle has to end.
pub const FOOT: f32 = look::SHEET.1 - look::EDGE - look::FOOT.line;
/// A box is a little higher than its text. The app would make the text smaller as soon as somebody clicks into it otherwise.
pub const FREE_IN_BOX: f32 = 4.0;
/// As high as the letters of other scripts need it, and it ends at the edge.
const FOOT_HEIGHT: f32 = look::others::FOOT.line + FREE_IN_BOX;

pub const PICTURE: Area = Area {
    x: look::SHEET.0 - look::PICTURE_WIDTH,
    y: 0.0,
    width: look::PICTURE_WIDTH,
    height: look::SHEET.1,
};

pub fn area(x: f32, y: f32, width: f32, height: f32) -> Area {
    Area {
        x,
        y,
        width,
        height,
    }
}

impl Layout {
    pub const ALL: [Layout; 8] = [
        Layout::First,
        Layout::Points,
        Layout::TwoColumns,
        Layout::ThreeColumns,
        Layout::Number,
        Layout::Table,
        Layout::Picture,
        Layout::Title,
    ];

    /// Counted from 1, as the parts of the file are.
    pub fn number(self) -> usize {
        self as usize + 1
    }

    /// In the list of the app.
    pub fn name(self) -> &'static str {
        match self {
            Layout::First => "First or last slide",
            Layout::Points => "Title and points",
            Layout::TwoColumns => "Two columns",
            Layout::ThreeColumns => "Three columns",
            Layout::Number => "One number",
            Layout::Table => "Table",
            Layout::Picture => "Text and picture",
            Layout::Title => "Only a title",
        }
    }

    /// The kind in the words of the format. Nothing for a layout that it does not know.
    pub fn kind(self) -> Option<&'static str> {
        match self {
            Layout::First => Some("title"),
            Layout::Points => Some("obj"),
            Layout::Title => Some("titleOnly"),
            _ => None,
        }
    }

    /// How wide the title is, and the foot below it.
    pub fn width(self) -> f32 {
        match self {
            Layout::Picture => look::WIDTH_BESIDE_PICTURE,
            _ => WIDTH,
        }
    }

    /// In the order in which they are read. For a title of two lines, and a slide that is filled by hand.
    pub fn places(self) -> Vec<Place> {
        let text = |role, kind, index, area| Place {
            content: Content::Text(role),
            kind,
            index,
            area,
        };
        if self == Layout::First {
            let title = area(look::EDGE, look::EDGE, look::TITLE_WIDTH, 190.0);
            let under = area(look::EDGE, 260.0, WIDTH, 60.0);
            return vec![
                text(Role::FirstTitle, Some("ctrTitle"), None, title),
                text(Role::FirstUnder, Some("subTitle"), Some(1), under),
            ];
        }
        let title = self.title();
        let under_y = title.bottom() + look::ABOVE_UNDER;
        let under = area(look::EDGE, under_y, WIDTH, look::TEXT.line + FREE_IN_BOX);
        let room = room_below(under.bottom());
        let mut places = vec![text(Role::Title, Some("title"), None, title)];
        if self != Layout::Picture {
            places.push(text(Role::Under, Some("body"), Some(UNDER), under));
        }
        match self {
            Layout::First | Layout::Title => {}
            Layout::Points => places.push(text(Role::Points, None, Some(1), points(room, false))),
            Layout::TwoColumns | Layout::ThreeColumns => {
                let many = if self == Layout::TwoColumns { 2 } else { 3 };
                let height = look::TEXT.line + FREE_IN_BOX;
                let top = room.y + height + AROUND_LINE;
                for nth in 0..many {
                    let (x, width) = column(nth, many);
                    let index = FIRST_FREE + 2 * nth as u32;
                    let head = area(x, room.y, width, height);
                    places.push(text(Role::ColumnHead, Some("body"), Some(index), head));
                    let below = area(x, top, width, room.bottom() - top);
                    places.push(text(Role::ColumnPoints, None, Some(index + 1), below));
                }
            }
            Layout::Number => {
                let number = area(look::EDGE, room.y, 306.0, room.height);
                let x = number.right() + look::BESIDE_NUMBER;
                let about = area(x, room.y, look::ABOUT_WIDTH, room.height);
                places.push(text(Role::Number, Some("body"), Some(FIRST_FREE), number));
                places.push(text(Role::About, Some("body"), Some(FIRST_FREE + 1), about));
            }
            Layout::Table => places.push(Place {
                content: Content::Table,
                kind: Some("tbl"),
                index: Some(FIRST_FREE),
                area: area(look::EDGE, room.y, WIDTH, room.height),
            }),
            Layout::Picture => {
                let room = room_below(title.bottom());
                let beside = area(look::EDGE, room.y, title.width, room.height);
                places.push(text(Role::Text, Some("body"), Some(1), beside));
                places.push(Place {
                    content: Content::Picture,
                    kind: Some("pic"),
                    index: Some(FIRST_FREE),
                    area: PICTURE,
                });
            }
        }
        places
    }

    /// The place for a text. `nth` counts those of the same role from 0.
    pub fn place(self, role: Role, nth: usize) -> Option<Place> {
        let places = self.places().into_iter();
        places
            .filter(|place| place.content == Content::Text(role))
            .nth(nth)
    }

    /// The box of a title of two lines.
    fn title(self) -> Area {
        let lines = if self == Layout::Picture { 3.0 } else { 2.0 };
        let height = lines * look::TITLE.line + FREE_IN_BOX;
        area(look::EDGE, look::EDGE, self.width(), height)
    }

    /// The first and the last slide have neither a name nor a number.
    pub fn has_foot(self) -> bool {
        self != Layout::First
    }

    /// At the bottom: the name of the presentation, and the number of the slide at the end.
    pub fn foot(self) -> [Area; 2] {
        let y = look::SHEET.1 - look::EDGE - FOOT_HEIGHT;
        let end = look::EDGE + self.width();
        let number = area(end - NUMBER_WIDTH, y, NUMBER_WIDTH, FOOT_HEIGHT);
        let width = self.width() - NUMBER_WIDTH - 10.0;
        [area(look::EDGE, y, width, FOOT_HEIGHT), number]
    }
}

const NUMBER_WIDTH: f32 = 40.0;
/// The line below the head of a column, with the room on both sides.
pub const AROUND_LINE: f32 = 2.0 * look::AROUND_HEAD_LINE + look::HEAD_LINE;

/// The box for points in this room. They begin further right than the title, or at the same place if they need the width.
pub fn points(room: Area, is_wide: bool) -> Area {
    let (x, width) = if is_wide {
        (look::EDGE, WIDTH)
    } else {
        let width = look::DASH_WIDTH + look::BEHIND_DASH + look::POINT_WIDTH;
        (look::EDGE + look::POINTS_BEGIN, width)
    };
    area(x, room.y, width, room.height)
}

/// Where a column begins, and how wide it is.
pub fn column(nth: usize, many: usize) -> (f32, f32) {
    let many = many.max(1) as f32;
    let width = (WIDTH - look::BETWEEN_COLUMNS * (many - 1.0)) / many;
    let x = look::EDGE + nth as f32 * (width + look::BETWEEN_COLUMNS);
    (x, width)
}

/// For what stands between something that ends there and the foot.
pub fn room_below(end: f32) -> Area {
    let top = end + look::AROUND_BLOCK;
    let height = (FOOT - look::AROUND_BLOCK - top).max(0.0);
    area(look::EDGE, top, WIDTH, height)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_place_is_on_the_sheet_and_has_an_index_of_its_own() {
        for layout in Layout::ALL {
            let places = layout.places();
            let mut indices: Vec<_> = places.iter().map(|it| it.index).collect();
            indices.extend([Some(DATE), Some(NAME), Some(SLIDE_NUMBER)]);
            let all = indices.len();
            indices.sort();
            indices.dedup();
            assert_eq!(indices.len(), all, "{layout:?}");
            let areas = places.iter().map(|it| it.area).chain(layout.foot());
            for area in areas {
                assert!(area.x >= 0.0 && area.y >= 0.0, "{layout:?} {area:?}");
                assert!(area.right() <= look::SHEET.0 && area.bottom() <= look::SHEET.1);
                assert!(area.width >= 40.0 && area.height >= 14.0, "{area:?}");
            }
            assert_eq!(Layout::ALL[layout.number() - 1], layout);
        }
    }

    #[test]
    fn no_place_covers_another_one() {
        for layout in Layout::ALL {
            let places = layout.places();
            let mut areas: Vec<Area> = places.iter().map(|it| it.area).collect();
            if layout.has_foot() {
                areas.extend(layout.foot());
            }
            for (nth, one) in areas.iter().enumerate() {
                for other in &areas[nth + 1..] {
                    let shared = one.shared_with(other);
                    assert!(shared.is_none(), "{layout:?}: {one:?} {other:?}");
                }
            }
        }
    }
}
