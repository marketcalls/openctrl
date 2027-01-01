//! The window, and what is counted while the video plays in it.

use crate::used::Used;
use gpui::{
    ActivationPolicy, App, AppContext, AsyncApp, Bounds, Context, IntoElement, Render, RenderImage,
    Styled, WeakEntity, Window, WindowBounds, WindowKind, WindowOptions, canvas, px, size,
};
use openctrl_desktop::video::{Picture, Show};
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

const WINDOW: (f32, f32) = (1_440.0, 900.0);
/// When the memory is looked at the first time.
const EARLY: Duration = Duration::from_secs(10);
/// The window never stays longer than the video and this.
const SPARE: Duration = Duration::from_secs(4);

/// What is on the screen.
enum Seen {
    Nothing,
    Image(Arc<RenderImage>),
    #[cfg(target_os = "macos")]
    Surface(crate::surfaces::Buffer),
}

/// Where the pictures come from.
enum Source {
    Nothing,
    Show(Box<Show>),
    #[cfg(target_os = "macos")]
    Surfaces(crate::surfaces::Surfaces),
}

struct Trial {
    source: Source,
    seen: Seen,
    counts: Counts,
}

#[derive(Default)]
struct Counts {
    began: Option<(Instant, Used)>,
    early: Option<Used>,
    shown: u32,
    painted: u32,
    /// Since the last one was painted.
    is_new: bool,
    /// To turn a picture into what the window needs, and to paint that.
    preparing: Vec<Duration>,
    painting: Vec<Duration>,
    /// How long after its time a picture was taken.
    late: Vec<Duration>,
    due: Duration,
}

