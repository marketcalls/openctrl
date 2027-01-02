//! One mark: where it is, and its pixels.

pub mod bubbles;
mod covers;
mod forms;
mod hand;
mod lines;
mod magnify;
mod steps;
mod symbols;
#[cfg(test)]
mod tests;

use crate::draw::fit;
use crate::draw::layer::{Fall, Layer, Region, Way};
use crate::draw::letters::Letters;
use crate::draw::part::{self, Part};
use crate::draw::trace::around;
use crate::mark::{Kind, Mark, Style};
use bubbles::Talk;
pub use covers::washed;
use lines::Course;
use magnify::Lens;
use openctrl_core::editor::{Area, Color, Cover, Point, Symbol};
use std::collections::HashMap;
use std::sync::Arc;
use tiny_skia::{Pixmap, Transform};

/// On what a mark is drawn.
#[derive(Clone, Copy)]
pub struct Paper<'a> {
    /// How many pixels of the output a pixel of the picture gets.
    pub zoom: f32,
    /// How many pixels of the picture a point has.
    pub scale: f32,
    pub letters: &'a Letters,
    /// The symbols of the person, by their names.
    pub own: &'a HashMap<String, Arc<Pixmap>>,
    /// Which pixels of the output there are. Nothing is drawn outside.
    pub limit: Region,
}

/// What lies below a mark. Only what may be seen: whatever is hidden anywhere in the picture is hidden here, too, also by a cover
/// that comes later. So neither a magnifier nor a blur can bring it back.
pub trait Below {
    /// Pixels of the output at this zoom. Nothing if there are none.
    fn seen(&self, region: Region, zoom: f32) -> Option<Pixmap>;
}

/// Where a mark is, in pixels of the picture, before it is turned, and without its edge and its shadow. It is turned around the
/// middle of this. Nothing if it is at no place.
pub fn area(mark: &Mark, scale: f32, letters: &Letters) -> Option<Area> {
    let style = &mark.style;
    let scale = part::sound_scale(scale);
    match &mark.kind {
        Kind::Arrow { from, to, bend } | Kind::Line { from, to, bend } => {
            let course = Course::new(*from, *to, *bend, style.curved)?;
            around_all(&course.points())
        }
        Kind::Pen(points) => around_all(points),
        Kind::Marker(strokes) => {
            let strokes = strokes.iter().filter_map(|stroke| around_all(stroke));
            strokes.reduce(|all, one| all.with(&one))
        }
        Kind::Shape(area) | Kind::Symbol(area) | Kind::Piece { area, .. } => {
            part::sound_area(*area)
        }
        Kind::Text { at, width } => {
            let at = part::sound_point(*at)?;
            let (width, height) = letters.size(style, scale, *width);
            Some(Area {
                x: at.x,
                y: at.y,
                width,
                height,
            })
        }
        Kind::Bubble { area, tip } => {
            let (area, tip) = (part::sound_area(*area)?, part::sound_point(*tip)?);
            Some(Talk::new(area, tip, style, scale, letters).body)
        }
        Kind::Step(middle) => {
            let size = part::size(style.size, 4.0, 2000.0) * scale;
            Some(around(part::sound_point(*middle)?, size / 2.0))
        }
        Kind::Magnify { at, .. } => part::sound_area(*at),
        Kind::Hide(areas) => around_areas(areas.iter()),
        Kind::Simplify { words, pictures } => around_areas(words.iter().chain(pictures)),
    }
}

fn around_all(points: &[Point]) -> Option<Area> {
    let points = points.iter().filter_map(|point| part::sound_point(*point));
    let areas = points.map(|point| around(point, 0.0));
    areas.reduce(|all, one| all.with(&one))
}

fn around_areas<'a>(areas: impl Iterator<Item = &'a Area>) -> Option<Area> {
    let areas = areas.filter_map(|area| part::sound_area(*area));
    areas.reduce(|all, one| all.with(&one))
}

/// From a place of the picture to where the turned mark has it.
fn turned(mark: &Mark, paper: &Paper) -> Transform {
    let angle = mark.turned % 360.0;
    if !angle.is_finite() || angle == 0.0 {
        return Transform::identity();
    }
    area(mark, paper.scale, paper.letters).map_or(Transform::identity(), |area| {
        let middle = area.center();
        Transform::from_rotate_at(angle, middle.x, middle.y)
    })
}

/// Which pixels a cover can touch, without its shadow.
pub fn reach(mark: &Mark, paper: &Paper) -> Region {
    let place = turned(mark, paper).post_scale(paper.zoom, paper.zoom);
    area(mark, paper.scale, paper.letters).map_or(Region::default(), |area| {
        Region::touched(part::moved(area, place))
            .grown(fit::around(paper.zoom))
            .shared(&paper.limit)
    })
}

