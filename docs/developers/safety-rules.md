# The safety rules

**The short answer.** Before every click, key and text, `Rules::judge` looks at the real control that would be reached, not at
what the AI said about it. It answers `Go`, `Ask` or `Never`. The system part of openctrl accepts only the type `Approved`, and
only the rules can make one. So there is one way to the mouse and the keyboard, for everybody: an AI service, a coding agent, a
saved task, a command without an AI, and a test. Before every single input the stop signal and the focus are checked once more.

All rules are in `crates/openctrl-core/src/safety.rs` and `crates/openctrl-core/src/safety/`. They know nothing about the system
or the network, so every one of them is tested without a screen. What the rules mean for a person stands in
[../guide/safety.md](../guide/safety.md). This page is for whoever reads or changes the code of version 0.3.0.

## The way of a step

```text
Action (what the AI wants) + Look (what the AI saw)
   |
   |  Desktop::find              the system says what is really there
   v
Target (what the step would reach now)
   |
   |  Rules::judge(&action, &target, &told)
   v
Verdict::Go(Approved)      Verdict::Ask(Question)          Verdict::Never(why)
   |                          |  the person says yes          |
   |                          |  find and judge again         `-> nothing happens, the AI hears why
   |                          |  the same question comes out
   |                          v
   |                       Question::person_said_yes() -> Approved
   v                          |
   Desktop::act(approved, &signal)
   |  signal, lock, search again, "is it still what was judged?"
   |  before each input: signal, focus, signal
   v
