//! One video for the window in which the person cuts it: its player, its timeline, and single pictures of it.

use super::{Kit, in_words, locked};
use crate::pictures::{name_of, videos};
use openctrl_core::album::Id;
use openctrl_core::film::{Changes, Millis, NotOpened, Part, Recording, Steps};
use openctrl_desktop::film::{self, Preview, Strip};
use openctrl_desktop::video;
use openctrl_picture::{About, Pixmap, Thing};
use openctrl_ui::{Frame, Player, StripNow, ToCut};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const CHANGES_LOST: &str = "I cannot read any more what you changed in this video. The recording itself is complete.\nOpen it once more to \
                            begin anew. Then it shows everything again that you had cut out or hidden.";
const NO_PICTURE: &str =
    "I could not make a picture of this moment. Go to another one and say it again.";

pub fn open(kit: &Kit, id: &Id) -> Result<ToCut, String> {
    let (entry, recording) = kit.store.video(id)?;
    let (changes, steps) = match recording.changes() {
        Ok(changes) => {
            let steps = recording.steps(&changes);
            (changes, steps)
        }
        Err(NotOpened::ChangesLost) => begin_anew(kit, id, &recording)?,
        Err(why) => return Err(in_words(&why.into())),
    };
    kit.store.uses_video(id);
    let player = kit.desk.player(&recording, &changes);
    let player = player.map_err(|why| in_words(&why))?;
    let strip = Strip::start(&recording).map_err(|why| in_words(&why))?;
    Ok(ToCut {
        name: name_of(&entry),
        taken: entry.taken,
        recorded: Arc::new(recording.recorded.clone()),
        changes,
        steps,
        player: Box::new(Plays(player)),
        strip: Box::new(Shows {
            strip,
            last: Mutex::default(),
        }),
    })
}

/// First the person has to know that nothing is hidden any more. If they open it again after that, they want it.
fn begin_anew(kit: &Kit, id: &Id, recording: &Recording) -> Result<(Changes, Steps), String> {
    if locked(&kit.told).insert(id.clone()) {
        return Err(CHANGES_LOST.into());
    }
    let changes = Changes::first(&recording.recorded);
    let steps = recording.steps(&changes);
    kit.store.keep_changes(id, &changes, &steps)?;
    Ok((changes, steps))
}

/// What can be read in the picture of this moment. What these changes hide is black in it, so nobody reads that.
pub fn read(kit: &Kit, id: &Id, changes: &Changes, at: Millis) -> Result<Vec<Thing>, String> {
    let (entry, recording) = kit.store.video(id)?;
    let picture = picture_at(&recording, changes, at)?;
    let about = About {
        app: entry.app,
        title: entry.title,
        taken: entry.taken,
        unread: None,
    };
    Ok(kit
        .store
        .things_in(&picture, recording.recorded.scale, &about))
}

/// It is a picture of its own from now on, and the newest one.
pub fn as_picture(kit: &Kit, id: &Id, at: Millis) -> Result<Id, String> {
    let (entry, recording) = kit.store.video(id)?;
    let changes = recording.changes().map_err(|why| in_words(&why.into()))?;
    let picture = picture_at(&recording, &changes, at)?;
    let about = About {
        app: entry.app,
        title: recording.entry(&changes).title, // not there if anything is hidden
        taken: openctrl_ui::Pictures::now(&*kit.store),
        unread: None,
    };
    kit.store
        .keep_moment(&picture, recording.recorded.scale, &about)
}

fn picture_at(recording: &Recording, changes: &Changes, at: Millis) -> Result<Pixmap, String> {
    let picture = film::picture_at(recording, changes, at).map_err(|why| in_words(&why))?;
    videos::pixmap(&picture).ok_or_else(|| NO_PICTURE.into())
}

fn frame(picture: video::Picture) -> Frame {
    Frame {
        width: picture.width,
        height: picture.height,
        pixels: picture.pixels,
    }
}

struct Plays(Preview);

impl Player for Plays {
    fn change(&mut self, changes: &Changes) {
        self.0.change(changes);
    }

    fn play(&mut self) {
        self.0.play();
    }

    fn pause(&mut self) {
        self.0.pause();
    }

    fn plays(&self) -> bool {
        self.0.plays()
    }

    fn go_to(&mut self, time: Millis) {
        self.0.go_to(time);
    }

    fn step_on(&mut self) {
        self.0.step_on();
    }

    fn step_back(&mut self) {
        self.0.step_back();
    }

    fn listen(&mut self, part: Part) {
        self.0.listen(part);
    }

    fn set_speed(&mut self, speed: f32) -> Result<(), String> {
        self.0.set_speed(speed).map_err(|why| in_words(&why))
    }

    fn time(&self) -> Millis {
        self.0.time()
    }

    fn finished(&self) -> (Millis, Millis) {
        self.0.finished()
    }

    fn fit_into(&mut self, width: u32, height: u32) {
        self.0.fit_into(width, height);
    }

    fn picture(&mut self) -> Option<Frame> {
        self.0.picture().map(frame)
    }

    fn is_rough(&self) -> bool {
        self.0.is_rough()
    }

    fn until_next(&self) -> Option<Duration> {
        self.0.until_next()
    }

    fn trouble(&self) -> Option<String> {
        self.0.trouble().map(|why| in_words(&why))
    }

    fn close(self: Box<Self>) {
        self.0.close();
    }
}

struct Shows {
    strip: Strip,
    /// What the desktop gave last, and the same for the window. So whoever asks again without any news gets the same one.
    last: Mutex<Option<(Arc<film::StripNow>, Arc<StripNow>)>>,
}

impl openctrl_ui::Strip for Shows {
    fn now(&self) -> Arc<StripNow> {
        let now = self.strip.now();
        let mut last = locked(&self.last);
        if let Some((before, same)) = &*last
            && Arc::ptr_eq(before, &now)
        {
            return same.clone();
        }
        let new = Arc::new(StripNow {
            loudness: now.loudness.clone(),
            each: Strip::EACH,
            is_complete: now.is_complete,
        });
        *last = Some((now, new.clone()));
        new
    }

    fn pictures(&self) -> usize {
        Strip::PICTURES
    }

    fn picture(&self, index: usize, changes: &Changes) -> Option<Frame> {
        self.strip.picture(index, changes).map(frame)
    }

    fn close(self: Box<Self>) {
        self.strip.close();
    }
}
