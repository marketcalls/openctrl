//! One task with the AI, from the person's words to the last scene.

mod call;
mod early;
mod meter;
mod sum;

use crate::draft::{Ahead, Draft};
use crate::ending::{self, Problem, problem};
use crate::engine::numbers::Numbers;
use crate::engine::taking::Command;
use crate::engine::taking::sending::{self, OnClipboard};
use crate::face::{Face, Meant};
use crate::services::AboutAi;
use openctrl_core::action::{Action, Dial};
use openctrl_core::ai::{Ai, DecisionModel, Thought};
use openctrl_core::decisions::{Deciding, DecisionsFrom};
use openctrl_core::hearing::Hears;
use openctrl_core::insert::Loan;
use openctrl_core::learned::{Played, Player, Task};
use openctrl_core::local::{Local, says_it_is_brighter, speaks_of_a_photo};
use openctrl_core::preset::Presets;
use openctrl_core::privacy::Mark;
use openctrl_core::projects::Workshop;
use openctrl_core::safety::{Rules, Told, Verdict};
use openctrl_core::screen::{Desktop, InFront, Look, Running, Signal, Target, Trouble};
use openctrl_core::taking::{NotTaken, Take, Taken};
use openctrl_core::task::{
    Budget, Computer, Decided, Earlier, End, Hands, Outcome, Report, Rest, System, Worker,
};
use openctrl_core::touch::{
    self, INTO_A_FIELD, Touch, Touched, Typed, Waiting, may_go_on, says_thanks,
};
use openctrl_core::{AboutDeciding, It, Part, Progress, Scene, Way, Wish};
use openctrl_desktop::Press;
use openctrl_ui::{Films, Finished, Pictures};
use std::any::Any;
use std::sync::Arc;
use std::time::Duration;

pub use meter::Meter;

fn system() -> Option<System> {
    match std::env::consts::OS {
        "macos" => Some(System::Mac),
        "windows" => Some(System::Windows),
        "linux" => Some(System::Linux),
        _ => None,
    }
}

pub fn computer(tools: &dyn Tools) -> Computer {
    // Without the name of the time zone, which would tell where the person lives.
    let now = jiff::Zoned::now().strftime("%A, %-d %B %Y, %H:%M (UTC%:z)");
    let today = now.to_string();
    Computer {
        system: system(),
        today,
        itself: tools.about_itself(),
        thinks: tools.thinks(),
        decides: tools.decides(),
    }
}

/// Two threads may hold it at once: one waits for the end of a sentence while the AI thinks already.
pub type Service = Arc<dyn Ai + Send + Sync>;

/// What a task needs. It is asked for again for every task, so that a changed setting counts at once.
pub trait Tools: Send + Sync + 'static {
    /// Stops the task on the stop keys, until it is dropped. Without this proof that Stop works, no task starts.
    fn watch(&self, signal: &Signal) -> Result<Box<dyn Any + Send>, Problem>;
    /// Nothing if the person has not chosen one.
    fn ai(&self) -> Result<Option<Service>, Problem>;
    /// Opens the line to the AI without its key, and returns at once.
    fn warm_up(&self);
    /// Belongs to the thread that asks for it.
    fn desktop(&self) -> Result<Box<dyn Desktop>, Problem>;
    /// A problem if nobody can tell now what openctrl must stay out of.
    fn rules(&self) -> Result<Rules, Problem>;
    /// Where openctrl writes software for the person. Nothing if it cannot do that here.
    fn workshop(&self) -> Option<Box<dyn Workshop>>;
    /// Listens to what an app plays. Nothing if openctrl cannot do that here. Asked for every request, so it begins with nothing yet.
    fn hears(&self) -> Option<Box<dyn Hears>>;
    /// Whether the person wants to be asked before something is sent, deleted or bought.
    fn asks(&self) -> bool;
    /// Who pressed a key or a button last. Known only while the watch is on.
    fn last_press(&self) -> Press;
    /// Whether the person switched it on that coding agents may ask for something.
    fn agents(&self) -> bool;
    /// The chat apps, by id, and such sites, by host, that a coding agent may use.
    fn agents_may_use(&self) -> Vec<String>;
    /// The app that a program belongs to, such as the terminal that a coding agent runs in.
    fn app_of(&self, process: u32) -> Option<Running>;
    /// The ids of the apps that use a microphone besides openctrl, such as for a call. Nothing if none does. An app that nobody knows
    /// is not in the list.
    fn call(&self) -> Option<Vec<String>>;
    /// With what was spent today.
    fn budget(&self) -> Budget;
    /// What an AI may tell about openctrl itself, such as which model it is and what it cost today, in whole sentences.
    fn about_itself(&self) -> String;
    /// Which AI openctrl uses, in words for the person.
    fn which_ai(&self) -> String;
    /// How long the AI thinks for each request, if the person wants to decide that.
    fn thinks(&self) -> Option<Thought>;
    /// Who decides what comes next, as the person chose it.
    fn decides(&self) -> Deciding;
    /// Picks what to press, if the person wants that besides their AI, has a key for it, and the service works. Each time a new one,
    /// because what it has used is counted from its beginning.
    fn decisions(&self) -> Option<Arc<dyn DecisionModel>>;
    /// What the person has to hear about it, once, such as that the credit is used up. In whole sentences.
    fn news_of_decisions(&self) -> Option<String>;
    /// What the person said about how openctrl decides, such as "decisions first" or "use the key I copied". Blocks while a key is tried.
    fn decide(&self, about: AboutDeciding, signal: &Signal) -> Result<Outcome, Problem>;
    /// So long from now on. Says how that went.
    fn think(&self, effort: Option<Thought>) -> Result<String, Problem>;
    /// Uses this AI from now on, by its name. Says how that went. Blocks for a moment, because the AI has to answer first.
    fn think_with(&self, name: &str) -> Result<String, Problem>;
    /// Adds it to what was spent today. Less than nothing takes something back.
    fn spent(&self, dollars: f64);
    /// What worked before for exactly these words, unless the person switched that off.
    fn learned(&self, words: &str) -> Option<Task>;
    /// For the next time, if it can be done again without the AI.
    fn learn(&self, report: &Report);
    /// What came of these words was not what the person wanted.
    fn forget(&self, words: &str);
    /// Where the pictures are. The same one that the windows for them have.
    fn pictures(&self) -> Arc<dyn Pictures>;
    /// The same for the videos, and what records them.
    fn films(&self) -> Arc<dyn Films>;
    /// Takes the picture that the person asked for. Blocks until it is there.
    fn take(
        &self,
        take: &Take,
        told: &Told,
        rules: &Rules,
        hands: &mut Hands,
    ) -> Result<Taken, NotTaken>;
    /// The ways to take a picture that the person gave a name.
    fn presets(&self) -> Presets;
    /// These are all of them from now on.
    fn keep_presets(&self, presets: Presets) -> Result<(), Problem>;
    /// Puts a picture on the clipboard until an app has pasted it. Belongs to the thread that asks for it. An error says what the
    /// person can do instead.
    fn lend(&self, png: &[u8]) -> Result<Box<dyn Loan>, String>;
    /// What a decision model did in a task of the AI, and where it was asked. Only the benchmark wants to know.
    fn decided(&self, _from: Option<DecisionsFrom>, _decided: &Decided) {}
    /// Everything that there is to save is saved. Only the benchmark wants to know. `from_memory` means that a saved task did it.
    fn ended(&self, _how: &Outcome, _from_memory: bool) {}
}

/// What is left when a job has ended.
pub struct Ended {
    /// The last one.
    pub scene: Scene,
    /// If it can go on, also if it could not even start.
    pub job: Option<Job>,
    /// For the next request, which may go on from here.
    pub end: End,
    /// What has a number on the screen now, in this order.
    pub numbered: Option<Numbers>,
    /// Something was done, or may have been, that a second time would do once more. Only for what needs no AI.
    pub in_part: bool,
    /// Their words were a text and no command, and it stands there now, or a part of it.
    pub wrote: bool,
    /// As `Hands` has it.
    pub entered: bool,
    /// As `Report` has it.
    pub must_be_read: bool,
}

impl From<Problem> for Ended {
    fn from(problem: Problem) -> Ended {
        Ended {
            scene: problem.into(),
            job: None,
            end: End::nothing(),
            numbered: None,
            in_part: false,
            wrote: false,
            entered: false,
            must_be_read: false,
        }
    }
}

/// Can go on after some endings.
pub struct Job {
    rest: Rest,
    /// What the person has said already for the time after this.
    next: Vec<String>,
    /// The person's words, as long as nothing was done yet.
    fresh: Option<Wish>,
    /// What they asked for before.
    earlier: Vec<Earlier>,
    /// Comes before the AI, or instead of it. With the person's words.
    local: Option<(AtOnce, Told)>,
    /// What was in front when they began to speak.
    said_to: Option<InFront>,
    /// What openctrl opened for it while they were still speaking.
    opened: Vec<Action>,
    /// The AI has thought about it already, while they were still speaking.
    draft: Option<Draft>,
    /// They say it to openctrl, so it is no part of the text before it.
    is_no_text: bool,
    /// Nothing fit, but there is more in the window than the list showed.
    in_part: bool,
    /// Dollars of this task that were already added to the day.
    counted: f64,
    /// Dollars that the person allowed in addition.
    more: f64,
    /// What came of it until now.
    end: End,
    /// It lies on the clipboard while the AI works.
    picture: Option<Finished>,
}

enum AtOnce {
    Local(Local),
    /// If nothing on the screen fits, the AI gets the words.
    Touch(Touch),
    /// Not about the screen, but about openctrl.
    Ai(AboutAi),
    /// A picture of the screen, or what becomes of it.
    Picture(Command),
    /// What comes out of a sum.
    Sum(String),
}

impl Job {
    pub fn new(wish: impl Into<Wish>) -> Job {
        let wish = wish.into();
        Job {
            rest: Rest::new(told(&wish)),
            next: Vec::new(),
            fresh: Some(wish),
            earlier: Vec::new(),
            local: None,
            said_to: None,
            opened: Vec::new(),
            draft: None,
            is_no_text: false,
            in_part: false,
            counted: 0.0,
            more: 0.0,
            end: End::nothing(),
            picture: None,
        }
    }