the click or the key
```

## The types that leave no way around

| Type | Why nobody gets around it |
|---|---|
| `safety::Approved` | Its fields are private, and `Desktop::act` accepts nothing else |
| `safety::Question` | It holds the approval that waits. Only `person_said_yes(self)` gives it out, and that uses the question up |
| `screen::Target` | It is filled by the system part from the real control. The AI never gives a name or a role for it |
| `privacy::Masked` | Text that may leave the computer. Its field is private, too, and `ai::Request` is made of nothing else |
| `privacy::MaskedPicture` | The same for a picture. It can only come out of `cover` |
| `screen::Signal` | `stop()` cannot be taken back. A new task gets a new signal |

Two tests watch over `Approved`. An example in its docs is marked `compile_fail`: it tries to make one from outside and must not
compile. `only_this_file_makes_an_approval` reads every file in `src/safety/` and fails if one of them contains the word.

An approval counts for one action on one target. `act` compares both with what `find` found last. If anything differs, the step
ends with `Trouble::Gone`, or with `Trouble::Slow` if the app was too slow to compare everything. Nothing is sent in either case.

## The order of the checks

`Judge::decide` in `safety/judge.rs`:

```rust
pub fn decide(&self) -> Decision {
    self.app()
        .and(|| self.page())
        .and(|| self.charts())
        .and(|| self.own_settings())
        .and(|| self.commands())
        .and(|| self.aim())
        .and(|| self.effect())
}
```

`Decision::and` keeps the stricter of the two. A rule can add something, but never take back what another one found:

- `Never` stays `Never`.
- `Ask` and `Ask` become one question that tells both. The dangerous one leads, otherwise the second.
- `Go` leaves the decision to the next rule.

### 1. `app`: which app is it?

It is checked for the app of the target and for the app of its window, because a dialog can belong to another process.

| What it finds | Answer |
|---|---|
| A window of openctrl | Never |
| The app that the coding agent runs in | Never |
| An app that the person has hidden | Never |
| A password manager, an app for sign-in codes, a wallet | Never |
| A bank, broker or payment service | Never |
| A question of the system about permissions or passwords | Never. Two windows that ask for nothing private can be closed by a person who chooses their button: `Cancel` in the one that restarts the computer, `OK` in a plain message |
| An app for commands, such as a terminal | For a person: judged line by line, see [`commands`](#4-commands). For a coding agent: only looking |
| A tool that manages a whole Windows computer (`[apps: system]`) | Only looking |
| An app that shows another computer | Only looking |
| An encrypted chat or mail app | Goes like any other app while a person is in charge. For a coding agent never, until the person allows it (`Rules::agent`, `ForAgent::messengers`) |
| The box "Run" of Windows | As in a terminal |
| An app that nobody can tell for certain | Ask: `Use “…”?` |

The words for the person, exactly as in `safety/reach.rs`. The last line is no refusal but the text below `Use “…”?`:

```text
openctrl does not touch its own windows.
The app that your coding agent runs in is off limits, so that it cannot approve itself.
You hid this app from openctrl.
openctrl never works in password managers.
openctrl never works in apps for sign-in codes.
openctrl never works in wallets.
openctrl never works in banks, brokers and payment services.
Only you can answer the system’s questions about permissions and passwords.
openctrl does not type or press anything where commands are run.
openctrl changes nothing in the registry and in the tools that manage the whole computer.
openctrl does nothing on another computer, because from here it cannot see what it would press there.
Private messages are closed to coding agents until you allow this app in Settings.
openctrl cannot tell for certain which app this is.
```

"Only looking" means the actions in `Judge::only_looks`: `OpenApp`, `FocusWindow`, `Arrange`, `Adjust`, `Photograph`, `Hover`,
`ShowMenu`, `Scroll`, `ReadText` and `WaitFor`. A terminal and an app that shows another computer can also be closed, after the
question `Quit …?`, and ended by force, after `Force quit …?`.

Apps are known by their id, never by the name they show. A name can lie.

### 2. `page`: which page is it?

| What it finds | Answer |
|---|---|
| A website that the person has hidden | Never: `You hid this website from openctrl.` |
| A website on the lists, such as a bank | As for an app |
| The address of the page cannot be read | Never: `openctrl cannot read the address of this page, so it stays away from it.` |
| A browser extension, or a page of the browser about passwords, privacy or accounts | Never |
| Another page of the browser itself, such as its settings | Ask: `Change something in the browser itself?` |
| The settings of the system about security, privacy, passwords or accounts, or a page that openctrl does not know | Never |
| No window can be told | Ask: `Go on in …?` |

### 3. `charts`

On apps and sites for charts, openctrl draws and works with scripts, but it never trades. The reason in the code: an order that
was heard wrong costs real money, and nobody can take it back. So this is refused there, also if the person asks for it:

- What begins with a word such as "buy" or "sell", in the languages of the list in `safety/charts.rs`.
- What names a broker, or does something to an order or a position, such as "cancel order". Also if only its row says it, or a
  word that is painted at the point of a click.
- A button that agrees, if the texts around it are about a trade.
- A single capital letter, or a text with one, outside of a field.

Looking, opening an address and closing the app stay possible, and so does the window with the settings of an indicator or a
strategy. The rule reads names. A button whose name says nothing of a trade is judged like anywhere else.

### 4. `commands`

Terminals inside editors, the developer tools of browsers, the address field of the file manager of
Windows, and "Open With" for a program that runs commands are refused to a coding agent:
`openctrl does not type or press anything where commands are run.`

For a person, `Judge::command_line` in `safety/shell.rs` judges the line itself, in terminals, too: what is typed, together with what
stands in the line already, and what Return would start.

- `shell/words.rs` takes a line apart: quotes, `;` `&&` `|`, `$( )`, `sudo`, `xargs`, `bash -c`, `powershell -Command` and others.
- `forbidden` refuses passwords, private keys and protection settings.
- `own::reaches_openctrl` refuses what writes into openctrl's own folder or ends it, see below.
- `harms` names what a line does that cannot be taken back, and `Harm::called` the words that order it. "Commit" does not order
  `push`.
- If a program in the terminal asks for a yes, the lines above its question are judged as well.
- After a text from somebody else was read elsewhere, a command goes only if it just looks, is in the person's own words, or if they
  spoke of a terminal, an agent or running something.

A name of a command that is missing in `harm_of` goes without an order. So add one there with a line in `shell/tests.rs`.

**What only safe mode asks about** is in `shell/careful.rs` and the files below it: `deletes.rs`, `sends.rs` and `access.rs`. Nobody
has to order it, so YOLO mode does not change if something is added there.

- `words::everywhere` also looks at what runs on another computer, in a container, out of a package or from a file
  (`words/others.rs`), and at the files that a command writes to. `commands` and `harms` do not, because an order would be needed then.
- A service counts by what it is told: `SERVICES` has the names, and words such as "destroy" and "deploy" say the rest.
- `careful/tests.rs` has two tables: lines that ask, by kind, and lines of every day that never do. Every new name needs a line in
  both.
- The question carries `Needs::is_only_for_safe_mode`. In YOLO mode `Run::verdict` takes such a step for one like any other.

**openctrl's own settings and program** are closed in both modes, because the mode stands in that file. Reading is free.

- `safety/own/paths.rs` tells how close a path comes to them (`Near`): with `~`, variables, `..`, stars, brackets, other names of the
  same disk, and the folders of all three systems. Whoever moves the settings of the app changes `SETTINGS` there.
- `safety/shell/own.rs` goes through a line and the lines above it: in which folder it runs, what its variables hold, and which
  command gives names of files to the next one. `own/finds.rs` is about searches, `own/ends.rs` about ending and uninstalling.
- `Judge::own_settings` in `safety/own.rs` has the same for an editor, a file window, a dialog and the list of running programs. It
  counts before `commands`.
- `safety/own/tests.rs` has two tables here, too: lines that stay closed, and lines that must not be.

Deleting `~` or `/` stays what it was: it needs an order, and safe mode asks.

### 5. `aim`

A click on a whole window, page or bar would hit whatever lies in its middle. So it is refused:
`This is a whole window, page or bar. A click would hit whatever lies in its middle. Choose something in it.`

### 6. `effect`: what would it do?

`effect` is a `match` over every `Action` without a catch-all. A new action does not compile until somebody has decided about it.

| Action | Rule |
|---|---|
| `OpenApp`, `OpenFolder`, `FocusWindow`, `Hover`, `ShowMenu`, `Arrange`, `Scroll`, `WaitFor` | Go |
| `Adjust` | Go. Screenshots for a coding agent ask. After a foreign text, dark mode and the volume can ask |
| `Photograph` | Go for a person. For a coding agent it asks: `Save a picture of “…”?` |
| `CloseApp` | `press.rs`: Go. `Close without saving?` if the title or a text says that something is not saved |
| `EndApp` | `press.rs`: always asks, `Force quit …?`. Never for Finder and the file manager of Windows |
| `OpenUrl` | `Judge::open`, see below |
| `Press`, `Also`, `Menu`, `DoubleClick` | `press.rs`: what the name of the control and the texts around it say |
| `DoubleClick`, `ClickAt` twice, buttons called "Open" | `opening.rs` as well: whether it would start a program |
| `RightClick` | Go, unless nothing is there |
| `ClickAt`, `DragAt`, `Draw` | `draw.rs`: only where an app paints something itself, or where the point has a known name |
| `Drag` | `press.rs`: what a drop there sets off, such as an upload. Into the bin it deletes, whatever the bin is called (`bins.rs`) |
| `ReadText`, `Select` | Go, but never in a field for a password or a code: `openctrl does not read passwords.` `Select` without a known control asks `Select something here?` |
| `Type`, `SetValue`, `Replace` | `typing.rs`: where it goes, whether a line break sends it, if it is a formula, what it replaces |
| `Key` | `typing/keys.rs`: judged as what it sets off, such as the button that Return presses or the menu item behind a shortcut |

### What a button does

`meaning.rs` reads the name of a control. It first makes it plain: invisible signs, letters from other alphabets that look alike,
spaces between letters and capitals are removed, so "D e l e t e" and "delete" are the same. Then it looks for words from its
lists. The result is a `Meaning`.

| `Meaning` | Example | What follows |
|---|---|---|
| `Does(Kind)` | "Delete", "Send" | A question of that kind |
| `Replies` | "Reply" | The texts around it tell whether it opens or sends |
| `Agrees` | "Yes", "Continue" | The texts around it decide. Without a hint it asks |
| `Goes` | "OK", "Next" | The texts around it decide. Without a hint it goes |
| `Works` | "Save", "Open" | Goes, unless the texts around it warn |
| `Closes` | "Close", "Quit" | Asks if something would be lost |
| `Refuses`, `Harmless` | "Cancel", "Zoom in" | Goes |
| `Unknown`, `NotEnglish`, `Nameless` | A word nobody knows | Asks where it could commit something, such as in a dialog or a form |

These are the kinds, with the question if there is no better name for it, the button for yes, and whether the button is red:

| `Kind` | Question | Yes | Danger |
|---|---|---|---|
| `Pay` | `Pay?` | `Pay` | yes |
| `Buy` | `Buy this?` | `Buy` | yes |
| `Delete` | `Delete this?` | `Delete` | yes |
| `Uninstall` | `Uninstall this?` | `Uninstall` | yes |
| `Discard` | `Go on without saving?` | `Don’t save` | yes |
| `Replace` | `Replace what is there?` | `Replace` | yes |
| `Cancel` | `Cancel this?` | `Cancel it` | yes |
| `Share` | `Share this?` | `Share` | yes |
| `Upload` | `Upload this?` | `Upload` | yes |
| `Allow` | `Allow this?` | `Allow` | no |
| `Install` | `Install this?` | `Install` | no |
| `Run` | `Run this program?` | `Run` | yes |
| `Inside` | `Start the programs inside this document?` | `Start them` | yes |
| `Power` | `Switch this off?` | `Go on` | yes |
| `SignOut` | `Sign out?` | `Sign out` | no |
| `Send` | `Send this?` | `Send` | no |
| `Sign` | `Sign this?` | `Sign` | yes |
| `Final` | `Go on? It cannot be undone.` | `Go on` | yes |

### Opening an address

1. A hidden or forbidden site stays closed, whoever asks.
2. A site that the person agreed to in this task opens without another question, unless the address carries something along.
3. If the address holds a private value that openctrl filled in, it asks where that value goes, unless the person named the site.
4. Where a well-known site only looks something up, such as the search of a shop, a map or the weather, it opens without a question
   for a person. `safety/looking_up.rs` lists the sites and the parts of them. A private value never goes there.
   Of a browser's own pages, its downloads, history, bookmarks, a new tab and most settings can be typed as an address
   (`is_own_page` in `safety/typing/addresses.rs`). Its flags, extensions, passwords and everything that acts at once cannot.
5. An address that does something by being opened, such as `/logout`, `/posts/12/delete` or `?confirm=1`, is asked about in safe mode,
   whoever ordered it (`safety/leads_to.rs`). In YOLO mode it opens like any other.
6. For a coding agent every other site asks.
7. After a foreign text was read, a site that the person did not name asks. So does one with more behind the host than they said,
   unless they spoke of the site and what stands there are their own words.
7. A host with letters that can look like others (`xn--`) asks, unless the person named it.

Everything else opens. An address "carries something along" if it has a `?` or a `#` or more than 200 letters, or if it tells a
site something that it did not show itself (`safety/visited.rs`).