pub fn show(file: &Path, as_surfaces: bool) {
    let file = file.to_owned();
    gpui_platform::application().run(move |cx: &mut App| {
        cx.set_activation_policy(ActivationPolicy::Accessory);
        let source = match open(&file, as_surfaces) {
            Ok(source) => source,
            Err(trouble) => {
                println!("{trouble}");
                let _ = fs::remove_file(&file); // the system cleans up this folder, too
                return cx.quit();
            }
        };
        let bounds = Bounds::centered(None, size(px(WINDOW.0), px(WINDOW.1)), cx);
        // It takes neither the keyboard nor the place of the app that is used, and it is always in front, because a window that is
        // covered is not drawn.
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: None,
            focus: false,
            kind: WindowKind::PopUp,
            // Otherwise a window that is not the active one is drawn 30 times a second at most, which leaves out pictures.
            inactive_frame_interval: None,
            ..WindowOptions::default()
        };
        let opened = cx.open_window(options, |_, cx| {
            cx.new(|_| Trial {
                source,
                seen: Seen::Nothing,
                counts: Counts::default(),
            })
        });
        cx.spawn(async move |cx| {
            if let Ok(window) = opened.await
                && let Ok(trial) = window.update(cx, |_, _, cx| cx.weak_entity())
            {
                play(&trial, window, cx).await;
            }
            let _ = fs::remove_file(&file); // as above
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
}

fn open(file: &Path, as_surfaces: bool) -> Result<Source, String> {
    #[cfg(target_os = "macos")]
    if as_surfaces {
        return Ok(Source::Surfaces(crate::surfaces::Surfaces::open(file)?));
    }
    if as_surfaces {
        return Err("Only a Mac has surfaces.".into());
    }
    let show = Show::open_silently(file).map_err(|trouble| trouble.to_string())?;
    Ok(Source::Show(Box::new(show)))
}

async fn play(trial: &WeakEntity<Trial>, window: gpui::WindowHandle<Trial>, cx: &mut AsyncApp) {
    let wait = |cx: &AsyncApp, time| cx.background_executor().timer(time);
    // The first picture, and everything that is only done once.
    wait(cx, Duration::from_millis(1_500)).await;
    let Ok(length) = window.update(cx, |trial, _, _| trial.begin()) else {
        return;
    };
    let latest = Instant::now() + length + SPARE;
    while Instant::now() < latest {
        let next = window.update(cx, |trial, window, cx| trial.tick(window, cx));
        let Ok(Some(next)) = next else {
            break;
        };
        wait(cx, next).await;
    }
    let _ = trial.update(cx, |trial, _| {
        trial.say();
        // Windows does not delete a file that is still open.
        if let Source::Show(show) = std::mem::replace(&mut trial.source, Source::Nothing) {
            show.close();
        }
    });
}

impl Trial {
    fn begin(&mut self) -> Duration {
        self.counts.began = Used::now().map(|used| (Instant::now(), used));
        match &mut self.source {
            Source::Nothing => Duration::ZERO,
            Source::Show(show) => {
                show.play();
                show.length()
            }
            #[cfg(target_os = "macos")]
            Source::Surfaces(surfaces) => surfaces.play(),
        }
    }

    /// Takes the picture that is due. Says when to come again, or nothing at the end.
    fn tick(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<Duration> {
        let began = Instant::now();
        let (new, next, due) = match &mut self.source {
            Source::Nothing => return None,
            Source::Show(show) => {
                let time = show.time();
                let new = show.picture().map(|it| (it.time, Seen::Image(image(it))));
                let is_over = !show.plays() && new.is_none();
                let next = (!is_over).then(|| show.until_next().unwrap_or_default());
                (new, next, time)
            }
            #[cfg(target_os = "macos")]
            Source::Surfaces(surfaces) => {
                let new = surfaces.due().map(|it| (it.0, Seen::Surface(it.1)));
                (new, surfaces.until_next(), surfaces.time())
            }
        };
        if let Some((time, new)) = new {
            if let Seen::Image(old) = std::mem::replace(&mut self.seen, new) {
                let _ = window.drop_image(old); // it is only asked for
            }
            let counts = &mut self.counts;
            counts.preparing.push(began.elapsed());
            counts.due = due.saturating_sub(time);
            counts.shown += 1;
            counts.is_new = true;
            cx.notify();
        }
        let is_early = |it: &(Instant, Used)| it.0.elapsed() >= EARLY;
        if self.counts.early.is_none() && self.counts.began.as_ref().is_some_and(is_early) {
            self.counts.early = Used::now();
        }
        next.map(|it| it.max(Duration::from_millis(1)))
    }

    fn say(&self) {
        let counts = &self.counts;
        let (Some((began, before)), Some(now)) = (&counts.began, Used::now()) else {
            return println!("This computer does not say what was used.");
        };
        let took = began.elapsed().as_secs_f64();
        let missed = match &self.source {
            Source::Nothing => 0,
            Source::Show(show) => show.missed(),
            #[cfg(target_os = "macos")]
            Source::Surfaces(surfaces) => surfaces.missed(),
        };
        println!(
            "{took:.1} s: {} pictures, {} painted, {missed} missed",
            counts.shown, counts.painted
        );
        let share = |now: Duration, before: Duration| (now - before).as_secs_f64() / took * 100.0;
        let here = now.here - before.here;
        println!(
            "{:.1} % of a core, {:.1} % on the UI thread, which is {:.2} ms for each picture",
            share(now.all, before.all),
            share(now.here, before.here),
            here.as_secs_f64() * 1_000.0 / f64::from(counts.shown.max(1)),
        );
        let megabytes = |used: &Used| used.memory as f64 / 1e6;
        println!(
            "memory: {:.0} MB before, {:.0} MB after 10 s, {:.0} MB at the end",
            megabytes(before),
            counts.early.as_ref().map_or(f64::NAN, megabytes),
            megabytes(&now)
        );
        for (name, times) in [
            ("preparing", &counts.preparing),
            ("painting", &counts.painting),
            ("taken after it was due", &counts.late),
        ] {
            println!("{name}: {}", spread(times));
        }
    }
}

/// The middle, and how bad it gets.
fn spread(times: &[Duration]) -> String {
    let mut times = times.to_vec();
    times.sort_unstable();
    let at = |part: usize| times.get(times.len() * part / 100).or(times.last());
    let at = |part| at(part).map_or(f64::NAN, |it| it.as_secs_f64() * 1_000.0);
    format!(
        "{:.2} ms, 99 of 100 within {:.2} ms, {:.2} ms at most",
        at(50),
        at(99),
        at(100)
    )
}

/// The bytes stay where they are.
fn image(picture: Picture) -> Arc<RenderImage> {
    let pixels = image::RgbaImage::from_raw(picture.width, picture.height, picture.pixels);
    let frame = image::Frame::new(pixels.unwrap_or_default());
    Arc::new(RenderImage::new(vec![frame]))
}

impl Render for Trial {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let trial = cx.entity();
        canvas(
            |_, _, _| {},
            move |bounds, (), window, cx| {
                trial.update(cx, |trial, _| {
                    let began = Instant::now();
                    match &trial.seen {
                        Seen::Nothing => return,
                        Seen::Image(image) => {
                            let corners = gpui::Corners::default();
                            let _ = window.paint_image(
                                bounds,
                                bounds,
                                corners,
                                image.clone(),
                                0,
                                false,
                            );
                        }
                        #[cfg(target_os = "macos")]
                        Seen::Surface(buffer) => window.paint_surface(bounds, buffer.0.clone()),
                    }
                    let counts = &mut trial.counts;
                    if std::mem::take(&mut counts.is_new) {
                        counts.painted += 1;
                        counts.painting.push(began.elapsed());
                        counts.late.push(counts.due);
                    }
                });
            },
        )
        .size_full()
    }
}