    /// Only for the AI, and it is told of the picture. What was done before for the same words was for another one. `earlier` is as
    /// in [`Job::after`].
    pub fn with_picture(wish: &Wish, picture: Finished, earlier: Vec<Earlier>) -> Job {
        let rest = Rest::new(told(wish)).after(earlier);
        Job {
            rest: rest.with_note(sending::NOTE),
            fresh: None,
            picture: Some(picture),
            ..Job::new(wish.clone())
        }
    }

    pub fn local(wish: Wish, local: Local) -> Job {
        Job::at_once_or(wish, AtOnce::Local(local))
    }

    pub fn touch(wish: Wish, touch: Touch) -> Job {
        Job::at_once_or(wish, AtOnce::Touch(touch))
    }

    pub fn about_ai(wish: Wish, about: AboutAi) -> Job {
        Job::at_once_or(wish, AtOnce::Ai(about))
    }

    pub fn picture(wish: Wish, command: Command) -> Job {
        Job::at_once_or(wish, AtOnce::Picture(command))
    }

    /// They want to have back what came of the command before.
    pub fn takes_back(wish: Wish, before: Option<String>) -> Job {
        let told = Told {
            takes_back: before,
            ..told(&wish)
        };
        Job {
            rest: Rest::new(told.clone()),
            local: Some((AtOnce::Touch(Touch::TakeBack), told)),
            ..Job::new(wish)
        }
    }

    fn at_once_or(wish: Wish, local: AtOnce) -> Job {
        Job {
            local: Some((local, told(&wish))),
            ..Job::new(wish)
        }
    }

    /// With what the person asked for in the last minutes. A task that goes on has heard of it already.
    pub fn after(mut self, earlier: Vec<Earlier>) -> Job {
        if self.fresh.is_some() {
            self.rest = self.rest.after(earlier.clone());
            self.earlier = earlier;
        }
        self
    }

    /// What was in front when they began to speak. Whoever types looks at the screen, and may have changed it in between.
    pub fn was_said_to(&mut self, front: Option<InFront>) {
        if let Some((_, told)) = self.local.as_mut().filter(|(_, told)| told.spoken) {
            told.said_to = front;
        }
        if self.fresh.as_ref().is_some_and(|wish| wish.spoken) {
            self.said_to = front;
            self.rest.was_said_to(front);
        }
    }

    /// This is there already, because openctrl opened it while they were still speaking.
    pub fn has_opened(&mut self, opened: Vec<Action>) {
        self.opened = opened;
    }

    pub fn mark(&self) -> Mark {
        self.rest.mark()
    }

    pub fn was_thought_about(&mut self, draft: Option<Draft>) {
        self.draft = draft;
    }

    /// These commands wait until it is done.
    pub fn comes_before(&mut self, next: Vec<String>) {
        self.next = next;
    }

    /// It says what openctrl should have done instead.
    pub fn corrects(self) -> Job {
        Job {
            is_no_text: true,
            ..self
        }
    }

    /// Whether it has an end that everybody can wait for. A letter or a row of keys that is cut in the middle helps nobody.
    pub fn finishes(&self) -> bool {
        let touch = match &self.local {
            Some((AtOnce::Touch(touch), _)) => touch,
            _ => return false,
        };
        matches!(touch, Touch::Keys(..) | Touch::Type(..))
    }

    /// What came of it until now, for the next request.
    pub fn end(&self) -> &End {
        &self.end
    }

    /// Whether it can still take in words. A command that needs no AI is over before anyone has said them.
    pub fn hears(&self) -> bool {
        self.local.is_none()
    }

    /// What the bar shows until the task itself says more.
    pub fn progress(&self) -> Progress {
        self.rest.progress().clone()
    }

    /// Blocks until the task ends. Calls `begins` once nothing is missing any more, and says whether it hears from then on what
    /// the person adds. `typed` is what was typed for them a moment ago, before this and after it.
    pub fn run(
        mut self,
        tools: &dyn Tools,
        face: &mut Face,
        signal: &Signal,
        begins: &dyn Fn(bool),
        typed: &mut Option<Typed>,
    ) -> Ended {
        face.asks(tools.asks());
        match self.try_to_run(tools, face, signal, begins, typed) {
            Ok(ended) => Ended {
                scene: ending::with_news(ended.scene, || tools.news_of_decisions()),
                ..ended
            },
            // Something was missing. As soon as it is there, the task goes on from where it was. If it began anew, everything
            // that is done already would be done twice.
            Err(problem) => Ended {
                end: self.end.clone(),
                job: self.local.is_none().then_some(self),
                ..Ended::from(problem)
            },
        }
    }

    fn try_to_run(
        &mut self,
        tools: &dyn Tools,
        face: &mut Face,
        signal: &Signal,
        begins: &dyn Fn(bool),
        typed: &mut Option<Typed>,
    ) -> Result<Ended, Problem> {
        if let Some((AtOnce::Picture(command), told)) = &self.local {
            return command.run(told, tools, face, signal, begins);
        }
        if let Some(ended) = self.what_waits(tools, face, signal, begins, typed)? {
            return Ok(ended);
        }
        if let Some(ended) = self.text_or_more(tools, face, signal, begins, typed)? {
            return Ok(ended);
        }
        // "Unmute me" is about nothing else, but only a call makes it something that openctrl can do at once.
        if self.local.is_none()
            && let Some(touch) = self.own_microphone(tools)
            && let Some(wish) = &self.fresh
        {
            self.local = Some((AtOnce::Touch(touch), told(wish)));
        }
        if let Some(ended) = self.at_once(tools, face, signal, begins, typed)? {
            return Ok(ended);
        }
        if let Some(last) = typed.take()
            && let Some(ended) = self.perhaps_text(last, tools, face, signal, begins, typed)?
        {
            return Ok(ended);
        }
        // The text is not there any more, so they said it to openctrl.
        if self.fresh.as_ref().is_some_and(says_thanks) {
            return Ok(self.over(Outcome::Done("You are welcome".into()), tools));
        }
        if std::mem::take(&mut self.in_part) && tools.ai()?.is_none() {
            return Ok(self.over(Outcome::Said(IN_PART.into()), tools));
        }
        if let Some((AtOnce::Touch(touch), _)) = &self.local
            && let Some(why) = not_here(touch)
            && tools.ai()?.is_none()
        {
            return Ok(self.over(Outcome::Said(why), tools));
        }
        self.local = None; // from here on, it is a task like any other
        self.as_a_task(tools, face, signal, begins)
    }

    /// As it was done before, if there is something for exactly these words. Otherwise, or if that does not work any more, by the AI.
    fn as_a_task(
        &mut self,
        tools: &dyn Tools,
        face: &mut Face,
        signal: &Signal,
        begins: &dyn Fn(bool),
    ) -> Result<Ended, Problem> {
        let known = self.fresh.as_ref();
        // The person did not say these words themselves, and in English they may have meant something else.
        let known = known.filter(|wish| wish.translated_from.is_none());
        let known = known.and_then(|wish| tools.learned(&wish.words));
        let ai = || tools.ai()?.ok_or_else(no_ai);
        // Without one, only what is known already can be done.
        let ready = known.is_none().then(ai).transpose()?;
        let _watch = tools.watch(signal)?;
        let mut desktop = tools.desktop()?;
        let rules = tools.rules()?;
        let lent = OnClipboard::lend(self.picture.as_ref(), tools)?;
        begins(true);
        let judge = |action: &_, target: &_, told: &_| {
            lent.judge(action, target, || rules.judge(action, target, told))
        };
        if let Some(task) = known {
            let mut player = Player {
                desktop: &mut *desktop,
                person: face,
                judge: &judge,
                signal,
            };
            match player.play(&task.after_opening(&self.opened)) {
                Played::Ended(report) => {
                    tools.learn(&report);
                    tools.ended(&report.outcome, true);
                    let progress = face.progress().clone();
                    return Ok(Ended {
                        end: End::from(&*report),
                        scene: ending::card(&report, progress, None),
                        job: None,
                        numbered: None,
                        in_part: false,
                        wrote: false,
                        entered: false,
                        must_be_read: report.must_be_read,
                    });
                }
                Played::NeedsAi(so_far) => {
                    self.end = End::so_far(so_far.progress());
                    self.rest = *so_far;
                    self.fresh = None;
                }
            }
        }
        let ai = ready.map_or_else(ai, Ok)?;
        Ok(self.by_the_ai(ai, &mut *desktop, &judge, tools, face, signal))
    }

    fn by_the_ai(
        &mut self,
        ai: Service,
        desktop: &mut dyn Desktop,
        judge: &dyn Fn(&Action, &Target, &Told) -> Verdict,
        tools: &dyn Tools,
        face: &mut Face,
        signal: &Signal,
    ) -> Ended {
        let first = tools.budget();
        let draft = self.draft.take();
        if let Some(draft) = &draft {
            self.rest.hides_like(draft.mark.clone());
        }
        let wish = self.fresh.clone().unwrap_or_default();
        let decisions = tools.decisions().map(|it| match &draft {
            Some(draft) => draft.decides(it, &wish),
            None => it,
        });
        let decides = decisions.as_ref().map(|it| it.from());
        let known = draft.as_ref().and_then(Draft::computer);
        let computer = known.unwrap_or_else(|| computer(&*tools));
        let ai = Ahead::new(ai, draft, wish);
        let meter = Meter::new(&ai, decisions.clone(), tools, self.counted);
        let (workshop, hears) = (tools.workshop(), tools.hears());
        let mut worker = Worker {
            desktop,
            ai: &meter,
            person: face,
            judge,
            signal,
            budget: Budget {
                per_day: first.per_day + self.more,
                per_command: first.per_command + self.more,
                spent_today: first.spent_today - self.counted,
            },
            computer,
            workshop: workshop.as_deref(),
            hears: hears.as_deref(),
            presenter: None,
            decisions,
        };
        let mut rest = std::mem::replace(&mut self.rest, Rest::new(Told::default()));
        rest.comes_before(std::mem::take(&mut self.next));
        rest.has_opened(std::mem::take(&mut self.opened));
        let report = worker.go_on(rest);
        // The day may be far over its limit, and then a little more than the limit would still be nothing.
        let over_the_limits = |command: f64| {
            let day = tools.budget().spent_today - first.per_day;
            day.max(command - first.per_command).max(0.0)
        };
        let end = End::from(&report);
        meter.count(); // the service may have told more by now
        tools.learn(&report);
        tools.decided(decides, &report.decided);
        tools.ended(&report.outcome, false);
        let more = format!("${:.2}", first.per_command);
        let more = report.rest.is_some().then_some(&*more);
        let scene = ending::card(&report, face.progress().clone(), more);
        let job = report.rest.map(|rest| Job {
            rest,
            next: Vec::new(),
            fresh: None,
            earlier: Vec::new(),
            local: None,
            said_to: None,
            opened: Vec::new(),
            draft: None,
            is_no_text: false,
            in_part: false,
            counted: meter.counted.get(),
            more: match report.outcome {
                Outcome::TooExpensive => first.per_command + over_the_limits(meter.counted.get()),
                _ => self.more,
            },
            end: end.clone(),
            picture: self.picture.take(),
        });
        let scene = with_what_was_found(scene, report.so_far.found_out);
        let numbered = None;
        Ended {
            scene,
            job,
            end,
            numbered,
            in_part: false,
            wrote: false,
            entered: false,
            must_be_read: report.must_be_read,
        }
    }