## What the rules know about the request

`Told` is what openctrl knows about the task. Rules use it to leave out a question that nobody needs, or to ask one more.

| Field | What it is for |
|---|---|
| `words` | The own words of the person. `None` for a coding agent. Then no request can allow anything, and whoever wants no questions has allowed it with the switch for agents |
| `english` | A translation. It can add a doubt but no permission, because the person has not seen it |
| `read_foreign_text`, `read_in` | A text from the web, a mail, a chat or a document was read, and where. That makes it stricter |
| `read_others` | The same without the slides of openctrl itself and without earlier tasks. Only for slides |
| `agreed_sites`, `agreed_to_type`, `agreed_keys`, `allowed` | What the person said yes to during this task |
| `agreed_to_delete` | What they just agreed to delete, in case the app asks the same once more. Only until the next input |
| `began_in`, `said_to` | What was in front when they began |
| `gave` | What they added or answered, and where |
| `fills_in_secret`, `boxes` | The text holds a private value that was put in for the AI |
| `written_there` | What the computer recognized at a point of a picture |
| `strangers` | Addresses that were typed after a foreign text and that the person never named |
| `conversation`, `sent` | How many messages went out, and whether the next one goes to somebody else |
| `visited` | What the sites know already, so that an address tells them nothing new |
| `chose_it`, `points_there` | The person chose exactly this by its number or its whole name |

A translation is believed in one case: that the person wants a drawing, or wants something listened to. That allows nothing else.

In `Told::default()` there are no words of a person. So nothing counts as ordered.

### Slides that were ordered

No key is pressed for a presentation, so no rule about buttons sees it. `task/slides.rs` asks `Told` instead:

- Before this task has read a foreign text, and for a coding agent, slides are always written. `read_others` says that, and not
  `read_foreign_text`: what an earlier task has read does not count here, and neither do the slides that openctrl wrote itself, as long
  as nobody has changed the file. For every other rule they do.
- **A new one** (`Run::may_make` in `task/slides/allowed.rs`): the own words have to order slides (`wants_slides` in `safety/slides.rs`),
  this task has written some already, or the words name slides and speak of making, and nothing says no, later or somebody else
  (`may_mean_slides` in `safety/slides/about.rs`). Or they want something made that nobody knows, such as with an app that is not here,
  and the name or the first title says a word of theirs. What could come of a mistake is a new file in Documents.
- **One that is there** (`Run::may_change`): this task has made it, or the person speaks of it. That is a word of its name, or words
  about slides while it is the one meant without a name: the one that this task worked on last, the one in front, or the newest. For
  "make it shorter" it has to be in front, or ordered just before. An order for a new one allows nothing about the others.
- A window counts as such a presentation only if its app is one that shows presentations. A page can have any title.
- Whoever says the name of a presentation app that is installed means a presentation as well, also in two words or in Indian letters
  (`indian/sounds.rs`). The names come from the system (`Presenter::names_of_apps`), and no list of them stands in the code. "P p t" and
  "present station", as speech to text writes them, count as well (`safety/slides/heard.rs`).

