//! Only for trying. Asks what happens to a list that opens.

use super::super::input::Event;
use super::super::post::{pointer, post};
use super::*;

fn entries(look: &Look) -> String {
    let of = |name: &&str| {
        let it = look.controls.iter().find(|it| it.name == **name);
        it.map(|it| {
            let (x, y) = (it.place.x, it.place.y);
            format!("{name}={:?}@{x},{y}", it.value.as_deref().unwrap_or("-"))
        })
    };
    let all = ["Red", "Green", "Blue"];
    let all: Vec<_> = all.iter().filter_map(of).collect();
    all.join(" ")
}

fn opens(bench: &mut Bench) -> Settled {
    assert_eq!(bench.press(Role::PopUpButton, "Color"), Ok(None));
    bench.windows.settle(LONG)
}

fn chooses(bench: &mut Bench, what: &str) -> bool {
    let look = bench.look();
    let Some(blue) = look.controls.iter().find(|it| it.name == "Blue") else {
        println!("ASK {what}: no Blue");
        return false;
    };
    let since = Instant::now();
    let result = bench.run(&look, Action::Press(blue.id));
    println!(
        "ASK {what}: {result:?} in {:?}, pointer {:?}, {}",
        since.elapsed(),
        pointer(),
        entries(&look)
    );
    result.is_ok()
}

#[test]
#[ignore = "only for trying"]
fn ask_the_same_again_and_again() {
    let mut failed = 0;
    for round in 0..60 {
        let mut bench = Bench::new();
        let look = bench.look();
        let status = id(&look, Role::Text, "Waiting");
        assert_eq!(bench.run(&look, Action::RightClick(status)), Ok(None));
        bench.windows.settle(LONG);
        assert_eq!(bench.press(Role::MenuItem, "Forget it"), Ok(None));
        bench.expect("chosen Forget it");
        let settled = opens(&mut bench);
        failed += usize::from(!chooses(&mut bench, &format!("same {round} {settled:?}")));
    }
    println!("ASK RESULT same: {failed} of 60 failed");
}

/// Where the middle of each entry is, seen from the button that opens the list.
fn places() -> Vec<(f32, f32)> {
    let mut bench = Bench::new();
    opens(&mut bench);
    let look = bench.look();
    let color = control(&look, Role::PopUpButton, "Color").place;
    println!("ASK places: Color {color:?}, {}", entries(&look));
    let place = |name: &&str| {
        let it = look.controls.iter().find(|it| it.name == **name);
        let it = it.unwrap().place;
        let (x, y) = (it.x + it.width / 2.0, it.y + it.height / 2.0);
        (x - color.x, y - color.y)
    };
    ["Red", "Green", "Blue"].iter().map(place).collect()
}

fn points(bench: &mut Bench, away: (f32, f32)) {
    let look = bench.look();
    let color = control(&look, Role::PopUpButton, "Color").place;
    let scale = system::scale(bench.handle);
    let (x, y) = scale.pixel(color.x + away.0, color.y + away.1);
    post(&vec![Event::Move { x, y }]).unwrap();
    bench.windows.settle(LONG);
}

fn all_places() -> Vec<(&'static str, (f32, f32))> {
    let places = places();
    vec![
        ("away", (-60.0, 100.0)),
        ("over Red", places[0]),
        ("over Green", places[1]),
        ("over Blue", places[2]),
    ]
}

#[test]
#[ignore = "only for trying"]
fn ask_what_the_pointer_does_to_a_list_that_opens() {
    for (name, place) in all_places() {
        let mut failed = 0;
        for round in 0..40 {
            let mut bench = Bench::new();
            points(&mut bench, place);
            let settled = opens(&mut bench);
            failed += usize::from(!chooses(&mut bench, &format!("{name} {round} {settled:?}")));
        }
        println!("ASK RESULT {name}: {failed} of 40 failed");
    }
}

#[test]
#[ignore = "only for trying"]
fn ask_when_a_list_is_as_it_stays() {
    for (name, place) in all_places() {
        for round in 0..8 {
            let mut bench = Bench::new();
            points(&mut bench, place);
            assert_eq!(bench.press(Role::PopUpButton, "Color"), Ok(None));
            let since = Instant::now();
            let mut before = String::new();
            while since.elapsed() < Duration::from_millis(900) {
                let now = entries(&bench.look());
                if now != before {
                    println!("ASK when {name} {round}: after {:?} {now}", since.elapsed());
                    before = now;
                }
            }
        }
    }
}

fn seconds() -> u64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    now.unwrap().as_secs() % 60
}

/// Found before the clock in the taskbar goes on, and pressed after it.
#[test]
#[ignore = "only for trying"]
fn ask_over_the_turn_of_a_minute() {
    for round in 0..4 {
        let mut bench = Bench::new();
        opens(&mut bench);
        let look = bench.look();
        let blue = Action::Press(id(&look, Role::Row, "Blue"));
        let since = Instant::now();
        let target = bench.windows.find(&blue, &look).unwrap();
        println!(
            "ASK minute {round}: found in {:?}, around {:?}",
            since.elapsed(),
            target.around
        );
        std::thread::sleep(Duration::from_secs(64 - seconds()));
        let since = Instant::now();
        let result = bench
            .windows
            .act(approve(&blue, &target), &Signal::default());
        println!(
            "ASK RESULT minute {round}: {result:?} in {:?}",
            since.elapsed()
        );
    }
}

/// Whether other lists and menus hold something of other windows, too.
#[test]
#[ignore = "only for trying"]
fn ask_what_a_menu_holds() {
    let mut bench = Bench::new();
    let look = bench.look();
    let status = id(&look, Role::Text, "Waiting");
    assert_eq!(bench.run(&look, Action::RightClick(status)), Ok(None));
    bench.windows.settle(LONG);
    let look = bench.look();
    let forget = Action::Press(id(&look, Role::MenuItem, "Forget it"));
    let target = bench.windows.find(&forget, &look).unwrap();
    let names: Vec<_> = look
        .controls
        .iter()
        .map(|it| (it.role, it.name.clone()))
        .collect();
    println!("ASK menu: around {:?}, all {names:?}", target.around);
}