    /// Nothing watches the stop keys here, because it is over before anybody could press them. So this also works before the
    /// person allowed openctrl to notice keys. Nothing if the AI has to do it.
    fn at_once(
        &mut self,
        tools: &dyn Tools,
        face: &mut Face,
        signal: &Signal,
        begins: &dyn Fn(bool),
        typed: &mut Option<Typed>,
    ) -> Result<Option<Ended>, Problem> {
        let Some((local, told)) = &self.local else {
            return Ok(None);
        };
        if let AtOnce::Ai(about) = local {
            begins(false);
            let outcome = match about {
                AboutAi::Use(name) => Outcome::Done(tools.think_with(name)?),
                AboutAi::Which => Outcome::Said(tools.which_ai()),
                AboutAi::Think(effort) => Outcome::Done(tools.think(*effort)?),
                AboutAi::Decide(about) => tools.decide(*about, signal)?,
            };
            return Ok(Some(self.over(outcome, tools)));
        }
        if let AtOnce::Sum(answer) = local {
            let outcome = Outcome::Said(answer.clone());
            return self.sum_or_text(outcome, tools, face, signal, begins, typed);
        }
        let is_for_the_ai = self.is_about_a_photo(local) && matches!(tools.ai(), Ok(Some(_)));
        if is_for_the_ai || self.is_about_everybody_in_a_call(tools) {
            return Ok(None);
        }
        let mut desktop = tools.desktop()?;
        let rules = tools.rules()?;
        begins(false);
        let mut hands = Hands {
            desktop: &mut *desktop,
            person: face,
            judge: &|action, target, told| rules.judge(action, target, told),
            signal,
            presenter: None,
            did: false,
            entered: false,
        };
        let touched = match local {
            AtOnce::Local(local) => match self.about_a_call(local, tools) {
                Some(touch) => touch.carry_out(told, system(), &mut hands, typed),
                None => Touched::Over(local.carry_out(told, &mut hands)),
            },
            AtOnce::Touch(touch) => touch.carry_out(told, system(), &mut hands, typed),
            AtOnce::Ai(_) | AtOnce::Picture(_) | AtOnce::Sum(_) => return Ok(None), // done above
        };
        let outcome = match touched {
            Touched::Over(outcome) => outcome,
            Touched::Nothing => return Ok(None),
            Touched::NotInPart => {
                self.in_part = true;
                return Ok(None);
            }
            Touched::Which(numbered) => {
                forget_the_question(typed);
                let places = numbered.places();
                tools.ended(&Outcome::Done(String::new()), false);
                return Ok(Some(Ended {
                    scene: Scene::Numbers(places),
                    job: None,
                    end: End::nothing(),
                    numbered: Some(Numbers::Touch(numbered)),
                    in_part: false,
                    wrote: false,
                    entered: false,
                    must_be_read: false,
                }));
            }
        };
        let (in_part, entered) = (hands.did, hands.entered);
        // The person has taken it themselves, or before openctrl was started. The AI can look for it.
        let is_picture = matches!(local, AtOnce::Local(Local::Adjust(Dial::OpenScreenshot)));
        if is_picture
            && matches!(outcome, Outcome::Stuck(Trouble::Failed(_)))
            && matches!(tools.ai(), Ok(Some(_)))
        {
            return Ok(None);
        }
        forget_the_question(typed);
        Ok(Some(Ended {
            in_part,
            entered,
            ..self.over(outcome, tools)
        }))
    }

    /// The person said this instead of an answer to "Write this, or do it?". Whoever goes on writing means the sentences that
    /// wait, too, so these come first. Nothing if the command itself is still to be done.
    fn what_waits(
        &mut self,
        tools: &dyn Tools,
        face: &mut Face,
        signal: &Signal,
        begins: &dyn Fn(bool),
        typed: &mut Option<Typed>,
    ) -> Result<Option<Ended>, Problem> {
        let Some(wish) = self.fresh.clone() else {
            return Ok(None);
        };
        let touch = match &self.local {
            Some((AtOnce::Touch(touch), _)) => Some(touch),
            _ => None,
        };
        if typed.as_ref().is_none_or(|it| it.unanswered.is_none()) {
            return Ok(None);
        }
        let mut desktop = tools.desktop()?;
        let Ok(look) = desktop.look_at_front(false) else {
            return Ok(None);
        };
        let Some(mut last) = typed.take() else {
            return Ok(None);
        };
        let (waiting, is_clear) = match last.what_waits(touch, &wish, &look) {
            Waiting::Kept => {
                *typed = Some(last);
                return Ok(None);
            }
            Waiting::LeftOut => {
                begins(false);
                last.answered();
                *typed = Some(last);
                return Ok(Some(self.over(Outcome::Done("Left out".into()), tools)));
            }
            Waiting::Asked(waiting) => (waiting, false),
            Waiting::Written(waiting) => (waiting, true),
        };
        begins(false);
        last.answered();
        if !is_clear {
            match face.text_or_order(&waiting, signal) {
                Some(Meant::Text) => {}
                Some(Meant::Order) => {
                    let mut all = waiting;
                    all.add(&wish);
                    self.is_for_the_ai(all);
                    return Ok(None);
                }
                Some(Meant::Neither) => {
                    *typed = Some(last);
                    return Ok(None);
                }
                None => {
                    last.is_unanswered(waiting);
                    *typed = Some(last);
                    return Ok(Some(self.over(Outcome::Stopped, tools)));
                }
            }
        }
        let (ended, now) = self.write(last, &waiting, &mut *desktop, tools, face, signal);
        *typed = now;
        Ok(ended.err())
    }

    /// "Type I will sign it and send it back": only the person knows where this text ends. Nothing if the command is still to be
    /// done, here or by the AI.
    fn text_or_more(
        &mut self,
        tools: &dyn Tools,
        face: &mut Face,
        signal: &Signal,
        begins: &dyn Fn(bool),
        typed: &mut Option<Typed>,
    ) -> Result<Option<Ended>, Problem> {
        let (Some((AtOnce::Touch(touch @ Touch::Type(..)), _)), Some(wish)) =
            (&self.local, &self.fresh)
        else {
            return Ok(None);
        };
        let Ok(look) = tools.desktop()?.look_at_front(false) else {
            return Ok(None);
        };
        let Some(text) = touch.text_with_an_order(&look) else {
            return Ok(None);
        };
        let text = Wish {
            words: text.into(),
            ..wish.clone()
        };
        begins(false);
        // Without one, nobody could do the rest of it.
        let has_ai = || matches!(tools.ai(), Ok(Some(_)));
        let meant = match tools.asks() {
            true => face.text_or_order(&text, signal),
            false if touch::is_for_the_ai(&text.words) && has_ai() => Some(Meant::Order),
            false => Some(Meant::Text),
        };
        let outcome = match meant {
            Some(Meant::Text) => return Ok(None),
            Some(Meant::Order) => {
                self.local = None;
                return Ok(None);
            }
            Some(Meant::Neither) => Outcome::Refused,
            None => {
                let last = typed.take().filter(|it| it.field(&look).is_some());
                *typed = last.or_else(|| Typed::not_begun(&look));
                if let Some(last) = typed {
                    last.is_unanswered(text);
                }
                Outcome::Stopped
            }
        };
        Ok(Some(self.over(outcome, tools)))
    }

    fn is_for_the_ai(&mut self, wish: Wish) {
        self.rest = Rest::new(told(&wish)).after(self.earlier.clone());
        self.rest.was_said_to(self.said_to);
        self.fresh = Some(wish);
        self.local = None;
    }

    /// The next sentences of a text. If they could not be written, the person sees them once more.
    fn write(
        &self,
        last: Typed,
        words: &Wish,
        desktop: &mut dyn Desktop,
        tools: &dyn Tools,
        face: &mut Face,
        signal: &Signal,
    ) -> (Result<Outcome, Ended>, Option<Typed>) {
        let rules = match tools.rules() {
            Ok(rules) => rules,
            Err(problem) => {
                let ended = Ended::from(problem);
                let scene = with_what_was_not_written(ended.scene, &words.words);
                return (Err(Ended { scene, ..ended }), Some(last));
            }
        };
        face.finishes();
        let mut hands = Hands {
            desktop,
            person: face,
            judge: &|action, target, told| rules.judge(action, target, told),
            signal,
            presenter: None,
            did: false,
            entered: false,
        };
        let (outcome, now) = last.go_on(&words.words, &told(words), system(), &mut hands);
        let done = match outcome {
            Outcome::Done(_) => Ok(outcome),
            outcome => {
                let in_part = hands.did;
                let ended = self.over(outcome, tools);
                let scene = with_what_was_not_written(ended.scene, &words.words);
                Err(Ended {
                    scene,
                    in_part,
                    wrote: in_part,
                    ..ended
                })
            }
        };
        (done, now)
    }