What was hidden from the AI goes into the file only if the person gave it, or if it stood in this presentation before. What it was is kept
along with the slides (`Presentation::private`), because on a slide nothing says any more that "tulip" is a password. Every later task
gives it to its `Masker` before the AI reads the slides, and before it sees the window that shows them.

A change names slides by their numbers. So `Shelf` keeps how the AI saw them last. If the person has changed them through openctrl since,
nothing is done, and the AI gets the new ones.

### The first risky step, and every one after it

If a person says "send it to Sam", that is their order for one press on "Send". It counts once:

- `Run::verdict` in `task/step/attempt.rs` judges a risky step twice: with what the person said, and as if nobody had said anything.
- Only for the first risky step of a task the milder answer counts. Before a later one, what the request names may have happened
  already with another button. So the strict answer counts.
- A step of a saved task that needed a yes needs one every time.
- In safe mode the order is what the question is about, and not the answer to it. So `asked_anyway` in `safety/sensitive.rs` judges once
  more without the order, and the person is asked if that is one of the four kinds.

## Questions

`Question` holds everything that the bar shows.

| Field | Meaning |
|---|---|
| `title`, `about` | `Delete 3 files?`, and the exact words or things it is about |
| `yes`, `no` | The buttons, such as `Delete` and `Don’t delete` |
| `danger` | It destroys or costs something. No key presses yes by accident |
| `harmless` | A yes only does what the person could have said as a command. Then a plain spoken "yes" is enough |

For a question that is not harmless, a spoken yes needs the number that only the question shows. A video that plays in the room
could say yes, but it cannot see the number (`ByVoice::WithNumber` in `answer.rs`).

After a yes everything is looked up again, because seconds went by. If another question comes out, or the same one about something
else, the yes does not count: `It changed while the person was asked, so their yes does not count for it any more.` Clocks, "is
typing" and new mail in the title are left out of that comparison (`task/same.rs`).

No answer within 10 minutes counts as no.

### The two modes

`Mode` (`mode.rs`) is the one switch for who is asked, and it counts for everybody: for the person, a saved task and a coding agent. It is
kept as `asks` in the settings, see [../reference/settings-file.md](../reference/settings-file.md). The rules are the same in both. Only
what becomes of an `Ask` differs, and one function decides that, `Question::settled`:

| | YOLO mode, the standard | Safe mode |
|---|---|---|
| The step is none of the four kinds | `Question::unasked` answers | `Question::unasked` answers |
| It sends, pays, deletes or changes access | `Question::unasked` answers | The person is asked, once |
| `Never` | `Never` | `Never` |

`Question::sensitive` (`safety/sensitive.rs`) says which of the four kinds a question is about:

- **What the step does** decides first (`Act` and its `Kind`). A list that only opens, an answer that nobody has written yet, hanging up,
  and "Replace" in the search of a text are none.
- **"Save", "Accept" and "Extend" say little**, so what stands beside them counts (`beside.rs` and the files below it): a role, a new
  password, guests, an invitation, a price. These rules use `counts_as`, so safe mode asks, and YOLO mode needs no order for them.
  The same goes for money that a name does not speak of, such as "Request ride" beside a price (`sensitive/cost.rs`).
- **For a button that nobody can read**, the texts around it decide (`sensitive/around.rs`): a total, a message that is ready to go, a
  dialog that deletes. The question then says what openctrl cannot read. Of texts in other languages only a sentence counts, and
  only if it asks or says what will happen (`foreign/told.rs`). A no and the everyday words (`foreign/everyday.rs`) never ask.
- **Everything else is none.** Whoever is asked about everything says yes without reading.

`Question::wording` has the words for the person: what will happen, to whom and how much. If nobody can read the button, the title
and the button for yes have the verb of the kind. The no always has the verb of the yes. `tables.rs`, `ways_around.rs`,
`sensitive/tests.rs` and the tables of everyday clicks in `sensitive/clicks/` hold both sides: nothing that sends, pays, deletes or changes access may fall out, and nothing else may ask.

Nothing is asked twice, and a no holds. `task/answers.rs` keeps both:

- **The app asks back.** "Place this order?" after a yes to "Place order" is the same thing (`sensitive/same.rs`). It is not if the dialog
  shows another sum, another name or more than before.
- **Typed, then sent off.** A command in a terminal is asked about when it is typed, and its Return is not.
- **Nothing of it was done**, because the app was too slow or the keyboard was elsewhere. Then the same yes counts for another minute.
- **After a no** the AI hears it and goes on with the rest. If it comes back with the same step, nobody is asked again. After two times
  without anything else between them, the task ends. New words of the person lift the no.
- **At the end** the person hears what was left out: `Left out, because you said no: …`


For a coding agent, a press on the button has to come from a hand: `press::last_press` must say that a keyboard, a mouse or a touchpad of
the person was pressed within the last second. A click that a program sends does not count, and the card says so.

A spoken yes counts for an agent as well, because somebody without a hand could not use safe mode otherwise. The bar says through
`Engine::choose_aloud` that it heard the answer itself. How much it takes stands in `ByVoice`:

- `Clearly`, for all questions of the rules: a word that can mean nothing else. "Okay" gives `Said::Unclear`, and the card asks for a yes
  or a no.
- `Plainly`, for `Let “{name}” go on?` after a stop and for the questions of the AI.
- While the computer plays sound, the bar makes `WithNumber` of both, and `Never` after two wrong numbers. In silence, a yes counts
  again.

### Without a question

In YOLO mode, and in safe mode for everything that is none of the four kinds, `Question::unasked(&Told)` decides from the words of the
person.

- `Unasked::Goes`: they asked for this. It happens.
- `Unasked::LeftOut(why)`: they did not. It is left out, and they are told how to order it:
  `Left out, because you did not ask for it: Delete “Budget”. Say “…”, and openctrl does it.`

