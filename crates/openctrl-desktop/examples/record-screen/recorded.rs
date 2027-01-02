//! The window of openctrl, and the recording that must not have it in any picture.

use crate::used::Used;
use gpui::{
    ActivationPolicy, App, AppContext, Bounds, Context, IntoElement, Render, Styled, Window,
    WindowBounds, WindowKind, WindowOptions, div, px, rgb, size,
};
use openctrl_core::film::{Asker, Over, Phase, Record, What, With};
use openctrl_core::safety::Rules;
use openctrl_core::screen::Signal;
use openctrl_desktop::film::{Devices, Recorder};
use openctrl_desktop::video::{Picture, Reader};
use std::path::Path;
use std::time::{Duration, Instant};
use std::{env, fs, process, thread};

const MINUTE: Duration = Duration::from_secs(60);
/// So many points wide and high, as the sign of a recording.
const WINDOW: (f32, f32) = (420.0, 64.0);

/// All in one color.
struct Sign;

impl Render for Sign {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().bg(rgb(0xff_00_ff))
    }
}

pub fn beside_a_window(minutes: u32) {
    gpui_platform::application().run(move |cx: &mut App| {
        cx.set_activation_policy(ActivationPolicy::Accessory);
        let bounds = Bounds::centered(None, size(px(WINDOW.0), px(WINDOW.1)), cx);
        // In front of everything, and it takes the keyboard from nobody.
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: None,
            focus: false,
            kind: WindowKind::PopUp,
            ..WindowOptions::default()
        };
        let opened = cx.open_window(options, |_, cx| cx.new(|_| Sign));
        cx.spawn(async move |cx| {
            if opened.await.is_ok() {
                let recorded = cx.background_executor().spawn(async move {
                    let folder = env::temp_dir().join(format!("openctrl trial {}", process::id()));
                    let done = record(minutes, &folder);
                    let _ = fs::remove_dir_all(&folder); // there may be none
                    done
                });
                if let Err(why) = recorded.await {
                    println!("{why}");
                }
            }
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
}

fn record(minutes: u32, folder: &Path) -> Result<(), String> {
    let record = Record {
        with: With {
            my_voice: false,
            computer: true,
            camera: false,
            pointer: true,
        },
        wait: Duration::ZERO,
        ..Record::of(What::Screen)
    };
    let (devices, rules, signal) = (Devices::default(), Rules::default(), Signal::default());
    let recorder = Recorder::start(Asker::Person, &record, &devices, &rules, folder, &signal);
    let recorder = recorder.map_err(|it| it.to_string())?;
    while matches!(recorder.state().phase, Phase::GetsReady(_)) {
        thread::sleep(Duration::from_millis(5));
    }
    for minute in 1..=minutes {
        let (since, before) = (Instant::now(), Used::now());
        thread::sleep(MINUTE);
        let (Some(before), Some(now)) = (before, Used::now()) else {
            return Err("this computer does not say what a program takes".into());
        };
        let part = (now.all - before.all).as_secs_f32() / since.elapsed().as_secs_f32();
        let state = recorder.state();
        println!(
            "minute {minute}: {} MB of memory, {:.0} % of one processor, {} pictures left out, {:?}",
            now.memory / 1_000_000,
            part * 100.0,
            state.left_out,
            state.notes
        );
    }
    recorder.stop();
    match recorder.wait() {
        Over::Kept(folder, end) => {
            println!("it ended because of this: {end:?}");
            look(&folder.join("screen.mp4")).map_err(|it| it.to_string())
        }
        over => Err(format!("nothing was kept: {over:?}")),
    }
}

/// Counts the pictures in which the window can be seen.
fn look(file: &Path) -> Result<(), openctrl_desktop::video::Trouble> {
    let size = fs::metadata(file).map_or(0, |it| it.len()) / 1_000_000;
    let (mut all, mut with) = (0, 0);
    for picture in Reader::open(file)?.pictures_from(Duration::ZERO, None)? {
        all += 1;
        with += u32::from(has_it(&picture?));
    }
    println!("{size} MB with {all} pictures, and the window of openctrl is in {with} of them");
    Ok(())
}

/// A hundredth of what the window would fill is enough.
fn has_it(picture: &Picture) -> bool {
    let all = picture.pixels.as_chunks::<4>().0.iter();
    let is_it = |it: &&[u8; 4]| it[0] > 180 && it[1] < 90 && it[2] > 180;
    all.filter(is_it).count() as f32 > WINDOW.0 * WINDOW.1 / 100.0
}
