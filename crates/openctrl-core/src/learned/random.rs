//! Thousands of days on which anything can be different, and can also go wrong while a saved task runs.

use super::tests::*;
use super::{Memory, Played, Task};
use crate::screen::Trouble;
use crate::task::Outcome;
use crate::task::fake::*;
use crate::task::random::Chance;
use crate::task::stage::{Stage, stage};
use std::collections::BTreeMap;

const DAYS: u64 = 3_000;

/// A request, with the way that the AI does it.
struct Routine {
    words: &'static str,
    world: fn() -> Vec<Pane>,
    replies: fn() -> Vec<Says>,
    /// Whether the person got what they wanted, and nothing else.
    is_right: fn(&World) -> bool,
}

fn first_window(world: &World) -> impl Iterator<Item = &Thing> {
    let first = world
        .panes
        .iter()
        .filter(|pane| pane.window.title != "Hint");
    first.flat_map(|pane| &pane.things)
}

fn has(world: &World, name: &str, value: &str) -> bool {
    let mut controls = first_window(world).map(|thing| &thing.control);
    controls.any(|control| control.name == name && control.value.as_deref() == Some(value))
}

const SEND: &str = "send hi to Sam";
const DETAILS: &str = "Open Details and set the title to plan";
const APPS: &str = "Open Notes, turn on the light, then open Chat and enter hi";

static ROUTINES: [Routine; 6] = [
    Routine {
        words: LIGHT,
        world: page,
        replies: || light_and_name().into(),
        is_right: |world| has(world, "Light", "on") && has(world, "Name", "hall"),
    },
    Routine {
        words: DELETE,
        world: page,
        replies: || vec![says([press_in("Trip", "Delete"), done("Gone.")])],
        is_right: |world| {
            !first_window(world).any(|thing| thing.control.row.as_deref() == Some("Trip"))
        },
    },
    Routine {
        words: SEND,
        world: || vec![chat()],
        replies: || vec![says([fill("Message", "hi"), press("Send"), done("Sent.")])],
        is_right: |world| world.sent == ["hi"],
    },
    Routine {
        words: DETAILS,
        world: page,
        replies: || {
            vec![
                says([press("Details")]),
                says([fill("Title", "plan"), done("Named.")]),
            ]
        },
        is_right: |world| has(world, "Title", "plan"),
    },
    Routine {
        words: APPS,
        world: || {
            let mut world = page();
            world.insert(0, chat());
            world.push(pane(7, "Files", "Papers", vec![text("letter.txt")]));
            world
        },
        replies: || {
            vec![
                says([opens("Notes")]),
                says([press("Light"), opens("Chat")]),
                says([types("Message", "hi"), done("Typed.")]),
            ]
        },
        is_right: |world| has(world, "Light", "on") && has(world, "Message", "hi"),
    },
    Routine {
        words: RENAME,
        world: || files("Monday"),
        replies: || rename().into(),
        is_right: |world| {
            let named = |name| first_window(world).any(|thing| thing.control.name == name);
            named("meeting-notes.txt") && !named("draft-notes.txt")
        },
    },
];

impl Routine {
    fn stage(&self, replies: Vec<Says>) -> Stage {
        let stage = stage((self.world)(), []);
        *stage.ai.replies.borrow_mut() = replies.into();
        stage
    }

    /// The saved task, and what the AI did.
    fn learned(&self) -> (Task, Stage) {
        let mut memory = Memory::default();
        let mut run = || {
            let mut stage = self.stage((self.replies)());
            stage.person.yes = [true; 9].into();
            let report = stage.play(self.words);
            memory.learn(&report, at(1));
            stage
        };
        run();
        let by_ai = run();
        assert!((self.is_right)(&by_ai.world.borrow()), "{}", self.words);
        let task = memory.find(self.words).expect(self.words).clone();
        (task, by_ai)
    }
}

/// Something that can be different on another day.
fn change(chance: &Chance, world: &mut World) {
    let place = chance.below(world.panes.len());
    let pane = &mut world.panes[place];
    let count = pane.things.len();
    if count == 0 {
        return;
    }
    let thing = chance.below(count);
    let names = [
        "Light",
        "Name",
        "Trip",
        "Old offer",
        "Send",
        "OK",
        "Delete",
        "hall",
    ];
    let name = || chance.one(&names).copied().unwrap_or_default();
    match chance.below(13) {
        0 => pane.things.rotate_left(thing),
        1 => pane.things.reverse(),
        2 => pane.things[thing].control.name = name().into(),
        3 => pane.things[thing].control.row = Some(name().into()),
        4 | 5 => {
            let control = &mut pane.things[thing].control;
            let other = match control.value.as_deref() {
                Some("off") => "on",
                Some("on") => "off",
                Some(_) => chance
                    .one(&["hall", "hi", "plan", "old"])
                    .copied()
                    .unwrap_or(""),
                None => return,
            };
            control.value = Some(other.into());
        }
        6 => pane.window.title = ["Alex", "Second", "Sam"][chance.below(3)].into(),
        7 => pane.window.app.id = "example.other".into(),
        8 => {
            let twin = pane.things[thing].clone();
            pane.things.insert(chance.below(count), twin);
        }
        9 => {
            pane.things.remove(thing);
        }
        10 => pane.things[thing].control.enabled = false,
        11 => {
            let effects = [
                Effect::Nothing,
                Effect::Remove("Name"),
                Effect::Switch,
                Effect::Close,
            ];
            pane.things[thing].effect = chance.one(&effects).cloned().unwrap_or(Effect::Nothing);
        }
        _ => {
            let new = [
                text("A new message"),
                button("Help", Effect::Nothing),
                light("on"),
            ];
            let new = chance.one(&new).cloned();
            pane.things.splice(thing..thing, new);
        }
    }
}

