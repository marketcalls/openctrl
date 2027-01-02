# Extending openctrl

**The short answer.** Find your change in the table, touch the files in its list, add the tests that stand there, and run
`scripts/check.sh`. Many lists in the code are matched without a catch-all, so the compiler shows you the places that you forgot.
The places that it cannot show are marked, and some of them are safety rules.

| You want to add | Go to | How much work |
|---|---|---|
| A command that runs without an AI | [A local command](#a-local-command) | Small |
| A setting | [A setting](#a-setting) | Small |
| An AI service with a known format | [An AI service](#an-ai-service) | Small |
| A language | [A language](#a-language) | Small to large |
| Something that one can say in the editor or while cutting a video | [An order for a picture or a video](#an-order-for-a-picture-or-a-video) | Small to middle |
| A color, a size or a layout of slides | [The look of slides](#the-look-of-slides) | Small to middle |
| A step for the AI | [A step](#a-step) | Middle |
| An agent of the person, such as Codex | [An agent](#an-agent) | Middle |
| A safety rule, a forbidden app or site | [safety-rules.md](safety-rules.md#how-to-add-a-rule) | Small to middle |
| An operating system | [An operating system](#an-operating-system) | Large |

Read [how-it-works.md](how-it-works.md) first if you do not know the parts. All paths below begin in the folder of the repository,
and the core is `crates/openctrl-core/src`. Everything here describes version 0.3.0, and what comes with 0.4.0 is marked.

The examples are made up in the style of the code. None of them was compiled.

## Rules that count for every change

1. Every click, key and text goes through `Rules::judge` and `Desktop::act`. `act` takes only an `Approved`, and only `safety.rs`
   can make one.
2. Only `openctrl-desktop` and `openctrl-ui` may depend on one operating system.
3. The core has no network, no screen and no clock of its own that a test has to wait for. Its tests use a fake desktop and
   written replies.
4. No brand names, except for systems, dependencies, the AI that a person chooses, ids in the safety lists and license notices.
5. No code, text or picture from another app. Everything is published under the Apache License 2.0.
6. What costs, sends or deletes is never repeated by itself.
7. Keys go into the key store of the system. Logs hold no words of the person and nothing from the screen.
8. Do not change the tests in `tests/acceptance/`. If one looks wrong, say so.
9. A finished feature updates its row in `docs/design/feature-coverage.md` and the `README.md` in the same commit.

## A local command

A command that works without an AI, such as "mute" or "dark mode on". It has to be certain: English words, and only if all of them
fit. An Indian word for "do" may stand behind them, such as "scroll down करो" (`indian::without_do`).

| Kind | File | Type |
|---|---|---|
| Something of the computer: volume, brightness, windows, screenshots, closing | `local.rs` | `Local` |
| Something in the window in front: a click by name, keys, numbers, a grid, dictated text | `touch.rs`, `touch/*.rs` | `Touch` |
| One of the folders that everybody has | `folder.rs` | `Local::Open` |
| Opening an app or a site | `command.rs` | `Meaning::Open`, `Meaning::Visit` |
| Short words while something runs: stop, wait, again | `short.rs` | `Short` |
| Questions about openctrl: which AI, think longer | `itself.rs` | `Itself` |
| How it decides, from where, and with which key. `can_only_be_about_deciding` is for where something else can be meant | `itself/deciding/`, `indian/deciding.rs` | `AboutDeciding` |
| YOLO mode and safe mode. Only whole sentences, because it decides whether anything is asked | `itself/mode.rs`, `indian/mode.rs` | `AboutMode` |

### Other words for a command that exists

Add them to the pattern in `local.rs`. Then add a line to the tests at the end of the same file: one for the new words, and one
for words that sound alike and must not do it.

```rust
fn mode(thing: &[&str]) -> Option<Dial> {
    match thing {
        ["dark" | "night", "mode"] => Some(Dial::DarkMode),   // "night" is new
        ["light", "mode"] => Some(Dial::LightMode),
        _ => None,
    }
}
```

### A new dial

A dial is something of the computer that can be turned or switched, such as `Dial::DarkMode`.

| File | What |
|---|---|
| `action.rs` | The new variant of `Dial` |
| `steps.rs` | Its name for the AI in `DIALS`, or in `LEVELS` if it takes a number. Not found by the compiler |
| `local.rs` | The words for it, what `done()` says, and `SUGGESTED` if it should be offered while typing. The words: not found |
| `task/words.rs` | `adjusting`: what the bar shows while it happens |
| `safety/judge.rs` | `adjust`: whether it asks. It has a catch-all that lets it go, so look at it. Not found by the compiler |
| `learned/deed.rs` | `DialName`, for saved tasks |
| `learned/fixed.rs` | Whether it does the same on every day. The catch-all says no |
| `crates/openctrl-desktop/src/mac/dials.rs` | Doing it on a Mac |
| `crates/openctrl-desktop/src/windows/dials.rs` | Doing it on Windows |
| `safety/tables.rs`, `safety/random.rs` | A line in `harmless()` or `risky()` |

If one system cannot do it, return `Trouble::Failed` with a sentence for the person. Never do something similar instead.

### Checklist

- [ ] All words have to fit. "Mute the thread" must not mute the computer.
- [ ] Every suggestion is also understood. A test in `local.rs` checks that.
- [ ] The answer after it is a short sentence about what is true now, such as `Dark mode is on`.
- [ ] The pages [commands.md](../reference/commands.md) and [everything-you-can-say.md](../guide/everything-you-can-say.md) are up
  to date.

## An order for a picture or a video

From 0.4.0. Something that a person says in the editor or in the window for cutting, such as "turn it a little" or "without the
camera". Read [Pictures and videos](how-it-works.md#pictures-and-videos) first: it says what each part does.

Both windows work in the same way. The words become an `Order`, the order changes data, and one function draws that data for the
screen and for the file. So nothing is done in the window alone, and a button sends the same order as the words.

| # | What | For a picture | For a video |
|---|---|---|---|
| 1 | The order itself | `editor/order.rs`, or `editor/setting.rs` and `editor/effect.rs` for a look | `film/order.rs` |
| 2 | The words for it | `editor/said/` | `film/said/` |
| 3 | What is kept | `openctrl-picture/src/mark.rs` and `sheet.rs`, written by `sheet/text.rs` | `film/changes.rs`, written by `film/folder.rs` |
| 4 | What the order changes | `Editor::one` in `openctrl-picture/src/editor.rs` | `Cutter::one` in `openctrl-picture/src/film/cutter.rs` |
| 5 | How it looks | `openctrl-picture/src/draw/` | `openctrl-picture/src/film/overlay/`. For sound: `openctrl-desktop/src/video/mix.rs` |
| 6 | The button | `openctrl-ui/src/photo/rows/` | `openctrl-ui/src/film/rows.rs` |
| 7 | An example for the AI | `editor/said/ask.rs` | `film/said/ask.rs` |
| 8 | Hindi and Tamil | `editor/said/indian.rs` | `indian/film.rs` |

Example: the camera in a video is always shown as in a mirror, and somebody wants it the other way round.

```rust
// film/order.rs
    /// As others see the person, and not as in a mirror.
    CameraMirrored(bool),

// film/said/look.rs, in the function that reads the looks
    if p.eat("the right way round|not mirrored|without the mirror") {
        return Some(Order::CameraMirrored(false));
    }

// openctrl-picture/src/film/cutter.rs, in change_camera
    Order::CameraMirrored(is_on) => (camera.is_mirrored, camera.is_on) = (*is_on, true),
```

The compiler finds `Cutter::one`, `Order::in_words` and most other places, because they name every order. It does not find these:

- **Words that mean something else already.** Words that look the same count in this window before everything else, so "smaller" or
  "the other one" may be taken. Add a sentence that must not become your order to the tests, too.
- **Who may do it.** If an order saves, sends, closes, takes back or shows something that was hidden, name it in `is_for_the_person`
  in `said/ask.rs`. Otherwise an AI could give it.
- **The finished file.** An order that works only in the window is a fault. The drawing is one function for both, so change it there
  and never in `openctrl-ui`.
- **Older versions.** A video can be opened by an older openctrl that does not know your field. It keeps the field, and makes no
  file of that video, because the field could hide something. If yours hides nothing, name it under `may_be_ignored`. The rules
  stand at the top of `film/unknown.rs`. For a picture, `VERSION` in `sheet/text.rs` goes up if an older one would show it wrongly.
- **What is hidden stays hidden.** Every new way to move, size or copy something needs a test that nothing hidden can be seen after
  it. For pictures `openctrl-picture/src/editor/stays_hidden.rs` takes care of that, and the tests are in
  `editor/tests/covering.rs`.

### Checklist

- [ ] The sentence is in a test of `said/tests`, with two other ways to say it and one that must not fit.
- [ ] "Undo" takes it back in one step, and "redo" does it again.
- [ ] The saved file shows it. For a picture `openctrl-picture/src/editor/tests`, for a video a test in `openctrl-desktop/src/film`.
- [ ] The example for the AI is in `EXAMPLES`. The tests `every_example_for_the_ai_is_understood` and
  `every_example_for_the_ai_is_understood_and_allowed` read them.
- [ ] The window still looks right: `cargo test -p openctrl-ui --lib pictures -- --ignored` draws it into a file.
- [ ] The sentence is in [pictures.md](../guide/pictures.md) or [videos.md](../guide/videos.md), and in
  [commands.md](../reference/commands.md). A test takes the sentences from their tables and lets openctrl read them, so a sentence
  that nobody understands cannot stay there.

An order for the library is read in `album/said.rs`, one while a recording runs in `film/said/during.rs`, and one for the darker
screen in `taking/choose.rs`. A new way to take a picture is a `taking::What`, read in `taking/read.rs`.

**Recordings belong to the person.** Do not add a step, a tool or a saved task that begins one. `film::Asker` is there so that
nobody can forget it.

## A step

A step is one line of what the AI sends: `{"do":"hover","control":7,"n":1}`. There are 40 in version 0.3.0, all in `OFFERS` in
`steps.rs`. First ask whether an existing one can do it. Every step makes the list longer that each request carries.

There are two kinds:

- **An `Action`** works an app. It needs a target, the rules and both systems.
- **Another `Step`** does something else: look, wait, ask, answer, write a file.

### An action

Say you add a click with the middle button, `middle_click`.

| File | What | Found by the compiler |
|---|---|---|
| `action.rs` | `MiddleClick(ControlId)`, with a sentence that says what it does | |
| `steps.rs` | `OFFERS`, a line in `meaning`, `kind` for a new part, the table `all()` in the tests | no, but by a test |
| `safety/judge.rs`, `effect` | Which rule judges it | yes |
| `safety/judge.rs`, `aim` | **Every step that clicks belongs here.** Else it may hit the middle of a whole page | **no** |
| `safety/reach.rs` | `only_looks`, only if it never changes anything | no |
| `safety/typing.rs` | `selects_much`: whether it can select a lot of text | no |
| `early.rs` | `Moved::touches`: which control it names | yes |
| `task/step/kinds.rs`, `can_commit` | Whether a second time could be too much | yes |
| `task/step/kinds.rs`, the others | `commits_late`, `finishes`, `only_looks`, and `as_shown` in `task/step.rs` | **no** |
| `task/conversation.rs` | `has_done`: whether it can open another chat | no |
| `task/words.rs` | `doing`: what the bar shows, such as `Pointing at …` | yes |
| `task/memory.rs` | `controls_of`: which controls it names | yes |
| `learned/deed.rs` | Whether a saved task may do it, and how it is written down | yes |
| `task/fake/world.rs`, `task/fake/rules.rs` | What the fake desktop does with it, and what the fake rules ask | in part |
| `crates/openctrl-desktop/src/mac/find.rs`, `mac/act.rs` | Finding and doing it on a Mac | yes, on a Mac |
| `crates/openctrl-desktop/src/windows/find.rs`, `windows/act.rs` | The same on Windows | yes, on Windows |

The entry, its meaning and its test:

```rust
// OFFERS: the name, what the AI is told, the parts. A "?" at the end of a part means that it can be left out.
("middle_click", "Clicks a control with the middle button. In a browser, a link opens in a new tab.", &["control"]),

// meaning()
"middle_click" => Action::MiddleClick(parts.control("control")?),

// the table all() in the tests
(
    r#"{"n":1,"do":"middle_click","control":7}"#,
    Step::Do(Action::MiddleClick(seven)),
),
```

Do not forget the number in the type `[Offer; 39]`. In `effect`, choose the strictest rule that something similar has. A middle
click presses, so it is judged like a press, and it belongs in `aim`, too:

```rust
// effect()
Action::Press(_) | Action::MiddleClick(_) => self.press(control).and(|| self.overwrite(control)),

// aim(), in the list of what clicks
Action::Press(_) | Action::MiddleClick(_) | Action::Also(_) // and the others that stand there
```

Then look at every place that names a similar step, because no list is complete for ever:

```bash
rg "Action::(DoubleClick|RightClick)" crates
```

### A step that is no action

| File | What |
|---|---|
| `ai.rs` | The new variant of `Step` |
| `steps.rs` | `OFFERS` and `read_step` |
| `steps.rs`, the lists | `TALK` or `FILES` if a coding agent must not get it, `WITH_PICTURE` or `WITH_SOUND` if it needs that. `STEPS` in `steps/slides.rs` are offered only where there is a `Presenter` |
| `task/run.rs` | `take`: what happens |
| `early.rs` | `Moved::touches` |
| `task/rules.rs` | One sentence for the AI, if it would not use it rightly without |

### Limits that a step has to keep

- Numbers have a lower and an upper limit. What is too large is refused, not shortened in silence.
- Every part that is missing, unknown, doubled or of the wrong kind makes the whole step invalid. The AI hears which one it was.
- Everything that comes back to the AI is `Masked`.
- Waiting looks at the signal and at the person's words all the time, and it has an upper limit.

### Tests

| Test | Where |
|---|---|
| `every_step_means_exactly_one_thing` | `steps.rs`. It fails until your step is in the table |
| `what_the_ai_is_offered_is_what_openctrl_understands` | `steps.rs` |
| `a_coding_agent_gets_only_the_steps_that_work_the_apps` | `steps.rs`. Decide whether an agent gets it |
| A line on both sides in `safety/tables.rs`, and one in the random tests | [safety-rules.md](safety-rules.md#the-tests) |
| A task with the fake desktop | `task/tests.rs`, or the file for that subject |
| On a real screen | `mac/on_screen.rs` and `windows/on_screen.rs` in `crates/openctrl-desktop/src` |

Then update [../reference/steps.md](../reference/steps.md).

## A setting

All settings are in the struct `Settings` in `settings.rs`, and in the file `settings.json`.

1. **The field**, with a sentence that says what it means when it is on.
2. **Its first value** in `Default for Settings`. Whatever is risky or costs money is off at first.
3. **Reading it** in `Settings::read`. A damaged value falls back to the first one, and the others stay.
4. **The tests** in the same file: `changed()` needs another value than the first one. `everything_comes_back_as_it_was_written`
   then checks the file. Look at `nothing_risky_is_on_at_first`, too.
5. **The switch** in `crates/openctrl-ui/src/settings.rs`, or in one of the pages in `crates/openctrl-ui/src/settings/`.
6. **A test of the window** in `crates/openctrl-ui/src/settings.rs`.
7. **Using it.** `RealTools` in `crates/openctrl/src/tools.rs` reads the settings anew for every task, so a change counts from the
   next one on. The core never reads the file. It gets what it needs as a value.

A made-up example, in the order of these steps:

```rust
// crates/openctrl-core/src/settings.rs, in struct Settings
/// The computer reads aloud what came of a task.
pub reads_aloud: bool,

// in Default for Settings
reads_aloud: false,

// in Settings::read
reads_aloud: file.take("reads_aloud", first.reads_aloud),

// in changed(), in the tests
reads_aloud: true,

// crates/openctrl-ui/src/settings.rs or settings/<page>.rs
const SWITCH: &str = "Read answers aloud";
let on = self.preferences.read(cx).settings().reads_aloud;
let turn = cx.listener(move |this, _, _, cx| {
    this.change(cx, |settings| settings.reads_aloud = !on);
});
row(SWITCH, "The computer reads what I answer.", theme, switch(SWITCH, on, theme, turn))

// the tests in crates/openctrl-ui/src/settings.rs
#[gpui::test]
fn answers_can_be_read_aloud(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.click("Read answers aloud", cx);
    assert!(desk.settings(cx).reads_aloud);
}
```

If the switch is on another page than the first one, the test clicks the name of that page before, such as
`desk.click("Saved tasks", cx)`.

Good to know:

- The file is written as a whole. What this version does not know stays in it (`unknown`), so that nobody loses a setting by going
  back and forth between versions.
- If the setting keeps openctrl away from something, add its name to `protects` in `crates/openctrl/src/home.rs`. If such an entry
  is damaged, openctrl must not simply go on as if nothing were forbidden.
- A key or a password never belongs into the settings. It goes into the key store (`openctrl_desktop::keys`).
- Update [../reference/settings-file.md](../reference/settings-file.md) and [../guide/settings.md](../guide/settings.md).

## An AI service

Three cases. Look at which one is yours.

### It speaks the common format

Most services and local model servers do: `POST …/chat/completions` with tools and streaming. A person can already use such a
service today, by entering its address in the settings. To offer it by name, there are two lists:

| List | File | What it holds |
|---|---|---|
| The short one, shown first | `KNOWN` in `crates/openctrl-drivers/src/provider.rs` | 12 services |
| The long one, found by searching | `third-party/models.dev/services.tsv` | Id, name and address, with tabs in between |

```rust
// KNOWN, and the number in its type goes up by one
service("Example AI", Speaks::Common, "https://api.example.com/v1"),

// a server on this computer needs no key
Known {
    needs_key: false,
    ..service("Example Server", Speaks::Common, "http://localhost:9000/v1")
},
```

The key of whoever uses the service goes to this address. So take it only from the documentation of the service itself. After a
change of `services.tsv`, run `scripts/new-models.sh`. It writes `models.tsv` and stops if the public list has another address for
a service.

`tested` stays `false` until somebody has tried it with a real key before a release.

### It has a format of its own

Then it needs a new variant of `Speaks`, and the crate `rig-core` has to know the format.

| File in `crates/openctrl-drivers/src` | What |
|---|---|
| `provider.rs` | `Speaks`, the entry in `KNOWN`, and `tells_cost`, `lets_choose_effort`, `wants_thinking` |
| `connection.rs` | Which client is made |
| `talk.rs` | `settings`: only what this service is known to take. An unknown setting makes some of them refuse everything |
| `offers.rs` | How its models are listed |
| `level.rs` | Which levels of thinking a model has |
| `thinking.rs` | If its thoughts have to be sent back |
| `trouble.rs` | What its errors mean |

### It has new prices

The tables `ANTHROPIC` and `OPENAI` in `provider.rs` hold dollars for a million tokens. Write the day on which you read them
beside them. The sum that openctrl shows is an estimate.

### What a driver has to guarantee

The trait is `Ai` in `ai.rs`:

```rust
fn ask(&self, request: &Request, signal: &Signal, each: &mut dyn FnMut(Step) -> ControlFlow<()>) -> Result<Reply, AiTrouble>;
fn used(&self) -> Usage;
fn sees(&self) -> bool;
```

- `each` gets a step as soon as it is complete, and never a half one. After `Break`, nothing more is read than what tells the
  costs.
- `signal` is looked at while nothing arrives, at least every 20 ms. After a stop it returns `AiTrouble::Stopped`.
- A request is sent again only as long as `each` has got nothing.
- Every error becomes the right `AiTrouble`, with words for the person. The key never stands in it.
- `used` counts everything that costs, also what broke off.
- `sees` is `true` only if the model takes pictures.
- Nothing of the request gets into a log.

### Tests

Nearly all of them are in `crates/openctrl-drivers/src/tests/`, against a small server on this computer. No key and no internet
are needed.

| Test | What it holds |
|---|---|
| `every_service_is_understood` | A whole reply of each format |
| `a_reply_that_breaks_off_anywhere_gives_whole_steps_or_nothing` | The reply is cut at every place |
| `nothing_is_asked_again_when_a_step_may_have_run` | No step runs twice |
| `every_service_is_asked_at_its_own_place` | The address |
| `a_key_goes_only_where_a_key_belongs` | The header, and nowhere else |
| `an_unknown_service_gets_only_what_all_of_them_know` | No setting that could make it refuse |
| `every_known_service_can_be_chosen_by_its_name` | In `provider.rs`: https, or a server on this computer without a key |

Then update [../guide/choosing-your-ai.md](../guide/choosing-your-ai.md).

## A decision model

It picks one entry of a list and says how sure it is, and it writes nothing. The trait is `DecisionModel` in
`openctrl-core/src/ai/decision.rs`, and `DecisionService` in `openctrl-drivers` is the one for OpenRouter, OpenAI and Google. To add
a source:

| File | What |
|---|---|
| `openctrl-core/src/decisions.rs` | The variant of `DecisionsFrom`, its name, its key, how sure it has to be, and its place in the order |
| `openctrl-drivers/src/decisions/service.rs` | The name of the model, its price, and the form of a request and an answer |
| `openctrl-drivers/src/decisions/question.rs` | The questions. They are the same for all, and the limits of certainty were measured with these words |
| `openctrl-drivers/src/decisions/tests.rs` | The new source in the tests. They go through `DecisionsFrom::ALL` |

- A new model needs a limit of its own. Take it from a test with made-up windows, never from another model.
- A request is sent once. After a second it is too late, and after a stop it ends at once. `used` also counts answers that came too late.
- What the service writes is never passed on. It could repeat what was sent.

Try it once with a real key. The window in it is made up, and it prints what was picked, how sure that is, the time and the cost:

```bash
GEMINI_API_KEY=... cargo run -p openctrl-drivers --example decides -- gemini
```

*State: OpenRouter was tried with a real key in an earlier test, but without the wish for hosts that keep nothing. OpenAI and Google
themselves were never tried with one.*

## An agent

Two directions are easy to mix up:

- **openctrl thinks with an agent of the person**, on the plan that they have. That is this chapter.
- **An agent works through openctrl**, over MCP. That works with every program that speaks MCP. Only the line for connecting it
  can be added, in `agents` in `crates/openctrl/src/services.rs`. See [../guide/mcp.md](../guide/mcp.md).

**Before any code:** the company of the agent has to allow that another app starts it on a plan. If it does not, people can lose
their account. openctrl starts the program that is installed, and never reads or passes on its sign-in. Write down where the
permission stands.

There are two ways to talk to one:

| Way | `leads()` | Who runs the loop | Examples |
|---|---|---|---|
| openctrl asks for one reply at a time | `false` | openctrl | Claude Code, Codex |
| The agent does the task and calls a tool of openctrl for its steps | `true` | The agent | Antigravity, OpenCode, over ACP |

| File in `crates/openctrl-drivers/src` | What |
|---|---|
| `own_agent.rs` | `AgentKind`, `ALL`, `name`, `about`, `is_on_a_plan`, `leads`, `offers`, `starts_sign_in`, `hear`, `pays_by_use`, `sees`. `offers` and `hear` have a catch-all that takes a new one for ACP |
| `own_agent/home.rs` | The name of its program, and the folders in which it can lie |
| `own_agent/pool.rs` | How it is started. A new agent that leads goes through `acp::start` by itself |
| `own_agent/<name>.rs` | Its arguments, what its lines mean, and how it is asked for its models |
| `own_agent/acp.rs` | What is different for this one, if it speaks ACP |

Of the crate `openctrl`, only `services.rs` changes: `ALSO`, if people have another name for it.

What has to hold for every agent:

- **Its own tools are off,** because what they do never comes past the safety rules. Some programs do not let every tool be
  switched off. If one shows up all the same, the reply ends (`Heard::OwnTool`).
- **The settings of the person do not count,** as far as the program allows that: no project files, no hooks, no other servers.
- **It pays with the plan.** If it is set to something that costs money for every use, openctrl says so and does not start
  (`pays_by_use`), because it could not keep the limit for a day. OpenCode is the exception: there the person can connect services
  that cost money, and it tells the costs only at the end of a turn.
- **It ends.** A process that waits for a request is kept for 120 s (`KEEP`), and at most 2 of them (`MOST`). One that is no
  longer needed has 2 s to end by itself (`TO_END`), and then it is ended together with all that it started.
- **A tool of openctrl listens only on this computer**, at `127.0.0.1`, on a port that is different every time, with a secret.

Tests: `own_agent/tests.rs` for the first way, `own_agent/lead_tests.rs` for the second one. They use a made-up program instead of
the real one.

## A language

"openctrl speaks my language" is four different things. Each one works without the others.

| What | Where | Without it |
|---|---|---|
| Speech is turned into text | `crates/openctrl-speech/src` | The person types |
| The AI understands the request | Nothing to do, the AI knows many languages | |
| Commands without an AI | `indian.rs` and `indian/`, English in many files | The AI does it, a little later |
| The safety rules know the words on buttons | `safety/foreign.rs` | openctrl asks more often |

### Speech on the computer

1. `language.rs`: an entry in `LANGUAGES` with code and name, such as `language("de-DE", "German")`. The number in its type goes
   up.
2. `small.rs` or `model.rs`: the model that knows it, with address, size in bytes, SHA-256, files, license and the codes of its
   languages. The first one that knows a language is the best one for it.
3. The license of the model has to allow that openctrl offers it, and its text comes along.

```rust
small(
    "small-xx",
    "xx.tzf.gz",
    34_000_000,                                     // bytes of the file that is loaded
    "0000…0000",                                    // its SHA-256
    &["xx.tzf"],
    &["xx-XX"],
),
```

Tests: `every_language_has_a_model_and_every_model_only_languages_that_we_know`,
`every_model_comes_with_the_license_that_it_asks_for`, `no_two_models_share_a_folder_or_a_file`,
`whoever_has_chosen_nothing_gets_a_small_one`.

### Speech with Sarvam

`LANGUAGES` in `crates/openctrl-cloud-speech/src/messages.rs` holds the 23 entries that the service knows.

### Commands without an AI

For Indian languages, all words are in `indian.rs` and the files in `indian/`, in their own letters and in Latin ones, so that
people who speak them can correct them:

| List | Meaning |
|---|---|
| `STOP`, `ENOUGH`, `CLOSED`, `AROUND_STOP`, `WHAT_STOPS` in `indian/ending.rs`, `DO` | Ending what runs |
| `WAIT` in `indian/ending.rs`, `ONE`, `MOMENT`, `AGAIN` in `indian/answers.rs` | "One moment", "again" |
| `SHORT` in `indian/answers.rs` | Whole short answers |
| `POLITE` in `indian/answers.rs`, `LEADS`, `NO` | Words that change nothing, and a no |
| `indian/everyday/words.rs` | Sound, light, music, pages, tabs and windows. One row for each meaning, one line for each script |
| `indian/sums.rs` | Asking for a sum. Hindi and Tamil so far |
| `indian/itself.rs` | "From now on", and the question which AI it is |
| `indian/deciding/words.rs` | How openctrl decides, from where, and "use the key I copied". One row for each meaning |
| `indian/orders.rs` | What a request orders, for the safety rules where nobody is asked |
| `indian/asks.rs`, `indian/hearing.rs` | Not to ask, and listening to what plays |
| `indian/slides.rs` | Ordering a presentation or a change of its slides |
| `indian/own.rs`, `indian/spots.rs` | What is said about openctrl itself, such as "बार को ऊपर ले जाओ", and places on a picture |
| `indian/film/steering.rs` | Steering a recording: what is named, and what is done with it |
| `indian/mode.rs` | YOLO mode and safe mode: one table of words, and patterns of its rows |
| `indian/replies.rs` | Answers to a question: "leave it", and the verbs that can stand behind a yes or a no |
| `indian/unfinished.rs` | The speaker goes on after this word: "and", "to", "after that" |
| `indian/sounds.rs` | No words, but how the letters sound: so the name of an installed app is known in every script |

**A stop word is a promise.** Add one only if you speak the language. It has to stop also when it is said twice, politely or with
a word in front, and it must not stop anything when it is only a part of another sentence. In `indian/orders.rs` the opposite
counts: if in doubt, a word is no order.

In `indian/everyday/words.rs` a word may stand in one row only, and a sentence counts only if every word of it is in a row. So a
new word makes more sentences known, and the tests show whether it changes one that was known before. Write a sentence that must not count into
`indian/everyday/tests.rs`, too.

For any other language there is no such file yet. Make one like `indian.rs`, and use it in the same places: `rg "indian::"` shows
them.

### Words on buttons

`safety/foreign.rs` has a list for each `Kind`, such as `Kind::Delete`. A `=` in front counts only as the whole name. The files
below it hold the rest:

| Where | What |
|---|---|
| `WORDS` and `NAMED` in `foreign.rs` | Whole names. `NAMED` is for those whose kind says too little, such as "block" |
| `foreign/pairs.rs` | A thing and a verb with anything between, such as "बुकिंग की पुष्टि करें", and English words in Indian letters |
| `foreign/everyday.rs` | The no to a question, and what only opens, looks for or arranges something. Without them safe mode asks too much |
| `foreign/told.rs` | How a sentence says what will happen, and how it says that it has happened |
| `bins.rs` | What the bin is called, for dragging, menus and lists |

Three more places know other languages: `ONLY_ABOUT_IT_ELSEWHERE` in `safety/opening.rs`, and `TOTALS` and `TO_PAY` in
`safety/money.rs`. A mark below an Indian letter makes no difference. The tests in `safety/sensitive/clicks/languages.rs` hold both
sides: what is asked about, and what is not. A new word becomes a line there.

## The look of slides

`openctrl-slides` turns a `slides::Presentation` of the core into the bytes of a `.pptx` file. It writes nothing to the disk and
knows no system. `openctrl/src/slides.rs` calls it, see [below](#writing-keeping-and-taking-back).

```rust
pub fn make(
    presentation: &Presentation,
    letters: &Letters,                                 // of openctrl-picture, which measures the text
    picture: &dyn Fn(&str) -> Option<PictureFile>,     // the picture that was put aside under this name
    signal: &Signal,                                   // asked before each slide
) -> Result<Made, NotMade>;                            // the bytes, the slides as they stand in the file, what was divided
```

| In `crates/openctrl-slides/src` | What |
|---|---|
| `clean.rs` | Takes out the signs that the format forbids, and what nobody would see |
| `script.rs`, `writing.rs` | Which script, which language, which font, and from which side it is read |
| `fonts.rs` | Of the fonts for a script, the first one that this computer has |
| `role.rs` | What a text on a slide is, and how it looks because of that |
| `layout.rs` | The eight layouts and their places |
| `measure.rs`, `divide.rs` | How much room a text needs, and on how many slides it goes |
| `place.rs`, `place/` | Puts one slide together: points, columns, number, table, picture |
| `picture.rs` | Which kind a picture is, how large, and what is cut off |
| `file.rs`, `file/` | Writes the parts of the file and packs them |
| `seen.rs` | `what_shows`: the same text for two files with the same slides, whoever has saved them last. Only what certainly says nothing about the slides is left out, so an unknown part counts as a change |

**A color, a size or a font** stands in `slides/look.rs` of the core and nowhere else. `place/tests.rs` fails if something no longer
has room.

**A new layout:**

1. A variant at the end of `Layout` in `layout.rs`, with its name and its places. Its number is the number of its part in the file.
2. What goes onto it: `Board::pages` in `place.rs`, with a module of its own in `place/` if it needs to compute something.
3. A slide for it in `tests/samples.rs`, in every language there. The tests then check it in every set of colors.

**A text that does not fit** becomes one size smaller, then two. Points first take the whole width, and at the end stand closer. Only
then it goes onto a second slide with the same title. Two exceptions: if nothing but a word is too long for its line, two more sizes
are tried before the word is torn, and a table becomes up to five sizes smaller. `divide.rs` decides that for everything. Only so much
of a width is used that another font may be 5 % wider, and 10 % for Indian scripts, Arabic and others, because each system has its own
fonts for them. A line counts as 1.21 times as high as its letters, because the app makes it about that high in every font. Measuring is
what takes the time, so `measure.rs` asks the fonts once for each text and only counts the lines again.

**The file names fonts that this computer has.** For a script that Georgia and Arial do not have, `script.rs` lists one that comes with
Windows and one that comes with a Mac, each with the height of its lines. The first one that is here goes into the file. With one that
is missing, the app of a Mac shows a message on every slide, and its lines were up to a tenth higher than drawn. Whoever adds a font
measures it in the app: the distance between two lines, divided by the size and by the share in `a:lnSpc`. That app first rounds the
size to whole points.

**Every change writes the whole file again,** from the slides as they stand in it, and the others have to look the same then. So a part
of a longer slide notes in `Slide::taken` how large its texts became together with the others, and how wide the columns of its table
are. `parts_of` in `divide.rs` takes that again as long as it has room. Whoever computes something new from more than one slide notes
it there, too. `a_file_that_is_written_again_is_the_same` compares the bytes.

**The apps are stricter than the published description of the format,** and never say what disturbs them. What is known about it is
in `tests/check.rs`, and every file of the tests goes through it:

- Every part has its kind and is linked from somewhere, and every link leads to a part.
- The theme has all names, twelve colors, three fonts twice and three of each style, and the page for notes has one of its own.
- No number comes twice. Slides count from 256, the master and its layouts from 2,147,483,648.
- Whatever fills a place on a slide finds it in the layout, and the parts of a tag stand in their order.

**What a finished file looks like** is in `tests/looks.rs`. `tests/shown.rs` reads a file as the app does: what a text does not say
itself comes from its place in the layout, then from the master and the theme. The tests compare that with the page that was computed,
and with the numbers of the drawing. So whoever changes `slides/look.rs` changes the numbers there as well.

To look at the slides, write some into a folder. Each language has one file for every set of colors:

```sh
cargo run -p openctrl-slides --example samples -- FOLDER
```

On a Mac, `qlmanage -t -s 1280 -o FOLDER FILE` draws the first slide as a picture and opens no window. That preview is no proof for
the app. In Arabic it puts the dash at the wrong end. A word that is longer than its line runs out of the box, unless the text stands
at the top. It also ignores a map of colors that exchanges dark and light, which is why the theme for the look "night" calls a light
color dark.

**The app of a Mac reads three things in its own way,** seen on 2 January 2027 in the real one. Who changes a table or a font looks at
it there:

- It leaves out the room above and below the text of a cell. So the text stands in the middle of its row and not at the top.
- It puts a table that is marked as read from the right outside the slide. So the columns of an Arabic table are written in the order in
  which they are seen, without that mark.
- It names a font that this Mac does not have in a message on every slide.

### The app that shows them

`openctrl-desktop/src/slides.rs` asks the system and opens the file. It decides nothing about the slides.

| Function | What |
|---|---|
| `app(wished)` | The app with this name if the system knows it for such files, and otherwise the one that the person uses. `NOT_FOR_SLIDES` has the ids of those that do not count, because nobody can change a slide in them |
| `open(file, app, signal)` | Gives the file to exactly this app. Without an app it shows the file in its folder. Judge the app by the safety rules before |
| `folders()` | Where a new file goes: Documents first, and then two more, for a computer that keeps openctrl out of it |
| `write_new`, `write_over` | Never half of a file, and after a crash no empty one with a real name either: `keep/free.rs` gives the finished file its name in one step. A file is written over only if nobody has worked on it and no app shows it, and that is asked before every try. In a deep folder on Windows a long name is cut off, so that the whole path stays below the 260 signs that many programs open |
| `to_trash(file)` | For "undo that" |

A Mac is asked by the kind of file, in `mac/system.rs`. Windows is asked in `windows/opens.rs`, which also gives the file to the app in
the way that the app has told Windows. Only that reaches an app from the store. Windows says that a file is open as soon as the program
runs. So `windows/show.rs` waits until a window has the name of the file in its title.

Windows locks a file that is open, and a Mac does not. On both, most apps put a small file beside it as long as they show it, and
`write_over` looks for that one. The app that comes from the maker of the Mac does not: it works on a copy of its own and never writes
into the file. So only its window tells that somebody works there. `slides::close` of the core closes that first, and if the app asks
whether to save, it stays open.

### Writing, keeping and taking back

`crates/openctrl/src/slides.rs` is the `Presenter` of the core. `Tools::slides` gives one `Slides` for the whole app, and every command
or call of a coding agent begins a `OneCommand` with it. An AI hears of presentations only where it gives one. The list of tools for
coding agents is made in another program, so it has a switch of its own, `PRESENTS` in `openctrl-agent/src/helper.rs`.

| Part | What |
|---|---|
| `slides.rs` | `write` makes the file, asks the signal once more and puts it into its place. `open` takes only a file that openctrl wrote, and judges the app a second time. The newest picture is made anew from its pixels, so it is upright and says nothing about the place where it was taken |
| `slides/version.rs` | What openctrl has written into one file. Somebody has worked on it since if its SHA-256 sum and the sum of `what_shows` are both others |
| `slides/kept.rs` | The content of the last 20 in `slides` in the folder of openctrl, a file for each. It follows a file with another name in the same folder. The content goes when the file has been missing for an hour, and after 30 days if its folder is away, too. `Slides::keeps_tidy` looks at every start and every half an hour |
| `slides/deed.rs` | What "undo that" takes back. A new file goes into the trash, and a changed one gets what stood in it before |
| `slides/desk.rs` | The computer around it: folders, app, trash, fonts, library. `slides/fake.rs` is the one for tests |
| `engine/taking/lately.rs` | Which deed "undo that" and "do it again" are about, of the person and of coding agents. A picture that was saved without the editor counts, too. With the editor or the window for cutting in front, `studio/engine_did.rs` of the UI crate decides first whether they are about that window or about the engine. The words are in `slides/back.rs` and `indian/slides/back.rs` of the core |
| `engine/taking/presented.rs` | Carries that out. It closes the window first, with `slides::close` of the core |
| `engine/agents/rest.rs` | Tells the person where a presentation is whose last portion never came |

**One command is one deed,** however many slides and files it wrote. `Lately` holds the last 12. Portions that an agent sends in several
calls are one deed, too, as long as more slides were announced, whatever it does in between. Each "undo that" goes back one deed and ends
where something else was done before. "Do it again" brings back the one that went last, as long as nothing else was done since. Questions,
and calls that only look or read (`Step::only_looks`), are nothing that was done.

**Nothing is taken back that is not openctrl's any more.** If somebody has worked on the file, if its window does not close, or if the
app saved something while it closed, the file stays as it is, and the person hears that.

## An operating system

Version 0.3.0 runs on macOS and Windows. On Linux the core and its tests run, and `main` only says
`openctrl runs only on macOS and Windows so far.` These things are prepared for it: `System::Linux` with a text for the AI in
`task/computer.rs`, the local connection in `openctrl-desktop/src/link/unix.rs`, and the plain half of `seen/`, which every system
can use.

### The order of work

1. **`Desktop`**, first only `look`. Then an AI can answer questions about the screen.
2. **`find` and `act`**, with the checks before each input, and **`StopWatch`**. Never one without the other.
3. **`settle`**, pictures and the words in them.
4. **The key store**, apps, permissions, the lock of the screen.
5. **The windows of openctrl**: the bar, the settings, the shortcut.
6. **Speech**: microphone, the key that is held.
7. **Installer and updates**: see [release-and-update.md](release-and-update.md).

### The trait `Desktop`

It is in `screen.rs`. Everything that decides something with what was read is already in `openctrl-desktop/src/seen/`. Read the
window into a list of `seen::tree::Node`, and use what is there.

| Function | Needed | Without it |
|---|---|---|
| `look(picture)` | always | |
| `find(action, look)` | always | |
| `act(approved, signal)` | always | |
| `settle(limit)` | always | |
| `look_at_front(picture)` | to be faster | `look` runs, and reads the names of the other windows, too |
| `words(picture)` | for an AI that sees | No picture ever leaves the computer |
| `copies()` | to know that something was copied | Nobody can tell |
| `in_front()` | for dictation into a field | Nobody can tell what has the keyboard |
| `person_did()` | to go on after the person went to another window, and to look again after they typed | Nobody can tell what their hands do, and the AI has to bring the window back |
| `person_clicked_here()` | the same | The same. It is about the window that the click reached at that moment, and not about what lies there later |
| `out_of_sight(look, controls)` | for "show numbers" | Numbers also stand on what is covered |
| `texts_in(window)` | for `watch` on a window behind | `This window cannot be read.` |
| `person_left()` | to let the display go dark | It stays on |
| `leaves()`, `goes_on_with(left)` | for coding agents from outside | Every step with a number from the call before is refused, because each call has a desktop of its own |

Whoever wraps a desktop, as the benchmark does, passes on every one of these. What is left out compiles all the same, and then
nothing says that it is missing.

What the four main ones have to guarantee:

**`look`**

- It reads the front window, and never hangs at a huge page. Both systems stop after 1 s (`LOOK`) and tell with `cut` that
  something is missing.
- The value of a password field is never in it.
- In a browser, an address that cannot be read is `Some(Err(Unreadable))` and never `None`. `None` means that this is no browser.
- The picture shows the same moment as the controls, and only the windows of that app.
- The numbers of the controls count for this look only. Both systems keep the last 64 looks, because an AI plans many steps from
  one.

**`find`**

- It finds the control again by role, name, place and row. If several fit, it says `Trouble::Several`. If none does,
  `Trouble::Gone`, or `Trouble::Slow` if the app answered too slowly to read everything, although it could be read before.
- Everything in the `Target` comes from the system at this moment, never from the look or from the AI.

**`act`**

- It looks at the signal and at the lock first.
- It accepts only the action and the target that `find` found last. Then it searches once more and compares.
- Before each single input: signal, focus, signal.
- If the app does not answer during that search, it says `Trouble::Slow`, never `Trouble::NoAnswer`: after `NoAnswer`, a risky step
  counts as one that may have happened.
- If something was sent and nobody knows what came of it, it says `Trouble::Unclear`.

**`settle`**

- It waits for signals of the app, and never longer than `limit`.

**The fields of `Target` decide how good the rules are.** The meaning of each stands beside it in `screen.rs`. An empty field is
not always the safe one:

| If this is missing | The rules |
|---|---|
| `complete` is `false` | are stricter: nothing is sent without a question |
| `language` | are stricter: words that they do not know ask |
| `runs` | **are milder:** a file is judged by its name alone, so a program that is not called like one opens without a question. Only in the file manager of Windows a name without a known ending asks, as long as it is not `Some(false)` |
| `window.address` is `None` | **are milder:** they take the window for something else than a browser, and look at no page |
| `inner_pages` | **are milder:** a payment page inside a shop is not seen |
| `pressed_by_key` | **are milder:** Return is not judged as the button that it presses |
| `menu_item` | **are milder:** a shortcut is judged by its keys alone, and not by the command of the app |
| `control.frame` is `false` | **are milder:** a click into the middle of a whole page is allowed |
| `selected_text` | **are milder:** a long text that is selected can be replaced without a question |
| `names_there` | **are milder:** a name that the app gives to a point, such as the line of an order on a chart, is not judged |
| `fields`, with `complete` set to `true` | **are milder:** nobody sees that a text is written which a button would send |
| `ticked`, `chosen` | **are milder** where nobody is asked: something that a shop has chosen in advance is not noticed |
| `selected` | cannot say in the question which files it is about |

So if the system cannot tell one of the milder ones, `find` has to fail, say `Some(Err(Unreadable))` for an address, or leave
`complete` at `false` for what stands around the control.

Three things that are easy to forget:

- `openctrl` must not see its own windows as something to work in, and they must not be in a picture for the AI.
- A computer that is locked or shows a question of the system is no place to work in (`Trouble::Locked`).
- One answer of an app that hangs must not hold up a task. Both systems wait at most 250 ms for one.

### Everything else that the system has to give

The app calls these functions of `openctrl-desktop` by the same names on both systems. Each system has a few more for itself, such
as `stop::who_hides_keys` on a Mac.

| Module | Functions |
|---|---|
| `stop` | `StopWatch::start`, `StopWatch::for_task(signal)`, `StopWatch::for_recording(signal)`, `StopWatch::prove(limit) -> StopProof` |
| `press` | `last_press() -> Press` |
| `session` | `is_locked`, `StayAwake::new` |
| `keys` | `keep`, `read`, `is_there`, `forget` |
| `apps`, finding | `installed`, `id`, `of_process`, `browser`, `editor`, `file_manager`, `for_pages` |
| `apps`, opening | `open`, `visit`, `show_in`, `open_settings` |
| `permissions` | `Permission::ALL`, `granted`, `ask`, `wait`, `can_control` |
| `hold` | `CHOICES`, `HoldWatch::start`, `HoldWatch::is_watching` |
| `microphone` | `list`, `record`, `permission`, `ask`, `computer_plays`, `others_record`, `who_records`, `SETTINGS` |
| `playing` | `Playing::of`, `Playing::next`, `is_possible`, `is_in_a_call` |
| `projects` | `Here::new` |
| `language` | `of_system` |
| `login` | `is_on`, `turn` |
| `link` | `Place`, `Listener`, `Line` |

What they have to guarantee:

| Module | Guarantee |
|---|---|
| `stop` | Esc twice stops, and nothing else does. For a task it tells `person` what the hands do, and for a recording nobody. `prove` sends a marked, harmless event and sees it again |
| `hands` | Nothing is done with the real pointer while the person holds a button. It waits for a hand that moves the mouse, but never longer than 2 seconds for one step. No app is put in front of a window of openctrl in the middle of a word |
| `person` | What the hands of the person did last, and which window they clicked into. Never which key it was |
| `press` | Whether a person or a program pressed last. If both did within a second, it was the program |
| `session` | Nothing happens behind a lock. The display stays on while a task runs |
| `keys` | The key store of the system and nothing else. `is_there` never asks the person |
| `apps` | No other app can simply choose the same `id`. The lists of the safety rules use it |
| `permissions` | On a system without permissions, `granted` is always true |
| `hold` | It notices a held key, and changes or holds back none |
| `playing` | The sound of one app. If nobody can tell who uses a microphone, `is_possible` says no, because of calls |
| `projects` | It opens folders and pages, and starts no program |
| `link` | Only a program of the same person on this computer gets through |

The modules `closing`, `press`, `screenshot` and `seen` are the same for all systems.

### Outside of `openctrl-desktop`

| Where | What |
|---|---|
| `crates/openctrl-core/src/task/computer.rs` | What the AI has to know: shortcuts, settings, the file manager |
| `crates/openctrl-core/src/safety/places*.txt`, `places.rs` | Ids of password managers, wallets, terminals. **Not safe without** |
| `crates/openctrl-core/src/safety/reach/settings.rs` | The pages of its settings: which are open, and which stay closed |
| `crates/openctrl-core/src/safety/typing/keys.rs` | What its shortcuts do |
| `crates/openctrl-core/src/screen.rs` | `FILE_MANAGERS` |
| `crates/openctrl-ui/src` | `panel`, `menu_bar`, `shortcut.rs`, `place.rs`, `text_input.rs`. `lib.rs` is empty elsewhere |
| `crates/openctrl/src` | `main.rs`, `system.rs`, `tools.rs` (`desktop`), `hint.rs`, `home.rs`, `ending.rs`, `voice/hands_free.rs` |
| `crates/openctrl-speech/src` | `helper.rs`, `space.rs`, `speech.rs` |
| `crates/openctrl-update/src` | `place.rs`, `handover.rs`, `archive.rs`: where the app lies and how it is replaced |
| `scripts/`, `.circleci/` | Building, packing and testing |

`rg -n "target_os|cfg!\(windows\)|cfg\(windows\)" crates` shows every place.

### Tests

- Everything in `seen/` runs on every system already.
- Write a file like `mac/on_screen.rs` or `windows/on_screen.rs`. It opens a window with known controls
  (`crates/openctrl-test-app` on a Mac, `windows/test_window.rs` on Windows) and checks every action on it. Such tests are marked
  `#[ignore]`, because they take over the keyboard.
- Some checks are worth more than all others: Esc twice in the middle of a long text. Another window that comes to the front while
  typing. A control that changes after the yes. A password field. A locked screen.
- The benchmark in `crates/openctrl-bench` works with the apps of a Mac so far.

### Checklist

- [ ] No click, key or text leaves without `Approved`.
- [ ] The signal is asked before every single input, and once more after the check of the focus.
- [ ] The proof of the stop keys fails if the system hides the keys.
- [ ] No field of `Target` that makes the rules milder is left empty in silence.
- [ ] The value of a password field is never read, and never in a look, a target, a picture or a log.
- [ ] The safety lists have the ids of this system, taken from the apps themselves or their makers.
- [ ] What openctrl switched on in other apps is taken back, also after a crash.
- [ ] Every upper limit in time holds with an app that hangs.
- [ ] CI runs on this system.
- [ ] The pages of the guide name what is different there.

## Before you hand it in

```bash
scripts/check.sh
```

It runs the same checks as CI: the rules of the repository, the format, the lints with warnings as errors, and all tests. What
needs a real screen, and how to run it, stands in [building-and-testing.md](building-and-testing.md).

- [ ] A test fails without your change.
- [ ] `cargo fmt --all --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings` say nothing.
- [ ] It was looked at on macOS and on Windows, or the text says plainly that one of them was not tried.
- [ ] The words for the person are short, and say what they can do.
- [ ] The pages in `docs/` that speak about it are up to date.
- [ ] What you measured stands in `docs/benchmarks/`. What you did not measure is not claimed.

Questions and faults: https://github.com/marketcalls/openctrl/issues.