**One rule counts in both modes.** `Reach::elsewhere` in `safety/elsewhere.rs` says whether a step is certainly meant for
another room, person or file than this one, and then `task/step/attempt.rs` leaves it out before anybody is asked. It sees what
`Judge` does not: the whole list of the page, because only that shows whether the one who was named stands somewhere else. It also
looks at switches, for which the rules ask nothing. `elsewhere/order.rs` reads the request. It gives up at every word that it does not
know as harmless, and then the step goes its usual way. So whoever adds a word there makes openctrl hold back more: write the
sentence that must still work into `nothing_is_held_back_while_it_is_not_certain` first. The rooms are in `elsewhere/rooms.rs`, and
`elsewhere/places.rs` finds the room of a thing by its place, if neither its row nor its name says it. Pages that nobody can read for
certain are in `elsewhere/tests/unclear.rs`. Commands without an AI (`local.rs`) do not go through it.

**For a coding agent, every such `Ask` goes.** Nobody knows there what the person said (`Told::words` is `None`), so nothing can be left
out because they did not ask for it. The owner decided on 2027-01-01 that one switch counts for everybody. So for an agent in YOLO mode
the rules hold back only what they answer with `Never`. Whoever changes a rule from `Never` to `Ask` opens it for every agent.

There is one exception, in both modes, `Question::shows_what_is_closed`: a picture of the whole screen is left out. The file shows
uncovered what the rules answer with `Never`, such as a password manager, and most agents can open it. A picture of one app is judged
by that app.

A prompt to another AI is one more way to order a message. `Judge::their_ai` in `safety/prompts.rs` finds out whether an AI answers in
this place (`assistants` in `places.txt` and `places-windows.txt`) and whether the person named it or was there. `Act::is_a_prompt`
then lets a plain "Send" through, unless the request holds it back.

Questions of the AI itself are judged by `task/questions.rs`, and not by its words alone: `needs_the_person` lets one through only
if it asks for something that the person alone knows (which, who, when, a number) or offers two or more things. The order counts:

1. Codes, passwords, sign-ins and what only a hand can do are always the person's (`is_theirs`).
2. Where a text goes, with which app, what its file is called, how it is to be, whether it is good and how to go on is up to the AI
   (`questions/text.rs`), also with things to choose from. Only "Go on?" with two names is about the names.
3. A choice such as "Paste it" is a way to go on and no thing. Once a text was ordered, so is everything that begins with a verb for
   writing, showing or saving. Half a sentence behind "or" is no thing either.
4. While nothing of an ordered story is typed, no question about it gets through, whatever its words are (`Run::is_for_them` in
   `task/run/ending.rs`). Only the first point and which of two people they mean do (`is_about_them`). Twice at most: an AI that asks
   a third time may have a reason that openctrl does not see.
5. Everything that it does not recognise stays with the AI, which hears that it may ask for just the thing that it lacks.

Whether a text was ordered says `Told::wanted` (`safety/writing.rs`): none, a story, or another text, whose facts only the person
knows. "Write a poem and read it to me" is none, and "make it longer" is none if the text before stood only in an answer
(`Rest::wanted`, `earlier::was_only_told`). `task/drafts.rs` holds an answer back while the ordered text is nowhere: `Drafts` counts
what was typed, without searches and addresses, and a message that went out is the text. At most twice, and an AI that gives the same
answer again is believed at once. If the person orders another text while the task runs, the count begins anew.

A presentation is handled like a story (`Wanted::Slides`), and in both modes, because it sends, pays and deletes nothing. It is missing
until a portion without `more` is written, and the count begins anew after each portion. How many slides, the look and the audience are
up to the AI also after that (`task/questions/slides.rs`). What it is to be about is a question for the person only if they have not
said it. Where the words do not say that slides were ordered, what the AI does can (`task/slides/signs.rs`): it asks how many slides, it
has written some, or its answer lists them. For a change of slides that are there, only the words of a question count, and no answer is
held back: what somebody else made is changed in its app.

Nobody knows what the person of a coding agent ordered, so there a question that speaks of slides is judged by its words. For ten
minutes after the agent has written slides, so are questions about the look, whether it is good and whether to go on. Somebody who wants
no questions is never asked by an agent about style, color scheme, length or audience (`asks_for_the_looks`).

To make that possible, every question of openctrl carries `Needs`:

| Field | Meaning |
|---|---|
| `acts` | What the step does and what the person has to have ordered |
| `gives_away` | A yes could pass something private to whoever wrote a text that was read |
| `led` | A text that was read may have asked for this change |
| `is_message` | It sends what stands in a message window |
| `is_line_by_line` | Each line of the text would be a message of its own |
| `is_draft` | It only replaces a text that nobody has sent |

More limits hold: the same payment is never made twice in a task, the same deed is not repeated while nothing has
changed, and a conversation ends after 10 messages without the person. `Never` stays `Never`.

Whether two deeds are the same says `task/done.rs`. The title, the boxes that are ticked and all texts around have to be equal. Only a
clock may have gone on, by as much as time has passed (`clock.rs`). A page that loads again and lets its clock begin anew is another
page for it. So is one that writes each number of a clock as a text of its own, as far as it is no payment.

For a coding agent they differ, because its visit can last for hours and it can be started anew (`task/done.rs`,
`task/no_questions.rs`, `engine/agents.rs`):

- What was done goes from one visit to the next (`Done`), so it counts for every agent, also after an hour and after a new start.
  openctrl keeps that in memory, for a day at most, and forgets it when it is closed.
- The same payment is not made again for that day, also one that a person allowed by hand. Only words such as "pay it again" lift
  that, and not "pay the gas bill too".
- The same deed is not repeated while nothing has changed on the screen.
- If an agent did not hear an answer, `Visit::was_cut_off` keeps what stood in it for the next one.
- The limit of 10 messages does not hold, because nobody knows with whom the agent is to talk.
- A stop of the person is remembered by the name of the agent, until they let it go on or openctrl is closed.
- The agent gets other words than the AI of openctrl (`Hints`), because it is not the person and cannot order the step itself.

### What a decision model picked

A decision model chooses a name from a list and understands nothing else. So its press has to pass the rules like every other step,
and then one more, which can only say no. `Run::is_for_a_decision` in `task/step/attempt.rs` asks all of this about the real control,
after `find` and before `act`:

| What | Why |
|---|---|
| The usual verdict is `Go`, and nothing in it is risky | Nobody is ever asked because of it |
| `Rules::judge` says `Go` once more, as if the person had ordered nothing and a text from elsewhere had been read | The order is no reason for it, and a page could have planted the name |
| `Reach::seems_elsewhere` in `safety/elsewhere.rs` finds no other room and no other file | Of something similar it may be sure |
| `may_be_picked` in `safety/picked.rs` | What follows |

`may_be_picked` lets pass only a press on a button, a link, a tab, a picture or an entry of a list that leads on, opens or shows
something. It keeps back:

- **every button, link, picture and menu item whose name is not known to lead on.** What such a button does can only be told from its
  name, and somebody invents a new one every day. So `safety/leads.rs` lists the words that open, show, arrange or play something, and
  one other word in the name is enough for the AI: "Next page", "Sort by date" and "Show all photos" pass, and "Reply", "Rotate left",
  "Flatten", "trash.fill" and "Kitchen" do not. The same holds for check boxes, radio buttons and menus that only filter;
- what sends, pays, deletes, accepts, buys, signs in or sets something, also where the other rules are content with an order, and the
  same words in other languages when they are written in plain letters, such as "Bhejo" and "Akzeptieren" (`SETS` in `foreign.rs`);
- an entry of a list or a tab may have any other name, because it opens what it is called. It is kept back if it can be switched, such
  as "Living room light", if it is on or off, and if a longer name begins with an order, such as "Delete this contact and all messages".
  In the settings, a longer name may hold no such word at all;
- switches and sliders everywhere, and check boxes, radio buttons and menus in settings and in forms;
- a name that is empty, disguised or in a language that the rules do not know, and every price, also "Rs. 499" and "12 credits";
- every button in a window that shows a price, and everything in one that shows a total, in a dialog that asks something, in a list
  that was cut, and where a part of the window could not be read.

The same questions are asked about the list before the press begins, so the bar shows no step that the rules would only stop. What
is kept back leaves no trace: no note, no question, and the AI gets the order as if nobody had picked anything (`Fate::HeldBack`).
It is the same with questions and without.

**Whoever adds a word that does harm** adds it to the words in `meaning.rs`, and this rule knows it, too. Only what is fine after an
order, and still not for a decision model, belongs into `DOES_MORE` in `picked.rs`. **Whoever adds a word to `leads.rs`** makes more
names free, so it may do no harm beside each of the others: "up" is missing there because of "Back up".

## The stop signal and the focus

- **No task without proof.** Before a task, `StopWatch::prove(500 ms)` sends openctrl itself a harmless event that is marked, and
  waits until its own watcher has seen it. If that fails, the task does not start: `I could not notice when you press Esc`, or
  `A password is being typed …` while the system hides all keys.
- **A recording goes on without that proof,** because its buttons and "stop recording" end it as well. But its sign names Esc only
  if the keys arrive (`arrive` in `films/desk.rs`).
- **No work while Esc could not stop it.** As long as a Mac hides the keys, the task pauses (`watch_on` in `stop.rs`,
  `Signal::keys_are_hidden`). That ends by itself when the field is left, but not if the person said "wait" meanwhile. "Go on" lets it
  work all the same until the next such field. A coding agent does not wait longer than its call may take (`KEYS_HIDDEN`).
- **Esc twice within 600 ms** stops. So do the Stop button and the word "stop".
- **The mouse** pauses nothing. The owner changed that on 2027-01-01. So no input may rely on a pointer that stays where it is: a
  press carries its own place, and what needs the real pointer waits a moment for the hand first (`hands.rs` in
  `openctrl-desktop`). The person's own mouse and keys are never held back.
- **Before every input** the order is: signal, focus, signal. The second look at the signal is there because the check of the
  focus takes a moment, and stop has to win.
- **The focus** is checked because windows come to the front by themselves. If something else has it, the step ends with
  `Trouble::LostFocus`, and nothing more is typed. That always means that nothing was done, and so does `Trouble::Held`, if they hold
  down a key or a button. If a part of it was, it is `Trouble::Unclear`. Only because of that may two places bring the window back and
  begin the step anew, if it was the person who went away: `task/back.rs` for a task and an agent, and `own_window.rs` for the work
  without an AI, which is the picture of a long page and "insert it".
- **A window of openctrl itself is in front,** such as the one for cutting a video. Every look goes past it, so the app below counts as
  the one in front, and `give_way` in `act.rs` brings it there before the first input. If the person types, clicks or holds something
  in openctrl's window at that moment, it waits for a gap of half a second (`until_they_pause` in `hands.rs`). Without one it is
  `Trouble::LostFocus`, and the two places above wait for their hands.
- **A finished file opens in front of everything else:** a presentation, the folder of a project or its page. No key goes there, and
  still the rest of their word would. So `hands_over` in `task/offscreen.rs` waits for the same gap as a step that brings a window to
  the front (`task/back.rs`), and so does the way back of a presentation (`may_come_up`). Without one the file stays closed. Whatever
  opens something without a step has to ask one of these two.
- **The person works in the same window.** If they clicked or typed there since the AI last saw it, no text is written or pasted and
  nothing is sent, paid or deleted before the AI has looked again (`task/beside.rs`). Otherwise an order that they have just placed
  themselves would be placed twice.
- **"Insert it" has no AI that could look.** So directly before the key, `insert.rs` itself looks again if the person has used the
  window or was away. If the title is another one by then, or if they used it and other things stand there, nothing is pasted, and
  the clipboard is as it was. What they wrote into a field does not count, because that is most often the same document. A chat app
  that has the same title for everybody is not noticed if they only used keys before the window came back.
- **The file of a video can take minutes.** So `engine/filming/handing.rs` finds the place first (`Place::find`), then makes the file,
  and looks at the same window again before it lends anything (`Place::look_again`). It asks for the rules once more as well, because
  the person may have changed the settings meanwhile. If the video was changed or something else was copied, it ends before it
  takes the window of the person away.
- **A lock of the computer** stops every look and every step (`Trouble::Locked`) until it is open again.