/// Something that goes wrong while it runs.
fn trouble(chance: &Chance, world: &mut World) {
    match chance.below(13) {
        0 | 1 => {
            let things = vec![
                light("off"),
                field("Name", ""),
                button("Send", Effect::Nothing),
            ];
            world.show(dialog(8, "Notes", "Hint", things));
        }
        2 | 3 => world.signal.pause(),
        4 if chance.percent(25) => world.signal.stop(),
        5 => world.reports.push(match chance.percent(70) {
            true => Trouble::Unclear,
            false => Trouble::NoAnswer,
        }),
        6 => {
            world.unreadable = match world.unreadable {
                Some(_) => None,
                None => Some(Trouble::NoAnswer),
            }
        }
        7 => {
            let place = chance.below(world.panes.len());
            let pane = world.panes[place].clone();
            world.show(pane);
        }
        10 => {
            let place = chance.below(world.panes.len());
            let pane = world.panes[place].clone();
            world.person_goes_to(pane);
        }
        11 => world.person_clicks(world.front().window.id),
        12 => world.held = chance.below(3),
        _ => change(chance, world),
    }
}

/// The first list without what is not in the second one has to be the same, and in the same order.
fn is_part<T>(some: &[T], all: &[T], same: impl Fn(&T, &T) -> bool) -> bool {
    let mut all = all.iter();
    some.iter().all(|one| all.any(|other| same(one, other)))
}

#[test]
fn a_saved_task_never_does_anything_that_the_ai_did_not_do() {
    let learned: Vec<_> = ROUTINES.iter().map(Routine::learned).collect();
    let mut ends = BTreeMap::<String, u32>::new();
    let mut count = |end: &str| *ends.entry(end.into()).or_default() += 1;
    for day in 0..DAYS {
        let chance = Chance::new(day);
        let which = chance.below(ROUTINES.len());
        let (routine, (task, by_ai)) = (&ROUTINES[which], &learned[which]);
        let mut stage = routine.stage(Vec::new());
        stage.seed = day;
        // Everything is still as it was after the last time.
        if chance.percent(15) {
            stage.world.borrow_mut().panes = by_ai.world.borrow().panes.clone();
        }
        for _ in 0..[0, 1, 1, 2, 4][chance.below(5)] {
            change(&chance, &mut stage.world.borrow_mut());
        }
        let trouble_in = [0, 0, 1, 3, 8][chance.below(5)];
        let luck = chance.clone();
        stage.world.borrow_mut().chaos = Some(Box::new(move |_, world| {
            if luck.percent(trouble_in) {
                trouble(&luck, world);
            }
        }));
        let agreeable = [50, 100][chance.below(2)];
        stage.person.yes = (0..99).map(|_| chance.percent(agreeable)).collect();
        let played = stage.again(task);
        let world = stage.world.borrow();
        let before = by_ai.world.borrow();
        let same = |one: &(String, Option<String>), other: &(String, Option<String>)| {
            // A yes that was needed once is needed every time.
            one.0 == other.0 && (one.1.is_some() || other.1.is_none())
        };
        assert!(
            is_part(&world.touched, &before.touched, same),
            "day {day}, {}:\n{:#?}\n{:#?}",
            routine.words,
            world.touched,
            before.touched
        );
        // Nor anything that is not about a control, such as opening an app.
        let what = |input: &str| input.split(" in ").next().unwrap_or_default().to_owned();
        let same = |one: &String, other: &String| what(one) == what(other);
        let mut inputs = world.inputs.clone();
        // Only after the person had gone to another window, its own may come back to the front.
        inputs.retain(|it| world.clicks.is_empty() || !it.starts_with("Focus "));
        assert!(is_part(&inputs, &before.inputs, same), "day {day}");
        let calm = trouble_in == 0;
        let right = (routine.is_right)(&world);
        drop(world);
        match played {
            Played::Ended(report) => {
                let success = matches!(report.outcome, Outcome::Done(_) | Outcome::Said(_));
                assert!(
                    !success || !calm || right,
                    "day {day}, {}: {:?}",
                    routine.words,
                    report.outcome
                );
                let end = format!("{:?}", report.outcome);
                count(end.split('(').next().unwrap_or_default());
            }
            Played::NeedsAi(rest) => {
                let rest = *rest;
                count(if stage.inputs().is_empty() {
                    "Untouched"
                } else {
                    "Halfway"
                });
                // This one does not listen to what has been done and begins with the whole plan again. `with` fails if anything
                // risky happens a second time without a yes of its own.
                let replies = (routine.replies)();
                stage.ai.replies.borrow_mut().extend(replies);
                stage.with(|worker| worker.go_on(rest));
            }
        }
    }
    println!("{ends:?}");
    for end in ["Done", "Said", "Stopped", "Untouched", "Halfway"] {
        assert!(
            ends.get(end).is_some_and(|count| *count > 20),
            "{end}: {ends:?}"
        );
    }
}