/// Whether it makes something in the picture impossible to see.
pub fn covers(mark: &Mark) -> bool {
    matches!(mark.kind, Kind::Hide(_) | Kind::Simplify { .. })
}

/// Whether nothing of what lies below it may be left at all.
pub fn blacks_out(mark: &Mark) -> bool {
    matches!(mark.kind, Kind::Hide(_)) && mark.style.cover == Cover::BlackOut
}

/// Which pixels of the output decide how this mark looks. When they change, it has to be drawn again.
pub fn looks_at(mark: &Mark, paper: &Paper) -> Option<Region> {
    let zoomed = |area: Area, place: Transform| {
        Region::around(part::moved(area, place.post_scale(paper.zoom, paper.zoom)))
    };
    let point = paper.scale * paper.zoom;
    let region = match &mark.kind {
        Kind::Magnify { from, at } => {
            let lens = Lens::new(*from, *at, &mark.style)?;
            zoomed(lens.from, Transform::identity()).grown(fit::around(paper.zoom))
        }
        Kind::Marker(_) => {
            let wide = part::size(mark.style.width, 1.0, 500.0) * point;
            let all = area(mark, paper.scale, paper.letters)?;
            zoomed(all, turned(mark, paper)).grown(wide as i32 + 2)
        }
        Kind::Hide(_) if blacks_out(mark) => return None,
        Kind::Hide(_) | Kind::Simplify { .. } => {
            let soft = covers::blur(mark.style.strength) * point * 3.0;
            reach(mark, paper).grown(soft as i32 + 2)
        }
        _ => return None,
    };
    Some(region.shared(&paper.limit))
}

/// The pixels of a mark, from below to above.
pub fn layers(mark: &Mark, paper: &Paper, below: &dyn Below) -> Vec<Layer> {
    let style = &mark.style;
    let turned = turned(mark, paper);
    let place = turned.post_scale(paper.zoom, paper.zoom);
    let fall = style.shadow.as_ref();
    let fall = fall.map(|shadow| Fall::of(shadow, paper.scale * paper.zoom));
    match &mark.kind {
        Kind::Hide(areas) => {
            let covers = covers::hide(areas, style, turned, paper, below);
            with_shadows(covers, fall.as_ref(), paper.limit)
        }
        Kind::Simplify { words, pictures } => {
            let covers = covers::simplify((words, pictures), style, turned, paper, below);
            with_shadows(covers, fall.as_ref(), paper.limit)
        }
        Kind::Marker(strokes) => {
            let parts = hand::marker(strokes, style, paper.scale);
            let Some(mut ink) = Layer::of(&parts, place, paper.limit) else {
                return Vec::new();
            };
            ink.way = ink_way(&ink, paper, below);
            let shadow = fall.and_then(|fall| ink.shadow(&fall, paper.limit));
            // Light letters on a dark page would be lost in much light.
            let most = if ink.way == Way::Lighter { 0.45 } else { 1.0 };
            let cover = (1.0 - part::share(style.see_through)).min(most);
            shadow
                .into_iter()
                .chain([ink])
                .map(|layer| layer.faded(cover))
                .collect()
        }
        _ => {
            let parts = parts(mark, turned, paper, below);
            let limit = paper.limit;
            Layer::whole(&parts, place, fall.as_ref(), style.see_through, limit)
                .into_iter()
                .collect()
        }
    }
}

/// Covers stay as they are, also if the person made them see-through: then they would not hide any more.
fn with_shadows(covers: Vec<Layer>, fall: Option<&Fall>, limit: Region) -> Vec<Layer> {
    let shadows = fall.into_iter().flat_map(|fall| {
        let covers = covers.iter();
        covers.filter_map(|cover| cover.shadow(fall, limit))
    });
    let mut layers: Vec<Layer> = shadows.collect();
    layers.extend(covers);
    layers
}

/// A marker darkens light paper like ink. On a dark page that would not be seen, so there it makes lighter.
fn ink_way(ink: &Layer, paper: &Paper, below: &dyn Below) -> Way {
    let Some(seen) = below.seen(ink.region, paper.zoom) else {
        return Way::Darker;
    };
    // Every seventh pixel is enough to know whether a page is dark.
    let pairs = seen.pixels().iter().zip(ink.pixels.pixels()).step_by(7);
    let (mut light, mut count) = (0.0, 0.0);
    for (pixel, _) in pairs.filter(|(pixel, ink)| ink.alpha() > 0 && pixel.alpha() > 0) {
        light += part::light(Color(pixel.red(), pixel.green(), pixel.blue()));
        count += 1.0;
    }
    if count > 0.0 && light / count < 0.35 {
        Way::Lighter
    } else {
        Way::Darker
    }
}