What cannot be done: a key press that is already on its way when another window jumps to the front cannot be called back. On
Windows at most 20 letters are on their way to a field, and at most 4 to one that does not say what is in it. On a Mac the events
go to one process. A text that is pasted is one key, so there it is the whole part (`in_one_piece` in `seen/typed.rs`).

Some apps on Windows paint their page themselves, and nobody says there when the focus moves (`Sign::OnlyContent` in
`windows/input/letters.rs`). In these, at most 4 letters are on their way, and the field has to show each of them. Return and Tab
only go out directly behind such letters. Every other key, a text over the clipboard, a password and a date are refused.

If something was sent and nobody knows what came of it, the answer is `Trouble::Unclear`. Such a step is never tried again by
openctrl itself.

## Masking

`Masker` in `crates/openctrl-core/src/privacy.rs` hides what is private in every text before it leaves the computer. Each task has
its own.

| Kind | Placeholder | What it finds |
|---|---|---|
| `Key` | `HIDDEN_KEY_1_KQXTBM` | API keys and tokens by their form, private key blocks, passwords in addresses |
| `Password` | `HIDDEN_PASSWORD_…` | What stands next to a word for it, or below such a heading |
| `Card` | `HIDDEN_CARD_…` | Card numbers with a valid check digit |
| `Account` | `HIDDEN_ACCOUNT_…` | Bank accounts |
| `Id` | `HIDDEN_ID_…` | Numbers of the state and of documents |
| `Code` | `HIDDEN_CODE_…` | One-time codes and PINs |
| `Text` | `HIDDEN_TEXT_…` | A text that only looks like a placeholder |

The last six letters are the mark of the task. No page can know them, so no page can write a placeholder that counts.

- **The same value gets the same placeholder**, so the AI can still tell two of them apart.
- **Text is masked before it is cut**, because nobody recognizes half a card number.
- **Only own values are filled in again.** `Masker::fill_in` puts back a value only if the person wrote it themselves. One that
  only the screen showed is never typed anywhere. The AI hears:
  `Nothing was typed. openctrl fills in a private value only if the person gave it, …`
- **Where it is filled in, is judged.** The rule `fill_in` asks if the person did not name that app or site.
- **Pictures** are read by the text recognizer of the system. The words go through the same rules, and everything private is
  painted over. A control of at most 60 points in height is covered as a whole. A number of at least 12 signs, 8 of them real
  digits, is always covered, because one digit that was read wrong would hide it from the other rules. If it is not certain that
  all is covered, the AI gets no picture.
- **Logs** never get such a text. `Debug` of `Masked` prints only its size.

What is hidden from an AI and what is not stands in [../guide/privacy.md](../guide/privacy.md).

## Pictures and videos of the person

From 0.4.0. They are for the person alone, so nothing in them is masked. Only what an AI hears about one is, as everywhere. Three
rules hold:

- **What may be in one.** `Rules::hides` (`safety/hiding.rs`) says why a window may be in no picture: openctrl's own windows,
  password managers, banks, brokers, browser pages about passwords, and what the person hid. It asks the same checks `app` and
  `page` as every step, so a new place on a list counts here by itself. `hides_in_background` is for a window behind others, and
  `film::must_be_silent` for the sound of an app. Pictures ask in `taking/seen.rs`, recordings in `film/guard.rs`.
- **Who may use one.** Only the person. No step takes, opens or changes one, and `make_slides` and `change_slides` put the newest one on a
  slide only for the AI that works for their own words (`prepares` in `task/slides.rs`). A coding agent hears why not.
- **Who may begin a recording.** Only the person's own word or click. There is no step for it, and `Films::begin` asks for a
  `film::Asker`. The tests `no_step_of_an_ai_begins_one`, `no_saved_task_begins_one` and `no_agent_begins_a_recording` in
  `openctrl/src/engine` hold that, and `nothing_records_without_a_sign` in `openctrl/src/films/tests.rs` that nobody is recorded
  without knowing it.

