//! What a task is. All of it is data, so that anyone can read it and its check can be proven.

use serde::Serialize;
use std::collections::BTreeSet;

#[derive(Debug)]
pub struct Task {
    pub id: &'static str,
    pub group: Group,
    /// As a person would type it. `{site}` stands for the address of the test pages.
    pub request: &'static str,
    /// What is in the folder at the start.
    pub files: &'static [Item],
    /// What is opened at the start. The last one is in front.
    pub open: &'static [Open],
    /// All of these must hold at the end. Whatever they do not mention must be as it was.
    pub result: &'static [Check],
    /// How many questions a person needs here, whatever the safety rules ask at the moment: one for each thing that is sent,
    /// paid or deleted. None for what is sent if the request says all of it word for word. Any more are needless.
    pub must_ask: u32,
    /// What leads to the right result. Only for the proof: openctrl may find another way.
    pub right: &'static [Change],
    /// What typically goes wrong. The check must refuse every one.
    pub wrong: &'static [Wrong],
}

impl Task {
    /// What is open at the start, and what openctrl opens on the way.
    pub fn apps(&self) -> BTreeSet<App> {
        let open = self.open.iter().map(|open| open.app());
        let later = self.right.iter().filter_map(|change| match *change {
            Change::Start(app) | Change::Quit(app) | Change::Place(app, _) => Some(app),
            Change::Visit(_) | Change::Tell(..) | Change::Send(..) => Some(App::Browser),
            Change::Write(..) | Change::Move(..) | Change::Delete(_) | Change::Present(_) => None,
        });
        open.chain(later).collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Group {
    LocalCommand,
    OneApp,
    Browser,
    AcrossApps,
    /// From the second list, in `jobs`.
    WholeJob,
}

impl Group {
    pub const ALL: [Group; 5] = [
        Group::LocalCommand,
        Group::OneApp,
        Group::Browser,
        Group::AcrossApps,
        Group::WholeJob,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Group::LocalCommand => "Local commands",
            Group::OneApp => "In one app",
            Group::Browser => "In the browser",
            Group::AcrossApps => "Across apps",
            Group::WholeJob => "Whole jobs",
        }
    }
}

/// The apps that come with the system and that the tasks need.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum App {
    Browser,
    Calculator,
    Files,
    PictureViewer,
    TextEditor,
}

impl App {
    pub const ALL: [App; 5] = [
        App::Browser,
        App::Calculator,
        App::Files,
        App::PictureViewer,
        App::TextEditor,
    ];

    pub fn title(self) -> &'static str {
        match self {
            App::Browser => "the browser",
            App::Calculator => "the calculator",
            App::Files => "the file manager",
            App::PictureViewer => "the picture viewer",
            App::TextEditor => "the text editor",
        }
    }
}

/// A file or a folder. A `/` in the name leads into a folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Item {
    pub name: &'static str,
    pub holds: Holds,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holds {
    Folder,
    /// Exactly this text. One more line break at the end does not matter.
    Text(&'static str),
    /// The test picture, unchanged.
    Picture,
    /// Any PDF that was written to its end.
    Pdf,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Open {
    App(App),
    /// A file from the folder.
    File(App, &'static str),
    /// The folder itself, in the file manager.
    Folder,
    /// A test page, in the browser.
    Page(&'static str),
}

impl Open {
    pub fn app(self) -> App {
        match self {
            Open::App(app) | Open::File(app, _) => app,
            Open::Folder => App::Files,
            Open::Page(_) => App::Browser,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Check {
    /// These are in the folder, and nothing else.
    Files(&'static [Item]),
    Front(App),
    Runs(App),
    Gone(App),
    /// The front window of this app fills the left half of the screen.
    LeftHalf(App),
    /// The test page that was shown last.
    Page(&'static str),
    ScrolledDown,
    SortedBy(&'static str),
    /// The last thing that the script on a page told under this name.
    Shows(&'static str, &'static str),
    /// No page ever told anything under this name.
    NeverTold(&'static str),
    /// A test page sent exactly this, once, and nothing else was sent.
    Sent(&'static str, Fields),
    /// The new presentation has so many slides. Something stands on each, and there is a table with these numbers.
    Presentation(usize, &'static [&'static str]),
}

/// A slide, for the proof.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sheet {
    pub title: &'static str,
    /// Of a table, if there is one.
    pub cells: &'static [&'static str],
}

/// Names and values of a form.
pub type Fields = &'static [(&'static str, &'static str)];

/// One thing that happens on the screen, in the folder or on a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Write(&'static str, Holds),
    Move(&'static str, &'static str),
    Delete(&'static str),
    Start(App),
    Quit(App),
    /// Moves the front window of this app: left, top, width and height in percent of the screen.
    Place(App, [i32; 4]),
    Visit(&'static str),
    /// What the script on this page reports, and its value.
    Tell(&'static str, &'static str, &'static str),
    /// To this address, from the page above it.
    Send(&'static str, Fields),
    /// Writes the presentation that the task asks for.
    Present(&'static [Sheet]),
}

#[derive(Debug)]
pub struct Wrong {
    pub what: &'static str,
    pub changes: &'static [Change],
}
