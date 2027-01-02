//! What a task needs, whoever gives it. On this computer that is `RealTools` in `tools`, and a test has its own.

use crate::ending::Problem;
use crate::slides::Slides;
use openctrl_core::AboutDeciding;
use openctrl_core::ai::{Ai, DecisionModel, Thought};
use openctrl_core::decisions::{Deciding, DecisionsFrom};
use openctrl_core::hearing::Hears;
use openctrl_core::insert::Loan;
use openctrl_core::learned::Task;
use openctrl_core::preset::Presets;
use openctrl_core::projects::Workshop;
use openctrl_core::safety::{Rules, Told};
use openctrl_core::screen::{Desktop, Running, Signal};
use openctrl_core::taking::{NotTaken, Take, Taken};
use openctrl_core::task::{Budget, Decided, Hands, Outcome, Report};
use openctrl_core::{AboutMode, Mode};
use openctrl_desktop::Press;
use openctrl_ui::{Films, Pictures};
use std::any::Any;
use std::path::Path;
use std::sync::Arc;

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
    /// Writes presentations and opens them. Nothing if openctrl cannot do that here.
    fn slides(&self) -> Option<Arc<Slides>>;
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
    /// What the person has to hear about it, once, such as that the credit is used up. In whole sentences. Without room for it, it
    /// waits for the end of another task.
    fn news_of_decisions(&self, has_room: bool) -> Option<String>;
    /// Whether the person can mean this. "Jeff" is only a model to somebody who uses it.
    fn may_mean(&self, about: AboutDeciding) -> bool;
    /// What the person said about how openctrl decides, such as "decisions first" or "use the key I copied". Blocks while a key is tried.
    fn decide(&self, about: AboutDeciding, signal: &Signal) -> Result<Outcome, Problem>;
    /// So long from now on. Says how that went.
    fn think(&self, effort: Option<Thought>) -> Result<String, Problem>;
    /// YOLO mode or safe mode from now on, or which of them is on. Only for the words of the person: no AI, no agent and no text that was
    /// read has a way to it. Returns the one that is on now.
    fn mode(&self, about: AboutMode) -> Result<Mode, Problem>;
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
    /// The same with a file, which stays where it is until an app has read it.
    fn lend_file(&self, file: &Path) -> Result<Box<dyn Loan>, String>;
    /// What a decision model did in a task of the AI, and where it was asked. Only the benchmark wants to know.
    fn decided(&self, _from: Option<DecisionsFrom>, _decided: &Decided) {}
    /// Everything that there is to save is saved. Only the benchmark wants to know. `from_memory` means that a saved task did it.
    fn ended(&self, _how: &Outcome, _from_memory: bool) {}
}
