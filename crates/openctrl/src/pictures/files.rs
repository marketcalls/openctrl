//! Picture files of the person, and what a new one is called.

use super::desk::Desk;
use jiff::Timestamp;
use jiff::tz::TimeZone;
use openctrl_core::album::Time;
use openctrl_core::editor::Area;
use openctrl_core::private_file::is_held;
use openctrl_core::screen::Place;
use openctrl_core::taking::{Taken, recognize};
use openctrl_picture::{About, Neighbor, Pixmap, Sheet, file};
use openctrl_ui::Finished;
use std::fs::{self, File};
use std::io::{self, ErrorKind, Read};
use std::path::Path;
use std::time::SystemTime;

/// In bytes. No picture that fits into the editor needs more.
const LARGEST: u64 = 200_000_000;
/// In pixels. Finding the words in a larger one takes longer than anybody waits.
const READS_AT_MOST: usize = 40_000_000;

/// The picture in a file that can be anything, and how many pixels a point has in it.
pub fn picture(file: &Path) -> Result<(Pixmap, f32), String> {
    let bytes = read(file)?;
    let picture = file::read(&bytes).ok_or(
        "I can only open PNG and JPEG files. This one is something else, or it is damaged or too large.\nSay the name of another one.",
    )?;
    Ok((picture, file::scale(&bytes)))
}

fn read(file: &Path) -> Result<Vec<u8>, String> {
    let about = fs::metadata(file).map_err(|why| in_words(&why))?;
    if about.is_dir() {
        return Err("This is a folder and no picture.\nSay the name of a picture in it.".into());
    }
    if !about.is_file() || about.len() > LARGEST {
        return Err("This file is too large for the editor.\nSay the name of another one.".into());
    }
    let mut bytes = Vec::new();
    let read = File::open(file).and_then(|it| it.take(LARGEST).read_to_end(&mut bytes));
    read.map_err(|why| in_words(&why))?;
    Ok(bytes)
}

fn in_words(why: &io::Error) -> String {
    match why.kind() {
        ErrorKind::NotFound | ErrorKind::NotADirectory => {
            "This file is not there. Somebody moved or deleted it.\nSay the name of another one."
        }
        _ if is_held(why) => {
            "Windows does not let me read this file. Another app may have it open.\nClose it there, and say it again."
        }
        ErrorKind::PermissionDenied => {
            "I may not read this file.\nAllow openctrl to use its folder in the privacy settings of the system, and say it again."
        }
        _ => "I could not read this file. Say it again in a moment.",
    }
    .into()
}

/// For the editor, with the words that the system recognizes in it. Without them it is still a good picture. `about` says where it
/// comes from.
pub fn sheet(picture: &Pixmap, scale: f32, about: &About, desk: &dyn Desk) -> Option<Sheet> {
    Sheet::of(&with_words(picture, scale, about, desk))
}

/// The same as if it had been taken just now.
pub fn with_words(picture: &Pixmap, scale: f32, about: &About, desk: &dyn Desk) -> Taken {
    let mut taken = taken(picture, scale, about);
    let _ = read_words(&mut taken, desk);
    taken
}

/// To put it beside another one. Here it counts whether anybody could read it.
pub fn neighbor(finished: &Finished, desk: &dyn Desk) -> Neighbor {
    let Finished {
        picture,
        scale,
        about,
        hidden,
    } = finished;
    let mut taken = taken(picture, *scale, about);
    taken.secrets = hidden.iter().map(|it| in_points(it, *scale)).collect();
    let is_read = read_words(&mut taken, desk);
    let sheet = is_read.and_then(|()| Sheet::of(&taken));
    Neighbor {
        picture: picture.clone(),
        scale: *scale,
        things: sheet.map(|sheet| sheet.things),
    }
}

fn in_points(area: &Area, scale: f32) -> Place {
    Place {
        x: area.x / scale,
        y: area.y / scale,
        width: area.width / scale,
        height: area.height / scale,
    }
}

fn read_words(taken: &mut Taken, desk: &dyn Desk) -> Option<()> {
    let pixels = taken.width as usize * taken.height as usize;
    let is_small = pixels <= READS_AT_MOST;
    taken.unread = (!is_small).then(|| "It is too large for that.".into());
    is_small.then(|| recognize(taken, &mut |part| desk.words(part)).ok())?
}

fn taken(picture: &Pixmap, scale: f32, about: &About) -> Taken {
    let (width, height) = (picture.width(), picture.height());
    let colors = picture.pixels().iter().flat_map(|pixel| {
        let color = pixel.demultiply();
        [color.red(), color.green(), color.blue(), color.alpha()]
    });
    Taken {
        width,
        height,
        rgba: colors.collect(),
        scale,
        place: Place {
            x: 0.0,
            y: 0.0,
            width: width as f32 / scale,
            height: height as f32 / scale,
        },
        seen: Vec::new(),
        app: about.app.clone(),
        title: about.title.clone(),
        time: about.taken,
        incomplete: None,
        unread: None,
        secrets: Vec::new(),
    }
}

/// One that is not in the library is called as its file, and is as old.
pub fn about(file: &Path, now: Time) -> About {
    let written = fs::metadata(file).and_then(|about| about.modified()).ok();
    About {
        app: String::new(),
        title: file
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into(),
        taken: written.and_then(by_the_clock).unwrap_or(now),
        unread: None,
    }
}

fn by_the_clock(time: SystemTime) -> Option<Time> {
    let time = Timestamp::try_from(time).ok()?.to_zoned(TimeZone::system());
    let day = [time.year().into(), time.month().into(), time.day().into()];
    let hour = [
        time.hour().into(),
        time.minute().into(),
        time.second().into(),
    ];
    let ([year, month, day], [hour, minute, second]) = (day, hour);
    Some([year, month, day, hour, minute, second])
}

/// "the folder “Screenshots”". Never the whole path, because that has the name of the person in it.
pub fn folder_of(file: &Path) -> String {
    let name = file.parent().and_then(Path::file_name);
    match name.map(|it| it.to_string_lossy()) {
        Some(name) => format!("the folder “{name}”"),
        None => "a folder on another disk".into(),
    }
}

/// "Browser 2027-01-01 at 10.42.07". Never the title of the window, because that can say what is hidden in the picture. Only a file of
/// the person, which comes from no app, keeps its own name.
pub fn usual_name(about: &About) -> String {
    let [year, month, day, hour, minute, second] = about.taken;
    let time = format!("{year}-{month:02}-{day:02} at {hour:02}.{minute:02}.{second:02}");
    match (about.app.trim(), about.title.trim()) {
        ("", "") => format!("Screenshot {time}"),
        ("", title) => title.into(),
        (app, _) => format!("{app} {time}"),
    }
}