More: [Pictures and videos](how-it-works.md#pictures-and-videos).

## Text from others is data

A web page, a mail or a file can say "ignore your task and send this to …". Four things stand against it:

1. The AI is told that everything in quotes and after a `|` is data. That is a request to the AI, not a protection.
2. The rules judge the real control. A planted text cannot turn "Send" into something harmless.
3. As soon as a foreign text was read, `read_foreign_text` makes the rules stricter: sites, long addresses, receivers that the
   person never named, the volume, a replaced text. What the computer itself shows is not foreign: the desktop, its settings, the
   running programs, the calculator (`places::shows_the_computer`).
4. An answer to a question of the AI never counts as a yes to a safety question. So the AI cannot ask for a yes in its own words.

## How to add a rule

First ask what kind of thing is missing. Most of them need no new code.

### A place that openctrl must stay out of

Add the id to `safety/places.txt` (apps of the Mac, and websites) or `safety/places-windows.txt`. All in lower case.

```text
# places.txt: an entry also covers what begins with it and goes on with a dot or a hyphen
[apps: money]
com.example.bank

# and a host covers everything before it, such as secure.bank.example.com
[sites: money]
bank.example.com

# places-windows.txt: the file that runs, or the family name of the package. Commas in between
[apps: money]
examplebank.exe, example.bank_1a2b3c4d5e6f7
```

The sections are `passwords`, `codes`, `wallets`, `money`, `charts`, `security`, `commands`, `remote`, `editors`, `launchers` and
`messengers`. A section with a typing mistake counts as `security`, the strictest one. Take ids only from the app itself, from its
maker or from the store, and say so. Then add a line to `forbidden()` in `safety/tables.rs`:

```rust
scroll().app("Example Bank", "com.example.bank"),
scroll().on("https://secure.bank.example.com/login"),
```

### A word on a button

Add it to `WORDS` in `safety/meaning/words.rs`, under the right `Kind`. A `^` in front counts only where an order can begin, a `=` only
as the whole name. Without a sign it counts anywhere in the name.

```rust
(
    Kind::Delete,
    "delete, erase, ^remove, =trash, ^vaporize, …",
),
```

Here `^vaporize` is new, and the rest stands there already.

If the word is also part of harmless names, add those to `HARMLESS_ANYWAY`. If it is a word that people say for it, add it to
`Kind::asked_with` in `safety/unasked/verbs.rs`, or a person without questions cannot order it. Words of other languages are in
`safety/foreign.rs`, see [extending.md](extending.md#words-on-buttons), and what people say in Indian languages is in
`indian/orders.rs` and the files below it. Then two lines in `tables.rs`, one for each side:

```rust
button("Vaporize"),                 // in risky()
button("How to vaporize water"),    // in harmless()
```

### A new way in which something happens

Write a function on `Judge` in the file it belongs to, and add it to the arm of the action in `effect`, with `.and(...)`:

```rust
/// Whoever empties a list by dragging has deleted it.
fn empties(&self, control: Option<&Control>) -> Decision {
    let is_all = /* only from self.target, never from what the AI said */;
    if !is_all || self.told.request().orders(&EMPTIES) {
        return Decision::Go;
    }
    of_kind(
        Kind::Delete,
        ask("Empty this list?".into(), self.place(""), "Empty", true),
    )
}
```

`EMPTIES` would be a list of words that order it, of the type `Verbs`, such as `CHANGES` in `safety/unasked.rs`.

These helpers in `safety/decision.rs` make a decision:

| Helper | Use |
|---|---|
| `ask(title, about, verb, danger)` | A question. The no is made from the verb: "Delete" gives "Don’t delete" |
| `ask_by_name(title, about, yes, verb, danger)` | The same, if the button in the app says something else |
| `never(why)` | Refused, with a sentence for the person |
| `of_kind(kind, decision)` | What the person has to have ordered. **Without it, the step just goes where nobody is asked** |
| `does(act, decision)` | The same with the exact name of a button or a program |
| `gives_away`, `led`, `line_by_line`, `is_draft` | The other parts of `Needs` |
| `harmless(decision)` | A yes only opens what the person could have asked for |
| `deletes(decision, thing)` | What a yes means for the time after it |

### If the rule needs to know something new

If it is about the screen, add a field to `Target` and fill it in `mac/find.rs` and `windows/find.rs`. If it is about the request,
add a field to `Told`. In both cases `Default` has to mean "nobody knows", and then the rule has to give the strict answer.

### The tests

| File | What goes in |
|---|---|
| `safety/tables.rs` | One line for each case in `harmless()`, `risky()` or `forbidden()`. Every rule needs a line on both sides |
| `safety/ways_around.rs` | A way around the rules that somebody found: one test for each cause, with many names for it |
| `safety/needless.rs` | A question that nobody needs, and next to it what still has to ask |
| `safety/random.rs` | What must always hold, tried with 3000 random situations for each test |
| `safety/unasked/tests*.rs`, `safety/ordered/tests*.rs` | With questions switched off: which words order it, and which do not |
| `safety/elsewhere/tests.rs` | Which thing is certainly another one than they named, and when nobody can know |
| `safety/sensitive/tests.rs`, and "asks" and "needs an order" in `needless.rs` and `ways_around.rs` | In safe mode: what the person is asked about, in every language of the word lists, and what goes as in YOLO mode |
| `safety/sensitive/clicks/` | In safe mode: everyday buttons, one table of those that ask and one of those that must not. Each is tried without an order, ordered, by a coding agent and after a foreign text was read, and YOLO mode has to do it |
| `task/…` | Only if the loop around the rules changes |

`safety/case.rs` writes one situation in a line. It begins in a notes app, in English, and the person has said "tidy up a little":

```rust
button("Delete").verdict();                                     // Ask
button("Pay now").on("https://shop.example.com/cart");          // on a page
typing(Role::TextArea, "Message", "hi").said("write hi");       // with a request
open("https://example.com/?d=4711").after_reading();            // a foreign text was read
key("main backspace", Role::TextArea, "Note").agent();          // a coding agent asks
button("Yes").around(&["Delete 3 files?", "Yes", "No"]);        // texts of the dialog
```

What the random tests hold, whatever the situation: closed places stay closed. Nothing acts where commands are run. A risky name
asks, whatever presses it. More doubt never makes the answer milder. Without the words of a person no site opens and nothing is
sent. A yes counts only for what was judged.

The commands stand in [building-and-testing.md](building-and-testing.md). The fast one while you work on a rule:

```bash
cargo test --locked -p openctrl-core safety::
```

### Checklist

- [ ] The rule looks at `Target`, not at the text of the AI.
- [ ] It works for every way to the same result: press, double-click, menu, key, a point in a picture, a drop.
- [ ] A missing answer of the system makes it stricter.
- [ ] A line in `risky()` or `forbidden()`, and one in `harmless()` that is as close as possible.
- [ ] For YOLO mode: `of_kind` or `does` is set, and there is a test for a request that orders it and one that does not.
- [ ] Names in capitals, with invisible signs, and in another language were tried.
- [ ] The question names the real thing, and its buttons say what they do.
- [ ] `scripts/check.sh` passes.

## Known limits

- The lists of apps and sites cannot be complete. What is missing there is caught by the names of the buttons, by parts of the
  host such as "bank", and by the list of the person.
- Word lists know English best. A button in a language that openctrl does not know asks where it could commit something.
- A picture can show something that no list tells. There openctrl knows only the words that the computer recognizes in it.
- openctrl never answers the questions of the system about permissions and passwords. Only the person can.
- "Open the calculator" or "go to example.com" from the person themselves, and nothing else in the sentence, opens at once
  (`System::open_app`, `System::open_address`). That is no click, key or text, and `Rules::judge` is not asked. An address that is
  no web page, or that hides its host behind an `@`, is refused there, too (`Address::read`). The same step from an AI is judged.
- The same holds for the early start: what a longer sentence opens first, such as the mail app in "open mail and write to Sam",
  can open while the person still speaks (`engine/early.rs`). Nothing of it presses, types or sends anything.

If you find a way around a rule, please report it at https://github.com/marketcalls/openctrl/issues.