    /// "Make it brighter", right after they spoke of a photo. A brighter display would only make it look finished.
    fn is_about_a_photo(&self, local: &AtOnce) -> bool {
        const STILL_MEANT: Duration = Duration::from_secs(5 * 60);
        let is_dial = matches!(
            local,
            AtOnce::Local(Local::Adjust(Dial::Brighter | Dial::Darker))
        );
        let wish = self.fresh.as_ref().filter(|_| is_dial);
        if !wish.is_some_and(|wish| says_it_is_brighter(wish.in_english())) {
            return false;
        }
        let before = self.earlier.iter().rev();
        let mut before = before
            .take_while(|it| it.ago < STILL_MEANT)
            .map(|it| it.wish.in_english());
        let spoken_of = before.find(|words| !says_it_is_brighter(words));
        spoken_of.is_some_and(speaks_of_a_photo)
    }

    /// Whoever has just let openctrl type something may only have taken a breath. Then "delete the old version" is a sentence for
    /// Sam and no order, and nobody but the person can tell. Nothing if it is an order.
    fn perhaps_text(
        &mut self,
        mut last: Typed,
        tools: &dyn Tools,
        face: &mut Face,
        signal: &Signal,
        begins: &dyn Fn(bool),
        typed: &mut Option<Typed>,
    ) -> Result<Option<Ended>, Problem> {
        let goes_on = |wish: &Wish| !self.is_no_text && may_go_on(wish);
        let Some(wish) = self.fresh.clone().filter(goes_on) else {
            *typed = self
                .fresh
                .as_ref()
                .and_then(|wish| last.before_the_ai(wish));
            return Ok(None);
        };
        let mut desktop = tools.desktop()?;
        let is_there = |look: Look| last.field(&look).is_some();
        if !desktop.look_at_front(false).is_ok_and(is_there) {
            return Ok(None);
        }
        if wish.translated_from.is_some() {
            *typed = Some(last);
            let again =
                "I only caught a translation of that.\nPlease say it once more in your own words.";
            return Ok(Some(self.over(Outcome::Said(again.into()), tools)));
        }
        let all = match last.unanswered.take() {
            Some(mut before) => {
                before.add(&wish);
                before
            }
            None => wish,
        };
        begins(false);
        let mut wrote = false;
        let meant = match !tools.asks() && last.is_corrected_by(&all) {
            true => Some(Meant::Order),
            false => face.text_or_order(&all, signal),
        };
        let outcome = match meant {
            Some(Meant::Order) => {
                // Without an AI, openctrl can still say that it does not find the words.
                let is_edit = |it: &(AtOnce, _)| matches!(it.0, AtOnce::Touch(Touch::Edit(_)));
                let edit = self.local.take().filter(is_edit);
                self.is_for_the_ai(all);
                self.local = edit;
                return Ok(None);
            }
            Some(Meant::Text) => {
                let (done, now) = self.write(last, &all, &mut *desktop, tools, face, signal);
                *typed = now;
                match done {
                    Ok(outcome) => {
                        wrote = true;
                        outcome
                    }
                    Err(ended) => return Ok(Some(ended)),
                }
            }
            Some(Meant::Neither) => {
                *typed = Some(last);
                Outcome::Refused
            }
            None => {
                last.is_unanswered(all);
                *typed = Some(last);
                Outcome::Stopped
            }
        };
        let ended = self.over(outcome, tools);
        Ok(Some(Ended { wrote, ..ended }))
    }

    /// Without the AI.
    fn over(&self, outcome: Outcome, tools: &dyn Tools) -> Ended {
        tools.ended(&outcome, false);
        let end = match &outcome {
            Outcome::Done(text) => End::Done(text.clone().into()),
            Outcome::Said(text) => End::Answered(text.clone().into()),
            _ => End::nothing(),
        };
        let scene = ending::scene(outcome, None, self.progress(), "");
        Ended {
            scene: ending::hint(scene, &end),
            end,
            job: None,
            numbered: None,
            in_part: false,
            wrote: false,
            entered: false,
            must_be_read: false,
        }
    }
}

/// After a clear command, nobody means the sentence before it any more.
fn forget_the_question(typed: &mut Option<Typed>) {
    if let Some(typed) = typed {
        typed.unanswered = None;
    }
}

/// Nobody sees them in the field, and by voice they cannot be copied from anywhere else.
fn with_what_was_not_written(scene: Scene, words: &str) -> Scene {
    let with = |text: String| {
        format!("{text}\n\nIt was about this:\n{words}")
            .trim_start()
            .into()
    };
    match scene {
        Scene::Problem { title, text, fix } => Scene::Problem {
            title,
            text: with(text),
            fix,
        },
        Scene::Answer {
            title,
            text,
            about,
            it,
        } => Scene::Answer {
            title,
            text: with(text),
            about,
            it,
        },
        scene => scene,
    }
}

/// Answers that the AI gave before the rest went wrong.
fn with_what_was_found(scene: Scene, found_out: Option<String>) -> Scene {
    match (scene, found_out) {
        (Scene::Problem { title, text, fix }, Some(found)) => Scene::Problem {
            title,
            text: format!("{found}\n\n{text}").trim_end().into(),
            fix,
        },
        (Scene::Done { text, .. }, Some(found)) => Scene::Answer {
            title: text,
            text: found,
            about: None,
            it: It::Answer,
        },
        (scene, _) => scene,
    }
}

fn told(wish: &Wish) -> Told {
    Told {
        words: Some(wish.words.clone()),
        english: wish.english.clone(),
        spoken: wish.spoken,
        translated_from: wish.translated_from.clone(),
        ..Told::default()
    }
}

/// An AI can scroll by itself.
const IN_PART: &str = "There is more here than I can list.\nScroll a little, and say it again.";

/// What helps a person who has no AI.
fn not_here(touch: &Touch) -> Option<String> {
    match touch {
        // A click also finds what openctrl does not take for something to choose.
        Touch::Chosen { name, .. } => Some(format!(
            "I see nothing called \u{201c}{name}\u{201d} here to choose.\nSay \u{201c}click {name}\u{201d}, or \u{201c}show \
             numbers\u{201d}."
        )),
        Touch::Named(name, _) => Some(format!(
            "I see nothing called \u{201c}{name}\u{201d} here.\nSay \u{201c}show numbers\u{201d}, and everything that I can press gets a \
             number."
        )),
        Touch::Type(_, Some(name)) => Some(format!(
            "I see no field called \u{201c}{name}\u{201d} here.\nSay \u{201c}show numbers\u{201d}, and then the number of the field."
        )),
        Touch::Type(_, None) => Some(format!(
            "The caret is in no text field.\n{INTO_A_FIELD}"
        )),
        Touch::Edit(_) => Some(format!(
            "I do not find these words where the caret is.\nSay them as they stand there. If the caret is not in that text: {INTO_A_FIELD}"
        )),
        Touch::TakeBack => Some(
            "I cannot take that back without an AI.\nSay \u{201c}undo\u{201d}, and I press the undo keys in the window in front."
                .into(),
        ),
        _ => None,
    }
}

