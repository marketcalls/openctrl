//! What becomes different in a presentation that is there already.

use super::slide::{Field, Slide};

/// Every number is the one that the slide had before the whole list, whatever the list has done until then. So nobody has to count
/// along.
#[derive(Clone, PartialEq)]
pub enum Change {
    /// Only these fields. All others stay as they are.
    Edit {
        slide: usize,
        with: Vec<Field>,
    },
    /// A new one behind this one. 0 is the place before the first.
    AddAfter {
        slide: usize,
        new: Slide,
    },
    Remove {
        slide: usize,
    },
    /// Behind this one. 0 is the place before the first.
    MoveAfter {
        slide: usize,
        to: usize,
    },
}

impl Change {
    /// Every text that it brings along.
    pub fn texts(&mut self) -> Vec<&mut String> {
        match self {
            Change::AddAfter { new, .. } => new.texts(),
            Change::Edit { with, .. } => with.iter_mut().flat_map(Field::texts).collect(),
            Change::Remove { .. } | Change::MoveAfter { .. } => Vec::new(),
        }
    }
}

/// A place in the list, while it changes.
struct Place {
    /// The number that its slide had before. Nothing for a new one.
    was: Option<usize>,
    /// Nothing if it was taken out. Its place stays until the end, so that another one can still go there.
    slide: Option<Slide>,
    /// The number behind which this list of changes has put it. What is put there later comes behind it.
    behind: Option<usize>,
}

struct Places {
    places: Vec<Place>,
    /// How many slides there were before.
    many: usize,
}

/// One after the other, all of them or none. An error says for the AI what it can do instead.
pub(super) fn apply(slides: &[Slide], changes: &[Change]) -> Result<Vec<Slide>, String> {
    let mut places = Places::of(slides);
    for change in changes {
        places.make(change)?;
    }
    for change in changes {
        // At the end, because one change may make the room that another one needs.
        if let Change::Edit { slide, .. } = change
            && let Some(Place {
                slide: Some(it), ..
            }) = places.get(*slide)
        {
            it.goes_together()
                .map_err(|why| format!("Slide {slide}: {why}"))?;
        }
    }
    let slides = places.places.into_iter().filter_map(|it| it.slide);
    Ok(slides.collect())
}

impl Places {
    fn of(slides: &[Slide]) -> Places {
        let begin = Place {
            was: Some(0),
            slide: None,
            behind: None,
        };
        let others = (1..).zip(slides).map(|(number, slide)| Place {
            was: Some(number),
            slide: Some(slide.clone()),
            behind: None,
        });
        Places {
            places: [begin].into_iter().chain(others).collect(),
            many: slides.len(),
        }
    }

    fn make(&mut self, change: &Change) -> Result<(), String> {
        match change {
            Change::Edit { slide, with } => {
                let at = self.there(*slide)?;
                let it = self.places[at].slide.take().unwrap_or_default();
                self.places[at].slide = Some(it.with(with.iter().cloned()));
            }
            Change::Remove { slide } => {
                let at = self.there(*slide)?;
                self.places[at].slide = None;
            }
            Change::AddAfter { slide, new } => {
                let new = Place {
                    was: None,
                    slide: Some(new.clone()),
                    behind: Some(*slide),
                };
                self.put(new, *slide)?;
            }
            Change::MoveAfter { slide, to } => {
                let at = self.there(*slide)?;
                self.place_of(*to)?;
                if slide == to {
                    return Ok(());
                }
                let moved = self.places.remove(at);
                // Only this one goes. What was put behind it takes its place.
                let hung = self.places.iter_mut();
                for other in hung.filter(|it| it.behind == Some(*slide)) {
                    other.behind = moved.behind;
                }
                let behind = Some(*to);
                self.put(Place { behind, ..moved }, *to)?;
            }
        }
        Ok(())
    }

    /// Right behind this number, and behind everything that the list has put there before.
    fn put(&mut self, place: Place, number: usize) -> Result<(), String> {
        let at = self.place_of(number)?;
        let behind = self.places[at + 1..].iter();
        let hung = behind.take_while(|it| self.hangs_on(it, number)).count();
        self.places.insert(at + 1 + hung, place);
        Ok(())
    }

    /// Whether it was put behind this number, or behind something that was.
    fn hangs_on(&self, place: &Place, number: usize) -> bool {
        let mut behind = place.behind;
        // There is no circle: whatever moves leaves everything that was behind it.
        while let Some(it) = behind {
            if it == number {
                return true;
            }
            behind = self.get(it).and_then(|it| it.behind);
        }
        false
    }

    fn get(&self, number: usize) -> Option<&Place> {
        self.places.iter().find(|it| it.was == Some(number))
    }

    /// Where something can be put behind, also if that slide was taken out.
    fn place_of(&self, number: usize) -> Result<usize, String> {
        let found = self.places.iter().position(|it| it.was == Some(number));
        found.ok_or_else(|| {
            let are = if self.many == 1 { "is" } else { "are" };
            format!("Slide {number} does not exist, there {are} {}.", self.many)
        })
    }

    /// Where a slide is that something can be done with.
    fn there(&self, number: usize) -> Result<usize, String> {
        let at = self.place_of(number)?;
        match (number, &self.places[at].slide) {
            (0, _) => Err("There is no slide 0. The first one has the number 1.".into()),
            (_, None) => Err(format!(
                "Slide {number} was taken out earlier in this step, so nothing more can be done with it."
            )),
            (_, Some(_)) => Ok(at),
        }
    }
}