fn parts(mark: &Mark, turned: Transform, paper: &Paper, below: &dyn Below) -> Vec<Part> {
    let (style, scale, letters) = (&mark.style, paper.scale, paper.letters);
    let parts = match &mark.kind {
        Kind::Arrow { from, to, bend } | Kind::Line { from, to, bend } => {
            let course = Course::new(*from, *to, *bend, style.curved);
            course.map(|course| lines::parts(&course, style, scale))
        }
        Kind::Pen(points) => Some(hand::pen(points, style, scale)),
        Kind::Shape(area) => part::sound_area(*area).map(|area| forms::parts(area, style, scale)),
        Kind::Symbol(area) => part::sound_area(*area).map(|area| symbol(area, style, paper)),
        Kind::Text { at, width } => part::sound_point(*at).map(|at| {
            let words = letters.set(&style.words, style, width.map(|width| width / scale));
            text(&words, at, style, scale)
        }),
        Kind::Bubble { area, tip } => {
            part::sound_area(*area)
                .zip(part::sound_point(*tip))
                .map(|(area, tip)| {
                    let talk = Talk::new(area, tip, style, scale, letters);
                    // A turned bubble still points to its place.
                    let tip = part::at(turned.invert().unwrap_or_default(), tip);
                    talk.parts(tip, scale, style.edge)
                })
        }
        Kind::Step(middle) => {
            part::sound_point(*middle).map(|middle| steps::parts(middle, style, scale, letters))
        }
        Kind::Magnify { from, at } => {
            Lens::new(*from, *at, style).map(|lens| lens.parts(style, turned, paper, below))
        }
        Kind::Piece { pixels, area, .. } => part::sound_area(*area).map(|area| {
            vec![Part::Picture {
                pixels: pixels.clone(),
                area,
                inside: None,
            }]
        }),
        // Those are no parts that lie over the picture, but change it.
        Kind::Marker(_) | Kind::Hide(_) | Kind::Simplify { .. } => None,
    };
    parts.unwrap_or_default()
}

/// Words with their edge, and with a plate behind them if the person wants one.
fn text(words: &super::letters::Words, at: Point, style: &Style, scale: f32) -> Vec<Part> {
    let place = Transform::from_row(scale, 0.0, 0.0, scale, at.x, at.y);
    let plate = style
        .inside
        .filter(|_| words.width > 0.0)
        .and_then(|color| {
            let more = part::size(style.size, 1.0, 400.0) * 0.3 * scale;
            let area = Area {
                x: at.x - more,
                y: at.y - more / 3.0,
                width: words.width * scale + 2.0 * more,
                height: words.height * scale + more / 1.5,
            };
            let path = super::trace::round_box(area, more * 0.7)?;
            Some(Part::fill(path, color))
        });
    plate
        .into_iter()
        .chain(words.parts(style, place, scale))
        .collect()
}

fn symbol(area: Area, style: &Style, paper: &Paper) -> Vec<Part> {
    if let Symbol::Own(name) = &style.symbol
        && let Some(pixels) = paper.own.get(name)
    {
        let (width, height) = (pixels.width() as f32, pixels.height() as f32);
        let size = (area.width / width).min(area.height / height);
        let middle = area.center();
        return vec![Part::Picture {
            pixels: pixels.clone(),
            area: Area {
                x: middle.x - width * size / 2.0,
                y: middle.y - height * size / 2.0,
                width: width * size,
                height: height * size,
            },
            inside: None,
        }];
    }
    let edge = style.edge.map(|color| symbols::Edge {
        color,
        width: part::size(style.edge_width, 0.0, 200.0) * paper.scale,
    });
    symbols::parts(&style.symbol, area, style.color, edge)
}

/// A symbol alone, as large as its picture.
pub fn icon(symbol: &Symbol, size: u32, color: Color) -> Pixmap {
    let size = size.clamp(1, 4096);
    let limit = Region::new(size, size);
    let parts = symbols::parts(symbol, limit.area(1.0), color, None);
    let mut picture = Pixmap::new(size, size).expect("every size from 1 to 4096 has pixels");
    if let Some(layer) = Layer::of(&parts, Transform::identity(), limit) {
        layer.onto(&mut picture, limit, limit);
    }
    picture
}