pub fn no_ai() -> Problem {
    problem(
        "This needs an AI",
        "Without one I open apps and websites, arrange windows and set the sound. I also click, type and press keys: say \u{201c}show \
         numbers\u{201d} to see what I can click. If you have Claude Code, Codex, Antigravity or \
         OpenCode, say for example \u{201c}use Claude Code\u{201d}. For any other AI, enter its key in the settings.",
        Some(("Choose an AI", Way::Settings(Part::Ai))),
    )
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::decisions::{self, Health};
    use crate::draft::fake::{Decisions, FakeModel};
    use crate::engine::taking::tests::fake::{Board, Library};
    use crate::face::{PATIENCE, face};
    use crate::films::tests::Recorder;
    use crate::services::tests::FakeStore;
    use openctrl_core::ai::{
        AiTrouble, DecisionRequest, Goal, Picked, Reply, Request, Sorted, Step, Turn, Usage,
    };
    use openctrl_core::decisions::{DecisionsFrom, KeyOf};
    use openctrl_core::hearing::{self, Heard};
    use openctrl_core::learned::{Memory, Record};
    use openctrl_core::passage;
    use openctrl_core::projects::{Projects, Shown};
    use openctrl_core::safety::Approved;
    use openctrl_core::screen::{
        Control, ControlId, InFront, Picture, Place, Role, Settled, Target, Trouble, Window,
        WindowId, Word,
    };
    use openctrl_core::settings::Settings;
    use openctrl_core::task::{ForGood, SoFar};
    use openctrl_ui::Show;
    use std::collections::VecDeque;
    use std::ops::ControlFlow;
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;
    use std::thread;
    use std::time::{Instant, SystemTime};

    /// A notes app with one button, an AI that says what the test wrote down, and a purse.
    #[derive(Clone, Default)]
    pub struct FakeTools(pub Arc<Inside>);

    #[derive(Default)]
    pub struct Inside {
        /// The threads on which the line to the AI was opened.
        pub warmed: Mutex<Vec<thread::ThreadId>>,
        /// How often somebody wanted the AI, which needs its key.
        pub connected: Mutex<usize>,
        /// How often it was asked for all windows.
        pub looked_around: Mutex<usize>,
        pub replies: Mutex<VecDeque<Result<Vec<Step>, AiTrouble>>>,
        /// What one reply costs.
        pub price: Mutex<f64>,
        /// What all replies have cost.
        pub paid: Mutex<Option<f64>>,
        pub asked: Mutex<usize>,
        /// How often a task went on with a reply from before it.
        pub taken_over: Mutex<usize>,
        pub pressed: Mutex<usize>,
        /// The apps that a task has opened.
        pub opened: Mutex<Vec<String>>,
        pub sees: Mutex<bool>,
        /// How often a picture was taken.
        pub pictures: Mutex<usize>,
        /// Whether one was saved for the person.
        pub has_a_screenshot: Mutex<bool>,
        /// The point of the last click where nothing has a name.
        pub clicked: Mutex<Option<(f32, f32)>>,
        pub spent: Mutex<Vec<f64>>,
        /// What the day had cost each time the AI was asked.
        pub day: Mutex<Vec<f64>>,
        pub no_ai: Mutex<bool>,
        /// The AIs that the person wanted.
        pub thinks_with: Mutex<Vec<String>>,
        /// How long the AI should think.
        pub thinks: Mutex<Option<Thought>>,
        /// Who decides what comes next.
        pub decides: Mutex<Deciding>,
        /// Where decisions come from, if the person chose that.
        pub decisions_from: Mutex<Option<DecisionsFrom>>,
        /// What a decision model says, wherever it is. Without it, there is none.
        pub decisions: Mutex<Option<Arc<Decisions>>>,
        pub keys: FakeStore,
        pub health: Arc<Health>,
        /// What they said about that.
        pub about_deciding: Mutex<Vec<AboutDeciding>>,
        /// How long it could think for each request.
        pub thought: Mutex<Vec<Thought>>,
        /// The apps that use a microphone.
        pub call: Mutex<Option<Vec<String>>>,
        /// The first turn and the first look of each request to the AI.
        pub told: Mutex<Vec<String>>,
        /// Every word of all requests, and a note for every picture that went with them.
        pub heard: Arc<Mutex<Vec<String>>>,
        /// All that the person had said, in the last request.
        pub said: Mutex<String>,
        /// The chat apps that the person lets a coding agent use.
        pub agents_may_use: Mutex<Vec<String>>,
        /// The id of the app in front, if it is another one than the notes.
        pub front_id: Mutex<Option<String>>,
        pub cannot_stop: Mutex<bool>,
        /// Somebody types a password right after the task has begun.
        pub hides_keys: Mutex<bool>,
        pub no_agents: Mutex<bool>,
        pub no_questions: Mutex<bool>,
        /// There is something to pay in the window, and nothing to delete.
        pub has_a_bill: Mutex<bool>,
        /// The next press brings up another page, with that on it.
        pub leads_to_a_bill: Mutex<bool>,
        /// Otherwise it is a person.
        pub a_program_presses: Mutex<bool>,
        /// The person presses Stop as soon as something was pressed.
        pub stops: Mutex<bool>,
        /// As many as run at the same moment.
        pub watching: Arc<()>,
        pub memory: Mutex<Memory>,
        /// The words of the tasks that were not what the person wanted.
        pub forgotten: Mutex<Vec<String>>,
        /// Of the window, if it is not "Notes".
        pub title: Mutex<String>,
        /// The window shows a web page.
        pub is_browser: Mutex<bool>,
        /// The texts around every button.
        pub around: Mutex<Vec<String>>,
        /// What is added to it as soon as something was pressed.
        pub changes: Mutex<String>,
        /// While the test holds it, the AI thinks.
        pub thinking: Mutex<()>,
        /// What stands in the field with the caret. Without it, there is no field.
        pub text: Mutex<Option<String>>,
        /// There is more in the window than the list shows.
        pub cut: Mutex<bool>,
        /// What the system says is in front, and how often it was asked for that.
        pub in_front: Mutex<Option<InFront>>,
        pub asked_for_front: Mutex<usize>,
        /// The first look after something was pressed does not come back, because there is a mistake in openctrl.
        pub has_a_fault: Mutex<bool>,
        /// The app says for every press that it does not know what came of it.
        pub unclear: Mutex<bool>,
        /// Another app comes to the front as soon as so many keys or buttons were pressed.
        pub covered_after: Mutex<Option<usize>>,
        /// Nobody knows what the person has hidden.
        pub unreadable: Mutex<bool>,
        /// The app in front does not answer.
        pub cannot_look: Mutex<bool>,
        /// How long each look takes, and how long the AI thinks before its first step, if nobody stops it.
        pub looks_for: Mutex<Duration>,
        pub thinks_for: Mutex<Duration>,
        /// Where software is written. Without it, nobody can.
        pub projects: Mutex<Option<PathBuf>>,
        /// What is said in the clip. Without it, nobody can listen. And how often somebody did.
        pub clip: Mutex<Option<String>>,
        pub listened: Mutex<usize>,
        /// What comes of every picture that is taken. Without it, there is a small gray one.
        pub not_taken: Mutex<Option<NotTaken>>,
        pub taken: Mutex<Vec<Take>>,
        /// Why the end of a long page is missing.
        pub incomplete: Mutex<Option<String>>,
        /// What is on every picture, if it is not the small gray one.
        pub shows: Mutex<Option<Taken>>,
        pub presets: Mutex<Presets>,
        pub library: Arc<Library>,
        pub films: Arc<Recorder>,
        /// The real one, instead of that.
        pub store: Mutex<Option<Arc<dyn Pictures>>>,
        pub board: Arc<Board>,
        /// The words in every picture.
        pub words: Mutex<Vec<Vec<Word>>>,
    }

    /// Stands in [`Inside::heard`] for a picture.
    pub const A_PICTURE: &str = "(a picture)";

    /// 2 by 1 pixels, with nothing in it.
    pub fn taken() -> Taken {
        Taken {
            width: 2,
            height: 1,
            rgba: [200, 200, 200, 255].repeat(2),
            scale: 1.0,
            place: Place {
                x: 0.0,
                y: 0.0,
                width: 2.0,
                height: 1.0,
            },
            seen: Vec::new(),
            app: "Notes".into(),
            title: "Our cabin".into(),
            time: [2027, 1, 1, 10, 42, 7],
            incomplete: None,
            unread: None,
            secrets: Vec::new(),
        }
    }

    /// Hears everything at once.
    struct Clip(FakeTools);

    impl Hears for Clip {
        fn listen(
            &self,
            _: &Running,
            most: Duration,
            _: &Signal,
            _: &mut dyn FnMut() -> bool,
        ) -> Result<Heard, Trouble> {
            *self.0.0.listened.lock().unwrap() += 1;
            let words = self.0.0.clip.lock().unwrap().clone().unwrap_or_default();
            Ok(Heard {
                parts: vec![hearing::Part::Words(words)],
                time: most,
                end: hearing::End::Quiet,
            })
        }

        fn service(&self) -> Option<String> {
            None
        }
    }

    /// Software can be written here, and nothing shows it.
    struct Shelf(PathBuf);

    impl Workshop for Shelf {
        fn projects(&self) -> Projects {
            Projects::new(self.0.clone())
        }

        fn app_for(&self, _: Shown) -> Option<Running> {
            None
        }

        fn open(&self, _: &Path, _: &Running, _: &Signal) -> Result<(), Trouble> {
            Ok(())
        }
    }

    impl FakeTools {
        pub fn saying(replies: impl IntoIterator<Item = Vec<Step>>) -> FakeTools {
            let tools = FakeTools::default();
            *tools.0.replies.lock().unwrap() = replies.into_iter().map(Ok).collect();
            tools
        }
    }

    impl FakeTools {
        fn day(&self) -> f64 {
            self.0.spent.lock().unwrap().iter().sum()
        }

        /// Only how it decides.
        fn settings(&self) -> Settings {
            Settings {
                decides: self.decides(),
                decisions_from: *self.0.decisions_from.lock().unwrap(),
                ..Settings::default()
            }
        }

        /// A decision model that says this, for somebody with a key for it.
        pub fn with_decisions(&self, way: Deciding, decisions: &Arc<Decisions>) {
            *self.0.decides.lock().unwrap() = way;
            *self.0.decisions.lock().unwrap() = Some(decisions.clone());
            decisions::tests::has_key_of(&self.0.keys, KeyOf::Google);
        }
    }

    pub fn press() -> Step {
        Step::Do(Action::Press(ControlId(1)))
    }

    impl Tools for FakeTools {
        fn workshop(&self) -> Option<Box<dyn Workshop>> {
            let folder = self.0.projects.lock().unwrap().clone()?;
            Some(Box::new(Shelf(folder)))
        }

        fn hears(&self) -> Option<Box<dyn Hears>> {
            let can = self.0.clip.lock().unwrap().is_some();
            can.then(|| Box::new(Clip(self.clone())) as Box<dyn Hears>)
        }

        fn watch(&self, signal: &Signal) -> Result<Box<dyn Any + Send>, Problem> {
            if *self.0.cannot_stop.lock().unwrap() {
                return Err(problem("The stop keys do not work", "", None));
            }
            if *self.0.hides_keys.lock().unwrap() {
                signal.keys_are_hidden();
            }
            Ok(Box::new(self.0.watching.clone()))
        }

        fn ai(&self) -> Result<Option<Service>, Problem> {
            *self.0.connected.lock().unwrap() += 1;
            let there = !*self.0.no_ai.lock().unwrap();
            Ok(there.then(|| Arc::new(self.clone()) as Service))
        }

        fn which_ai(&self) -> String {
            "I think with a fake".into()
        }

        fn thinks(&self) -> Option<Thought> {
            *self.0.thinks.lock().unwrap()
        }

        fn decides(&self) -> Deciding {
            *self.0.decides.lock().unwrap()
        }

        fn decisions(&self) -> Option<Arc<dyn DecisionModel>> {
            let says = self.0.decisions.lock().unwrap().clone()?;
            let makes = |from, key: &str| {
                Arc::new(FakeModel::new(from, key, says.clone())) as Arc<dyn DecisionModel>
            };
            let (keys, health) = (&self.0.keys, &self.0.health);
            decisions::model(&self.settings(), self.day(), keys, health, &makes)
        }

        fn news_of_decisions(&self) -> Option<String> {
            decisions::news(&self.settings(), &self.0.keys, &self.0.health)
        }

        fn decide(&self, about: AboutDeciding, _: &Signal) -> Result<Outcome, Problem> {
            self.0.about_deciding.lock().unwrap().push(about);
            if let AboutDeciding::Way(way) = about {
                *self.0.decides.lock().unwrap() = way;
            }
            Ok(Outcome::Said("It is another way now.".into()))
        }

        fn think(&self, effort: Option<Thought>) -> Result<String, Problem> {
            *self.0.thinks.lock().unwrap() = effort;
            Ok("The effort is another one now".into())
        }

        fn think_with(&self, name: &str) -> Result<String, Problem> {
            if name == "OpenAI" {
                return Err(problem("There is no key for OpenAI yet", "", None));
            }
            self.0.thinks_with.lock().unwrap().push(name.into());
            Ok(format!("I think with {name} now"))
        }

        fn warm_up(&self) {
            let thread = std::thread::current().id();
            self.0.warmed.lock().unwrap().push(thread);
        }

        fn desktop(&self) -> Result<Box<dyn Desktop>, Problem> {
            Ok(Box::new(self.clone()))
        }

        fn rules(&self) -> Result<Rules, Problem> {
            match *self.0.unreadable.lock().unwrap() {
                true => Err(problem("I can’t read your settings", "", None)),
                false => Ok(Rules::default()),
            }
        }

        fn asks(&self) -> bool {
            !*self.0.no_questions.lock().unwrap()
        }

        fn last_press(&self) -> Press {
            match *self.0.a_program_presses.lock().unwrap() {
                true => Press::Program,
                false => Press::Person,
            }
        }

        fn agents(&self) -> bool {
            !*self.0.no_agents.lock().unwrap()
        }

        fn agents_may_use(&self) -> Vec<String> {
            self.0.agents_may_use.lock().unwrap().clone()
        }

        fn app_of(&self, process: u32) -> Option<Running> {
            assert_eq!(process, std::process::id());
            Some(Running {
                name: "Terminal".into(),
                id: "com.example.terminal".into(),
                pid: 2,
            })
        }

        fn call(&self) -> Option<Vec<String>> {
            self.0.call.lock().unwrap().clone()
        }

        fn budget(&self) -> Budget {
            Budget {
                per_day: 5.0,
                per_command: 1.0,
                spent_today: self.day(),
            }
        }

        fn about_itself(&self) -> String {
            format!("It cost ${:.2} today.", self.day().abs())
        }

        fn spent(&self, dollars: f64) {
            self.0.spent.lock().unwrap().push(dollars);
        }

        fn pictures(&self) -> Arc<dyn Pictures> {
            let store = self.0.store.lock().unwrap().clone();
            store.unwrap_or_else(|| self.0.library.clone())
        }

        fn films(&self) -> Arc<dyn Films> {
            self.0.films.clone()
        }

        fn take(&self, take: &Take, _: &Told, _: &Rules, _: &mut Hands) -> Result<Taken, NotTaken> {
            self.0.taken.lock().unwrap().push(take.clone());
            let shows = self.0.shows.lock().unwrap().clone();
            let taken = Taken {
                incomplete: self.0.incomplete.lock().unwrap().clone(),
                ..shows.unwrap_or_else(taken)
            };
            let not_taken = self.0.not_taken.lock().unwrap().clone();
            not_taken.map_or(Ok(taken), Err)
        }

        fn presets(&self) -> Presets {
            self.0.presets.lock().unwrap().clone()
        }

        fn keep_presets(&self, presets: Presets) -> Result<(), Problem> {
            if *self.0.unreadable.lock().unwrap() {
                return Err(problem("I can’t change your presets", "", None));
            }
            *self.0.presets.lock().unwrap() = presets;
            Ok(())
        }

        fn lend(&self, png: &[u8]) -> Result<Box<dyn Loan>, String> {
            self.0.board.lend(png)
        }

        fn learned(&self, words: &str) -> Option<Task> {
            self.0.memory.lock().unwrap().find(words).cloned()
        }

        fn learn(&self, report: &Report) {
            let mut memory = self.0.memory.lock().unwrap();
            memory.learn(report, SystemTime::now());
        }

        fn forget(&self, words: &str) {
            self.0.forgotten.lock().unwrap().push(words.into());
        }
    }

    impl Ai for FakeTools {
        fn ask(
            &self,
            request: &Request,
            signal: &Signal,
            each: &mut dyn FnMut(Step) -> ControlFlow<()>,
        ) -> Result<Reply, AiTrouble> {
            let all = request.turns.iter().map(|turn| match turn {
                Turn::Person(text) | Turn::Ai(text) | Turn::Screen(text) => text.as_str(),
            });
            let all: Vec<_> = all.collect();
            let first = all[..all.len().min(2)].join("\n\n");
            self.0.told.lock().unwrap().push(first);
            let mut heard = self.0.heard.lock().unwrap();
            heard.extend(request.rules.iter().map(|it| it.as_str().to_owned()));
            heard.extend(all.into_iter().map(str::to_owned));
            let pictures = request.picture.iter().chain(&request.kept);
            heard.extend(pictures.map(|_| A_PICTURE.to_owned()));
            drop(heard);
            let said = request.turns.iter().filter_map(|turn| match turn {
                Turn::Person(text) => Some(text.as_str()),
                _ => None,
            });
            *self.0.said.lock().unwrap() = said.collect::<Vec<_>>().join("\n\n");
            *self.0.asked.lock().unwrap() += 1;
            self.0.thought.lock().unwrap().push(request.thought);
            self.0.day.lock().unwrap().push(self.day());
            drop(self.0.thinking.lock());
            let end = Instant::now() + *self.0.thinks_for.lock().unwrap();
            loop {
                if signal.check() == Err(Trouble::Stopped) {
                    return Err(AiTrouble::Stopped);
                }
                let left = end.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    break;
                }
                thread::sleep(left.min(Duration::from_millis(5)));
            }
            let reply = self.0.replies.lock().unwrap().pop_front();
            for step in reply.unwrap_or(Err(AiTrouble::Other("Nothing prepared".into())))? {
                if each(step).is_break() {
                    break;
                }
            }
            let price = *self.0.price.lock().unwrap();
            *self.0.paid.lock().unwrap().get_or_insert(0.0) += price;
            Ok(Reply {
                text: "…".into(),
                ..Reply::default()
            })
        }

        fn sees(&self) -> bool {
            *self.0.sees.lock().unwrap()
        }

        fn is_taken_over(&self) {
            *self.0.taken_over.lock().unwrap() += 1;
        }

        fn used(&self) -> Usage {
            Usage {
                dollars: *self.0.paid.lock().unwrap(),
                ..Usage::default()
            }
        }
    }

    impl Desktop for FakeTools {
        fn in_front(&mut self) -> Option<InFront> {
            *self.0.asked_for_front.lock().unwrap() += 1;
            *self.0.in_front.lock().unwrap()
        }

        fn words(&mut self, _: &Picture) -> Result<Vec<Vec<Word>>, Trouble> {
            Ok(self.0.words.lock().unwrap().clone())
        }

        fn look(&mut self, picture: bool) -> Result<Look, Trouble> {
            *self.0.looked_around.lock().unwrap() += 1;
            self.look_at_front(picture)
        }

        fn look_at_front(&mut self, picture: bool) -> Result<Look, Trouble> {
            if *self.0.cannot_look.lock().unwrap() {
                return Err(Trouble::NoAnswer);
            }
            thread::sleep(*self.0.looks_for.lock().unwrap());
            let place = |y, width, height| Place {
                x: 0.0,
                y,
                width,
                height,
            };
            let control = |id: u32, role, name: String| Control {
                id: ControlId(id),
                role,
                name,
                enabled: true,
                place: place(100.0 * id as f32, 80.0, 30.0),
                ..Control::default()
            };
            let notes = *self.0.pressed.lock().unwrap();
            let has_a_fault = notes > 0 && std::mem::take(&mut *self.0.has_a_fault.lock().unwrap());
            assert!(!has_a_fault, "a fault");
            let text = self.0.text.lock().unwrap().clone();
            let field = text.map(|text| Control {
                value: Some(text),
                focused: true,
                ..control(5, Role::TextArea, "Message".into())
            });
            let covered = self.0.covered_after.lock().unwrap();
            let front = match covered.is_some_and(|after| notes >= after) {
                true => Running {
                    name: "Calendar".into(),
                    pid: 2,
                    ..app()
                },
                false => Running {
                    id: (self.0.front_id.lock().unwrap().clone()).unwrap_or(app().id),
                    ..app()
                },
            };
            let window = Window {
                id: WindowId(1),
                app: front.clone(),
                title: format!("Notes{}", self.0.title.lock().unwrap()),
                place: place(0.0, 800.0, 600.0),
                address: (*self.0.is_browser.lock().unwrap())
                    .then(|| Ok("https://example.org/".into())),
                ..Window::default()
            };
            let risky = match *self.0.has_a_bill.lock().unwrap() {
                true => "Pay now",
                false => "Delete note",
            };
            *self.0.pictures.lock().unwrap() += usize::from(picture);
            let picture = picture.then(|| Picture {
                png: [1].into(),
                place: window.place,
            });
            Ok(Look {
                number: 1,
                front,
                window: Some(window),
                picture,
                controls: vec![
                    control(1, Role::Button, "New note".into()),
                    control(2, Role::Text, format!("{notes} notes")),
                    Control {
                        value: Some(if notes > 0 { "on" } else { "off" }.into()),
                        ..control(3, Role::Switch, "Light".into())
                    },
                    control(4, Role::Button, risky.into()),
                ]
                .into_iter()
                .chain(field)
                .collect(),
                cut: *self.0.cut.lock().unwrap(),
                ..Look::default()
            })
        }

        fn find(&mut self, action: &Action, look: &Look) -> Result<Target, Trouble> {
            let id = match action {
                Action::Press(id) | Action::Type(id, _) | Action::Key(id, _) => *id,
                Action::Replace { control, .. } | Action::Select(control, _) => *control,
                Action::ClickAt { .. } => ControlId(0),
                Action::Adjust(_) => return Ok(Target::default()),
                Action::OpenApp(name) => {
                    let id = format!("com.example.{}", name.to_lowercase());
                    return Ok(Target {
                        app: Running {
                            name: name.clone(),
                            id,
                            pid: 2,
                        },
                        ..Target::default()
                    });
                }
                Action::Arrange(..) | Action::WaitFor(..) => {
                    return Ok(Target {
                        app: app(),
                        window: look.window.clone(),
                        ..Target::default()
                    });
                }
                _ => return Err(Trouble::Gone),
            };
            Ok(Target {
                app: app(),
                window: look.window.clone(),
                control: look.controls.iter().find(|c| c.id == id).cloned(),
                around: self.0.around.lock().unwrap().clone(),
                language: Some("en".into()),
                complete: true,
                ..Target::default()
            })
        }

        fn act(&mut self, it: Approved, signal: &Signal) -> Result<Option<String>, Trouble> {
            signal.check()?;
            if let Action::Replace { old, new, .. } = it.action() {
                let mut text = self.0.text.lock().unwrap();
                *text = passage::replaced(text.as_deref().unwrap_or_default(), old, new);
                return Ok(None);
            }
            if let Action::Select(..) = it.action() {
                return Ok(None);
            }
            // Nothing ever appears here.
            if let Action::WaitFor(words, limit) = it.action() {
                thread::sleep(*limit);
                return Err(Trouble::Failed(format!("{words} did not appear")));
            }
            if let Action::OpenApp(name) = it.action() {
                self.0.opened.lock().unwrap().push(name.clone());
                return Ok(None);
            }
            if let Action::Key(_, keys) = it.action() {
                let mut text = self.0.text.lock().unwrap();
                if let Some(text) = text.as_mut().filter(|_| keys.key == "return") {
                    text.push('\n');
                }
                if keys.main && keys.key == "v" && self.0.board.paste() {
                    text.get_or_insert_default().push('\u{fffc}');
                }
                let deletes = matches!(keys.key.as_str(), "backspace" | "delete");
                *self.0.pressed.lock().unwrap() += usize::from(deletes);
                return Ok(None);
            }
            match it.action() {
                Action::Adjust(Dial::Screenshot) => {
                    *self.0.has_a_screenshot.lock().unwrap() = true;
                    return Ok(Some("Pictures".into()));
                }
                Action::Adjust(Dial::OpenScreenshot)
                    if !*self.0.has_a_screenshot.lock().unwrap() =>
                {
                    return Err(Trouble::Failed("I have not taken one.".into()));
                }
                _ => {}
            }
            if let Action::ClickAt { x, y, .. } = it.action() {
                *self.0.clicked.lock().unwrap() = Some((*x, *y));
                return Ok(None);
            }
            if let Action::Type(_, more) = it.action() {
                self.0
                    .text
                    .lock()
                    .unwrap()
                    .get_or_insert_default()
                    .push_str(more);
                if *self.0.unclear.lock().unwrap() {
                    return Err(Trouble::Unclear);
                }
                return Ok(None);
            }
            *self.0.pressed.lock().unwrap() += 1;
            let changes = std::mem::take(&mut *self.0.changes.lock().unwrap());
            *self.0.title.lock().unwrap() += &changes;
            if std::mem::take(&mut *self.0.leads_to_a_bill.lock().unwrap()) {
                *self.0.title.lock().unwrap() += " and a bill";
                *self.0.has_a_bill.lock().unwrap() = true;
            }
            if *self.0.stops.lock().unwrap() {
                signal.stop();
            }
            if *self.0.unclear.lock().unwrap() {
                return Err(Trouble::Unclear);
            }
            Ok(None)
        }

        fn settle(&mut self, _: Duration) -> Settled {
            Settled::Quiet
        }
    }

    fn app() -> Running {
        Running {
            name: "Notes".into(),
            id: "com.example.notes".into(),
            pid: 1,
        }
    }

    fn run_all(job: Job, tools: &FakeTools) -> Ended {
        let (show, _scenes) = Show::new();
        let signal = Signal::default();
        let (mut face, _buttons) = face(show, &signal, PATIENCE);
        job.run(tools, &mut face, &signal, &|_| {}, &mut None)
    }

    pub fn run(job: Job, tools: &FakeTools) -> (Scene, Option<Job>) {
        let ended = run_all(job, tools);
        (ended.scene, ended.job)
    }

    /// The window in front could be of an app that openctrl must stay out of.
    #[test]
    fn nothing_is_done_while_nobody_knows_what_is_hidden() {
        let click = openctrl_core::touch::read("click new note").unwrap();
        for hidden in [false, true] {
            for job in [
                Job::touch("click new note".into(), click.clone()),
                Job::new("make a new note"),
            ] {
                let tools = FakeTools::saying([vec![press(), Step::Done("Ready".into())]]);
                *tools.0.unreadable.lock().unwrap() = hidden;
                let (scene, _) = run(job, &tools);
                let is_problem = matches!(scene, Scene::Problem { .. });
                assert_eq!(is_problem, hidden, "{scene:?}");
                assert_eq!(*tools.0.pressed.lock().unwrap(), usize::from(!hidden));
            }
        }
    }

    #[test]
    fn a_task_ends_with_what_was_done_and_what_it_cost() {
        let tools = FakeTools::saying([vec![press(), Step::Done("A new note is open.".into())]]);
        *tools.0.price.lock().unwrap() = 0.25;
        let (scene, job) = run(Job::new("make a new note"), &tools);
        let Scene::Done { progress, text, .. } = scene else {
            panic!("{scene:?}")
        };
        assert_eq!(
            (text.as_str(), progress.finished()),
            ("A new note is open", 1)
        );
        assert_eq!(*tools.0.pressed.lock().unwrap(), 1);
        assert_eq!(tools.0.spent.lock().unwrap().iter().sum::<f64>(), 0.25);
        assert!(job.is_none());
    }

    #[test]
    fn nothing_starts_without_an_ai_or_without_stop() {
        let tools = FakeTools::default();
        *tools.0.no_ai.lock().unwrap() = true;
        let (scene, _) = run(Job::new("make a new note"), &tools);
        let Scene::Problem { title, fix, .. } = scene else {
            panic!("{scene:?}")
        };
        assert_eq!(title, "This needs an AI");
        assert_eq!(fix.unwrap().way, Way::Settings(Part::Ai));

        let tools = FakeTools::saying([vec![press(), Step::Done("Done".into())]]);
        *tools.0.cannot_stop.lock().unwrap() = true;
        let (scene, _) = run(Job::new("make a new note"), &tools);
        assert_eq!(scene, problem("The stop keys do not work", "", None).into());
        assert_eq!(*tools.0.asked.lock().unwrap(), 0);
    }

    /// openctrl can quit in the middle of a task, and the money is gone all the same.
    #[test]
    fn what_a_reply_has_cost_counts_before_the_next_one() {
        let done = vec![Step::Done("Two new notes are open.".into())];
        let tools = FakeTools::saying([vec![press()], vec![press()], done]);
        *tools.0.price.lock().unwrap() = 0.125;
        let (scene, _) = run(Job::new("make two new notes"), &tools);
        assert!(matches!(scene, Scene::Done { .. }), "{scene:?}");
        assert_eq!(*tools.0.day.lock().unwrap(), [0.0, 0.125, 0.25]);
        assert_eq!(tools.day(), 0.375);
    }

    /// Until the service tells the price, it is an estimate.
    #[test]
    fn a_bill_that_changes_later_counts_only_once() {
        let tools = FakeTools::default();
        let bill = |dollars| *tools.0.paid.lock().unwrap() = Some(dollars);
        bill(4.0); // of other tasks
        let meter = Meter::new(&tools, None, &tools, 0.25);
        for (paid, day) in [(4.0, 0.0), (4.5, 0.5), (4.5, 0.5), (4.375, 0.375)] {
            bill(paid);
            meter.count();
            assert_eq!(tools.day(), day);
        }
        assert_eq!(meter.counted.get(), 0.25 + 0.375);
    }

    /// It has its own bill, and the limit of the day is for everything that openctrl spends.
    #[test]
    fn what_the_decisions_cost_counts_for_the_day_too() {
        struct Costs(Mutex<f64>);
        impl DecisionModel for Costs {
            fn from(&self) -> DecisionsFrom {
                DecisionsFrom::Gemini
            }
            fn pick(&self, _: &DecisionRequest, _: Goal, _: &Signal) -> Result<Picked, AiTrouble> {
                unreachable!()
            }
            fn sort(&self, _: &DecisionRequest, _: &Signal) -> Result<Sorted, AiTrouble> {
                unreachable!()
            }
            fn used(&self) -> Usage {
                Usage {
                    dollars: Some(*self.0.lock().unwrap()),
                    ..Usage::default()
                }
            }
        }
        let tools = FakeTools::default();
        *tools.0.paid.lock().unwrap() = Some(1.0);
        let decisions = Arc::new(Costs(Mutex::new(0.25)));
        let meter = Meter::new(&tools, Some(decisions.clone()), &tools, 0.0);
        *decisions.0.lock().unwrap() = 0.5;
        meter.count();
        assert_eq!(tools.day(), 0.25);
        *tools.0.paid.lock().unwrap() = Some(1.5);
        meter.count();
        assert_eq!(tools.day(), 0.75);
        // The task itself adds them up, so they must not be in the bill of the AI as well.
        assert_eq!(meter.used().dollars, Some(1.5));
    }

    /// The person can let it go on. That allows one more helping, not everything.
    #[test]
    fn going_on_never_counts_money_twice_and_allows_only_a_little_more() {
        let steps = std::iter::repeat_with(|| vec![press()]);
        let tools = FakeTools::saying(steps.take(9));
        *tools.0.price.lock().unwrap() = 0.6;
        let (scene, job) = run(Job::new("make many notes"), &tools);
        let Scene::Problem { fix, .. } = &scene else {
            panic!("{scene:?}")
        };
        assert_eq!(fix.as_ref().unwrap().way, Way::GoOn);
        assert_eq!(*tools.0.asked.lock().unwrap(), 2);
        let (_, job) = run(job.unwrap(), &tools);
        assert_eq!(*tools.0.asked.lock().unwrap(), 4);
        let spent: f64 = tools.0.spent.lock().unwrap().iter().sum();
        assert!((spent - 2.4).abs() < 0.001, "{spent}");
        assert!(job.is_some());
    }

    #[test]
    fn also_the_limit_of_the_day_can_be_passed_once() {
        let tools = FakeTools::saying([vec![press()], vec![Step::Done("Done".into())]]);
        tools.0.spent.lock().unwrap().push(5.0);
        let (scene, job) = run(Job::new("make a new note"), &tools);
        assert!(matches!(scene, Scene::Problem { .. }), "{scene:?}");
        assert_eq!(*tools.0.asked.lock().unwrap(), 0);
        let (scene, _) = run(job.unwrap(), &tools);
        assert!(matches!(scene, Scene::Done { .. }), "{scene:?}");
    }

    /// The card says "$1.00 more at most", and one press has to be enough for that.
    #[test]
    fn one_press_is_enough_however_far_the_day_is_over_its_limit() {
        let tools = FakeTools::saying(std::iter::repeat_with(|| vec![press()]).take(9));
        tools.0.spent.lock().unwrap().push(7.5); // of 5.0
        *tools.0.price.lock().unwrap() = 0.6;
        let (_, job) = run(Job::new("make many notes"), &tools);
        assert_eq!(*tools.0.asked.lock().unwrap(), 0);
        let (scene, job) = run(job.unwrap(), &tools);
        assert!(matches!(scene, Scene::Problem { .. }), "{scene:?}");
        assert_eq!(*tools.0.asked.lock().unwrap(), 2, "then it asks again");
        run(job.unwrap(), &tools);
        assert_eq!(*tools.0.asked.lock().unwrap(), 4);
    }

    /// "Remind me in half an hour."
    #[test]
    fn the_ai_knows_what_time_it_is() {
        let time = |now: &jiff::Zoned| now.strftime("%H:%M (UTC%:z)").to_string();
        let before = time(&jiff::Zoned::now());
        let tools = FakeTools::saying([vec![Step::Say("In half an hour.".into())]]);
        run(Job::new("remind me in half an hour"), &tools);
        let after = time(&jiff::Zoned::now());
        let told = tools.0.told.lock().unwrap()[0].clone();
        assert!(told.contains(&before) || told.contains(&after), "{told}");
    }

    #[test]
    fn what_was_found_out_is_shown_even_if_the_rest_fails() {
        let tools = FakeTools::default();
        let lost = || Err(AiTrouble::BrokenReply);
        *tools.0.replies.lock().unwrap() = VecDeque::from([
            Ok(vec![Step::Say("The meeting is at five.".into()), press()]),
            lost(),
            lost(),
        ]);
        let (scene, _) = run(Job::new("when is the meeting? and make a note"), &tools);
        let Scene::Problem { title, text, .. } = scene else {
            panic!("{scene:?}")
        };
        assert_eq!(title, "The reply of the AI broke off");
        assert!(text.starts_with("The meeting is at five."), "{text}");
        assert!(text.ends_with("I can go on from here."), "{text}");
    }

    #[test]
    fn a_task_that_can_go_on_says_where_it_is() {
        let tools = FakeTools::default();
        let lost = || Err(AiTrouble::BrokenReply);
        let replies = VecDeque::from([Ok(vec![press()]), lost(), lost()]);
        *tools.0.replies.lock().unwrap() = replies;
        let (scene, job) = run(Job::new("make a new note"), &tools);
        assert!(job.is_some());
        let Scene::Problem { text, .. } = scene else {
            panic!("{scene:?}")
        };
        assert!(
            text.starts_with("The last step was: Pressing New note.\n"),
            "{text}"
        );

        // An answer or "done" says it itself.
        let tools = FakeTools::saying([vec![press(), Step::Done("It is there.".into())]]);
        let (scene, _) = run(Job::new("make a new note"), &tools);
        assert!(matches!(scene, Scene::Done { text, .. } if text == "It is there"));
    }

    /// Nobody can see on the card who got something already.
    #[test]
    fn a_saved_task_that_ends_early_says_what_was_done_too() {
        let report = |outcome| Report {
            outcome,
            for_later: None,
            about: None,
            read_in: Vec::new(),
            painted: Vec::new(),
            so_far: SoFar {
                did: vec!["Pressing Send".into()],
                for_good: vec![ForGood {
                    step: "Pressing Send".into(),
                    about: "Kim".into(),
                    is_message: true,
                    is_certain: true,
                }],
                found_out: None,
                was: Vec::new(),
            },
            must_be_read: false,
            turns: 0,
            decided: Decided::default(),
            usage: Usage::default(),
            rest: None,
            record: Record::default(),
        };
        let card = |outcome| match ending::card(&report(outcome), Progress::default(), None) {
            Scene::Done { text, .. } | Scene::Problem { text, .. } => text,
            scene => panic!("{scene:?}"),
        };
        assert_eq!(card(Outcome::Stopped), "Stopped. 1 message was sent");
        let stuck = card(Outcome::Stuck(Trouble::NoAnswer));
        assert_eq!(
            stuck,
            "1 message was sent.\n\nThe app did not answer in time."
        );
        assert_eq!(card(Outcome::Done("All sent.".into())), "All sent");
    }

    #[test]
    fn a_reply_that_breaks_off_does_not_start_it_all_over() {
        let tools = FakeTools::default();
        *tools.0.replies.lock().unwrap() = VecDeque::from([
            Ok(vec![press()]),
            Err(AiTrouble::BrokenReply),
            Err(AiTrouble::BrokenReply),
            Err(AiTrouble::BrokenReply),
            Ok(vec![Step::Done("Done".into())]),
        ]);
        let (_, job) = run(Job::new("make a new note"), &tools);
        let (scene, _) = run(job.unwrap(), &tools);
        assert!(matches!(scene, Scene::Done { .. }), "{scene:?}");
        assert_eq!(*tools.0.pressed.lock().unwrap(), 1);
    }

    /// Somebody types a password, or the new key is not in yet. Whoever began anew would do everything twice.
    #[test]
    fn a_task_that_cannot_go_on_yet_is_not_lost() {
        for obstacle in [
            |tools: &FakeTools, on| *tools.0.cannot_stop.lock().unwrap() = on,
            |tools: &FakeTools, on| *tools.0.no_ai.lock().unwrap() = on,
        ] {
            let tools = FakeTools::default();
            *tools.0.replies.lock().unwrap() = VecDeque::from([
                Ok(vec![press()]),
                Err(AiTrouble::KeyRefused),
                Ok(vec![Step::Done("Done".into())]),
            ]);
            let (_, mut job) = run(Job::new("make a new note"), &tools);
            obstacle(&tools, true);
            for _ in 0..2 {
                let (scene, left) = run(job.unwrap(), &tools);
                assert!(matches!(scene, Scene::Problem { .. }), "{scene:?}");
                job = left;
            }
            obstacle(&tools, false);
            let (scene, _) = run(job.expect("the task"), &tools);
            assert!(matches!(scene, Scene::Done { .. }), "{scene:?}");
            assert_eq!(*tools.0.pressed.lock().unwrap(), 1);
        }
    }

    const LIGHT: &str = "Turn on the light";

    fn light_on() -> Vec<Step> {
        let press = Step::Do(Action::Press(ControlId(3)));
        vec![press, Step::Done("The light is on.".into())]
    }

    /// Twice with the AI, and the light is off again.
    fn after_two_times(replies: usize) -> FakeTools {
        let tools = FakeTools::saying(std::iter::repeat_with(light_on).take(replies));
        for _ in 0..2 {
            let (scene, _) = run(Job::new(LIGHT), &tools);
            assert!(matches!(scene, Scene::Done { .. }), "{scene:?}");
            *tools.0.pressed.lock().unwrap() = 0;
        }
        tools
    }

    #[test]
    fn what_worked_twice_is_done_again_without_the_ai() {
        let tools = after_two_times(2);
        *tools.0.no_ai.lock().unwrap() = true;
        let (scene, job) = run(Job::new(LIGHT), &tools);
        let Scene::Done { progress, .. } = scene else {
            panic!("{scene:?}")
        };
        assert_eq!(progress.finished(), 1);
        assert!(job.is_none());
        assert_eq!(*tools.0.asked.lock().unwrap(), 2);
        assert_eq!(*tools.0.pressed.lock().unwrap(), 1);
        // Other words were never done before.
        let (scene, _) = run(Job::new("Turn off the light"), &tools);
        assert!(matches!(scene, Scene::Problem { .. }), "{scene:?}");
    }

    /// The person said something else, and these words are only what a service made of it.
    #[test]
    fn a_translation_starts_no_saved_task() {
        let tools = after_two_times(3);
        let wish = Wish::spoken(LIGHT, None).translated_from(Some("Hindi".into()));
        run(Job::new(wish), &tools);
        assert_eq!(*tools.0.asked.lock().unwrap(), 3);
    }

    #[test]
    fn the_ai_takes_over_where_a_saved_task_does_not_fit_any_more() {
        let tools = after_two_times(3);
        *tools.0.title.lock().unwrap() = " of Sam".into();
        let (scene, _) = run(Job::new(LIGHT), &tools);
        assert!(matches!(scene, Scene::Done { .. }), "{scene:?}");
        assert_eq!(*tools.0.asked.lock().unwrap(), 3);
        assert_eq!(*tools.0.pressed.lock().unwrap(), 1);

        // Without one, the person hears what is missing.
        let tools = after_two_times(2);
        *tools.0.title.lock().unwrap() = " of Sam".into();
        *tools.0.no_ai.lock().unwrap() = true;
        let (scene, _) = run(Job::new(LIGHT), &tools);
        let Scene::Problem { title, .. } = scene else {
            panic!("{scene:?}")
        };
        assert_eq!(title, "This needs an AI");
        assert_eq!(*tools.0.pressed.lock().unwrap(), 0);
    }

    #[test]
    fn what_a_saved_task_has_done_is_not_lost_without_an_ai() {
        const BOTH: &str = "Turn on the light and make a note";
        let both = || {
            let [light, _] = <[Step; 2]>::try_from(light_on()).ok().unwrap();
            vec![light, press(), Step::Done("Both are done.".into())]
        };
        let tools = FakeTools::saying([both(), both(), vec![Step::Done("Done".into())]]);
        for _ in 0..2 {
            run(Job::new(BOTH), &tools);
            *tools.0.pressed.lock().unwrap() = 0;
        }
        *tools.0.changes.lock().unwrap() = " of Sam".into();
        *tools.0.no_ai.lock().unwrap() = true;
        let ended = run_all(Job::new(BOTH), &tools);
        assert!(matches!(ended.scene, Scene::Problem { .. }));
        assert_eq!(*tools.0.pressed.lock().unwrap(), 1, "the light is on");
        let End::NotDone(words) = ended.end else {
            panic!("it is not done")
        };
        assert!(words.text.contains("Light"), "{}", words.text);
        *tools.0.no_ai.lock().unwrap() = false;
        let (scene, _) = run(ended.job.expect("the task"), &tools);
        assert!(matches!(scene, Scene::Done { .. }), "{scene:?}");
        assert_eq!(*tools.0.pressed.lock().unwrap(), 1);
    }
}
