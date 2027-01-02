# openctrl 0.1: the core, on the Mac first

Date: 2026-12-28. Status: approved by the owner on 2026-12-28. This page says what was planned and why. How the finished program
works is in the pages for [developers](../developers/how-it-works.md) and in the [reference](../reference/).

**Planned for 0.1, and not built yet:**

| Planned | Today |
|---|---|
| A finished card with Undo, several steps back | "Undo that" asks the AI to take back what the command before has made |
| An activity log, and a problem report without personal content | Nothing is written down about finished tasks. The benchmark keeps its own numbers |
| One command handed over from a terminal | Coding agents use the [MCP server](../guide/mcp.md). A terminal only gets `--help`, `--version` and `--permissions` |
| Adding to a task by typing while it runs | By voice only |

How to read this: **[Decided]** came from the project owner. **[Call]** is a choice made while writing this, open to
correction. Every number under "Targets" is a goal, not a measurement.

## Intent

Build openctrl: a public, open-source desktop app that carries out what you ask by working the apps on your computer, for
macOS, Windows and Linux. It should respond fast, use little memory and be easy for anyone to use, with its own native look
and a complete feature set. [Decided]

## Rules for the whole project

- **All Rust, native UI in GPUI.** [Decided]
- **Every feature in the [feature coverage list](feature-coverage.md)**, on all three systems. [Decided]
- **The user picks the AI:** the agent they already have, on its plan, or their own API key. [Decided]
- **A look of its own.** The owner picks it from mockups before any UI is built. The logo is chosen: a pointer that moves in
  quick steps, in `assets/logo/`. [Decided]
- **No brand names** in code, comments, documentation, README, file names or test data. [Decided] Exceptions are names the
  product cannot work without: the operating systems, the libraries in the build files, the AI a user has to choose between,
  app identifiers needed for safety rules, and license notices that libraries and models require. [Call]
- **Everything is written fresh.** No code, text, sounds or images are copied from another app. [Call]
- **License: Apache 2.0.** [Decided]
- **Published regularly** to the public repository, as described in `CLAUDE.md`. [Decided]

## The whole product, in order

Each stage gets its own design. This document covers the first in full.

1. **Core on the Mac:** typed commands, coding agents, API keys, and speech to text (this document).
2. **Core on Windows,** with speech to text. **0.1.0 is released when stages 1 and 2 are done.** [Decided]
3. **Core on Linux:** X11 in full, Wayland marked experimental.
4. **The rest of voice** on all three: wake word, spoken replies, editing by voice and more.
5. **Full desktop features:** drawing on screen, watching the screen, skills, files, scripts, calendar and more.
6. **More connections:** browser extension, local models.
7. **Launch:** signed installers for all three systems, updates that install by themselves, finished onboarding.

Windows and Linux come before the rest of voice so that Mac-only assumptions show up early. [Call]

## Goals for 0.1

- Ask in openctrl or in your coding agent, and openctrl does it in your apps, on the Mac and on Windows. [Decided]
- Hold a key and speak: the words appear in the bar, or in the field you are typing in. They are recognized on your computer.
  [Decided: speech to text in 0.1 on both systems. How it works is a call.]
- Common commands run with no AI call.
- One AI reply carries out many steps.
- Work starts before Return is pressed, without touching anything on screen.
- A task that worked can be repeated without the AI.
- The app can check for a new version and update itself with one click. [Decided]
- A benchmark that anyone can run, with raw results published.

## Not in 0.1

Everything the coverage list puts in stages 3 to 7. Scripts and shell commands wait for stage 5 on purpose: they carry the
most risk, so the safety rules have to prove themselves first. [Call]

## What would make it a failure

- It is fast but does the wrong thing, or sends, deletes or buys without asking.
- It claims speed that others cannot reproduce.
- It repeats an old task with last time's content.
- It types into its own window, or into a window that came to the front by itself.

## Targets

Measured on one Apple Silicon Mac, release build, at least 5 runs per task. Each benchmark report names the hardware class,
system version and AI model.

| What | Goal | Limit |
|---|---|---|
| Memory while idle, window hidden, no agent running (physical footprint) | 60 MB | 100 MB |
| Processor use while idle | under 0.5% of one core | 1% |
| Shortcut to ready for typing, 95th percentile | 50 ms | 100 ms |
| Return to first action, commands without AI, 95th percentile | 35 ms | 50 ms |
| Return to AI request sent, text only, median | 60 ms | 120 ms |
| Return to AI request sent, with a masked screenshot | set after the first measurement | |
| Return to first action, simple request, fast model, median | 1 s | 2 s |
| Tasks done correctly | 95% | 90% |
| Repeated task against its own first run, median of the per-task ratios | 10x faster | 5x faster |

- The repeat ratio covers only tasks that needed the AI the first time. Local commands are reported separately.
- No 10x claim is made for first-time tasks: most of that time is the AI model. The README says so.
- Masking is never skipped to meet a target.
- Missing the limit for correctness, or failing any safety test, blocks the release. Missing a speed limit does not: the real
  number is published and nothing is claimed. Memory has its own stop rule (step 1). [Call]

## Approaches

| | Trade-off |
|---|---|
| **A. All Rust, UI in GPUI** (picked) | One language and one codebase. Its popup window does not take focus on the Mac, and it has Windows, X11 and Wayland backends. Idle memory is unproven, and speech on Apple's Neural Engine takes more work in stage 4 |
| B. Rust core, thin Swift layer on the Mac, Rust UI elsewhere | Easiest access to Apple's speech hardware, but two UIs |
| C. All Rust, another native UI framework | Probably lighter, but no way was found to keep its window from taking focus on the Mac, and its license asks for more |
| D. A separate native app for each system | Best fit per system, but everything is written three times |

The owner chose native Rust for everything and then the recommended GPUI. [Decided]

## Design

### Parts

One Cargo workspace. [Call]

| Crate | Job | Knows about |
|---|---|---|
| `openctrl-core` | Task loop, action types, local commands, safety rules, learned tasks, timing | Nothing about the OS, network or UI |
| `openctrl-drivers` | The AI side: API providers and plan sign-in | `core` types |
| `openctrl-agent` | The helper that a coding agent starts. Passes calls on and decides nothing | `core` types, and the line to the app |
| `openctrl-desktop` | Reads controls, acts, captures and watches for changes: the versions of the `Desktop` trait for each system. The trait itself is in `core`, so that the task loop can run against a fake one | `core` types |
| `openctrl-update` | Finds, checks and installs a new version, and brings the old one back if the new one does not start | Nothing of ours |
| `openctrl-ui` | Command surface, reply card, question card, settings, menu bar icon | `core` events |
| `openctrl` | The app: connects the parts | All |
| `openctrl-bench` | Runs and scores benchmark tasks | Talks to the app from outside |

`core`, `drivers` and the `Desktop` trait must compile on Windows and Linux from the first commit, checked in CI. The UI stays
behind its own crate so that the framework can be replaced if GPUI misses its memory limit. GPUI is pinned to exactly 0.3.0. It
has no menu bar icon and no window that lets clicks through, so those two use the system directly.

Threads: the main thread belongs to GPUI. Accessibility calls block, so they get their own thread. Networking runs on a
small async runtime. Stop detection gets its own thread and never waits for the others.

### Who does the thinking

Two ways to work, both in 0.1. Whichever is used, every action passes the same safety rules in `core`.

```
 A. from your coding agent                 B. from openctrl
    you ask in the agent                      you ask in openctrl
           |                                         |
           | tool server (MCP, local only)           | your own agent on this computer,
           |                                         | or your API key
           +------------------+----------------------+
                              v
                    safety rules -> your apps
```

**A. From your coding agent.** openctrl includes a local tool server using MCP, the open standard. It is off until the user turns
it on. The user then adds it once to their agent with a copy-ready line from Settings, and the agent can see the screen and act.

- The agent starts a small helper program, which reaches the app through a socket that only this user can open. There is no
  network port, so no website or other computer can reach it. The switch in Settings is the yes for all agents, in both modes.
  [Decided, 2027-01-01]
- When the agent takes a call back or ends, openctrl stops before the next step. Whatever the agent sends next is not carried out:
  it first hears which steps had run, because many agents send the same list again.
- One call takes at most 52 seconds. Then it ends and says which steps ran, and the agent sends the rest in a new one. A question
  that would have less than its 45 seconds waits for the next call.
- Between two sentences of a dictation, agents are told to come back later. Otherwise the next sentence would go to them. As soon
  as the text is gone from its field, because it was sent, they may begin.
- The agent runs under its own sign-in, which openctrl never sees.
- A question that needs a yes appears in openctrl's own window. No answer within 45 seconds counts as no, because an agent may
  give up after 60 and try again.
- openctrl cannot limit what an agent does with its own tools, such as its shell, and Settings says so.

**B. From openctrl, with your own agent or a key.** This is the way that openctrl offers first. [Decided, 2026-12-30]

- **Your own agent:** openctrl starts the Claude Code, Codex, Antigravity or OpenCode that is on the computer, in the background
  and under the sign-in that it has. The user needs no key and connects nothing. The agent's own tools are off, openctrl checks
  that, and every step it wants goes through the safety rules. Claude Code and Codex only think. Antigravity and OpenCode carry
  out the task themselves, and openctrl is the only tool they have. The details are in `docs/plans/own-agent.md`.
- **An API key,** for any model at any provider: a short menu, about 80 more services that are found by typing a part of the name,
  and an address for any other service or local model server that speaks the common OpenAI format. The model list is searchable,
  the newest first, with prices where they are published. The services and models come from a public list that each release takes
  along, and `third-party/models.dev/README.md` says who decides what is in it. A person checks every address, because that is
  where the key goes. The app loads nothing from that list by itself: it asks the chosen service for its models, so newer ones
  are there too, without a price. Someone who used a service from the long list once can go back to it by saying its name.
  OpenRouter, Anthropic and OpenAI are tested before every release. For the rest, Settings says that they should work but were not
  tested, and a short check shows whether the chosen model can see pictures and use tools. An address outside this computer must
  use https. [Call, from the owner's question about any model and any provider]

openctrl never reads, copies or passes on another app's sign-in, and never starts an agent on a subscription unless that company
allows it. [Call: the terms of the AI companies differ, and breaking them could cost users their account]

As read in December 2026, and to be read again before each release:

| | Way A, from the agent | Way B, from openctrl |
|---|---|---|
| Claude | Claude Code, under the user's own sign-in | The unchanged Claude Code, if the user signed in there and the publisher of the app agrees to Anthropic's commercial terms. Or an API key. No other app may offer the Claude sign-in or use its tokens |
| ChatGPT and Codex | Codex, under the user's own sign-in | Codex, which local open-source apps may build on. Or an API key |
| Google | Antigravity, under the user's own sign-in | The unchanged Antigravity, with its own loop and openctrl as its tool. Not as a mere way to its models. Or an API key |

One sentence of Anthropic's page still leaves room for doubt, and the owner decides about it before a release
(`docs/plans/own-agent.md`).

The quick pick asks for the fastest service among hosts that keep no data, where the provider offers that, and Settings names
those hosts. If none is available, openctrl says so instead of quietly using another.

**How it decides** (ordered by the owner on 2027-01-02). The person chooses one of five ways, with any AI that they have. Plain orders
need no AI in any of them, and the standard needs nothing besides the AI.

| Group | Way | Who decides what openctrl cannot do alone |
|---|---|---|
| AI only, the standard | AI only | The AI, with fewer requests. It is told that openctrl waits and checks by itself |
| | AI only, as before | The AI, as in version 0.3 |
| AI + Decisions, recommended, needs a key | Decisions first | A decision model picks each press. The AI gets what is unsure, what is held back and what is more than a press |
| | AI and decisions together | Both begin at the same moment. The first sure answer counts, the other one is dropped |
| | Sort first | The decision model says who gets the order, and then that one does it |

*State: all five are built, with the page "Your AI" in the settings, the choice by voice, the five sources and their keys. All of it was
tried with pretend services and a pretend computer. Nobody has tried it with a real key and a real app yet, nor on Windows.*

- **A decision model** writes nothing and plans nothing. It gets the order, what was done for it, and the names of the controls, all
  masked and without a picture. It says which one fits and how sure it is. What goes between it and the core is in
  `openctrl-core/src/ai/decision.rs`. Nothing that the model writes gets into openctrl, only its choice from the list.
- **Five sources:** Gemini, OpenAI, and over OpenRouter Gemini, OpenAI and Jev. A key that the person already uses for their AI at that
  company counts. The sign-in of a coding agent never does. Without a choice it is Gemini before OpenAI before Jev, each one at its
  own company first, because then one company less gets the order. [Call: the order of the three is the owner's] If the person chose
  one and its key is missing, none takes its place, because that company would get what they say.
- **Each model has its own limit of certainty:** 0.92 for Gemini, 0.97 for OpenAI, 0.96 for Jev, from a test on a pretend computer.
  Below it, the order goes to the AI.
- **It gets no way around the safety rules,** in YOLO mode and in safe mode. Only the rules can make an approval. However sure it is, it
  never presses what sends, pays, deletes, accepts, buys, signs in or sets something, no button whose name is not known to lead on, no
  name that openctrl cannot read, no button beside a price, nothing in a dialog that asks something or in a window that shows a total,
  nothing in another room or file than the one that was named, and nothing if the list was cut. All that goes to the AI, without a
  question to the person. Whatever the rules would only let pass because the person ordered it goes there, too.
- **When it is asked:** only for an order that looks like presses, and only in a window in English, because the rules cannot read the
  names in another one. A text, slides, a question, something to switch on or off, and what takes thought are for the AI at once, and so
  is a picture or a video that somebody is to get. "Decisions first" asks before each request to the AI, until the decision model is not
  sure twice in a row or its answers have cost a second. The other two ways ask once for each order, because there one press has to be
  all of it.
- **"Done" from it counts** only if the AI took no part in the order, its last press changed something, and nothing speaks against the
  end, such as a page that nobody has seen or a text that says that something went wrong. Otherwise the AI looks. An AI that goes on
  hears what was pressed.
- **Nobody waits for it:** after one second without an answer, or if the key or the credit is gone, the AI does the order as always,
  once, and the person hears of it once. With the AI alone, and while nobody orders anything, no decision model is asked.
- **A source that does not work rests:** an hour if its key is refused, has no credit or does not reach the model, a minute if it stays
  silent, and 5 minutes if it does so again, makes no sense or is slow three times in a row. All sources with the same key rest
  together, unless only one model is missing. From the next order on, the next one with a key takes its place, unless the person chose
  the source. A new key is tried at once. [Call]
- **All of it can be set by voice,** and no AI hears it: the way, the source, what is on now, and a key. "Use the key I copied" takes it
  from the clipboard, the only time that openctrl looks there. It goes to nobody but its own company, is kept only if it works, and is taken
  off the clipboard. Only a good key without credit is kept as well, if there is none yet. Whoever names a source while the AI decides
  alone gets "Decisions first" with it. While a task runs, as an answer to the AI and right behind a dictated text, only a sentence that
  can mean nothing else counts, such as "use sort first", because "and sort first" is a part of an order. [Call]
- **What the decisions cost counts for the limit of the day.** Once that is reached, the AI decides alone. [Call]

**The provider library is `rig-core`** (MIT license). It speaks to more than 20 providers from inside the app, so users do not have
to run a separate gateway. It passes on a step while it is still being written, sends pictures, and supports prompt caching and
the setting for hosts that keep no data. It replaces three hand-written connections. [Call, suggested by the owner]

- Only the provider part is used. The task loop, the tools and the safety rules stay in `core`, and plugins that reuse another
  app's sign-in are never included.
- It changes a lot: all seven main versions from July to November 2026 had breaking changes, up to 47 in one. So it is pinned to
  an exact version and stays behind openctrl's own interface in `openctrl-drivers`. No other crate may use its types.
- What it adds to app size, memory and time to the first action is measured in step 5. If it breaks a limit, the three tested
  providers get their own small connection instead, and nothing else changes.

**Many steps per call.** In a first test, a coding agent needed about one second for each separate call. So the tool server
offers few tools, and the main one takes a list of steps:

| Tool | Does |
|---|---|
| `see` | Front app, windows and controls as text; a masked screenshot when asked for |
| `do_steps` | Runs a list of actions in order, stops at the first failure, returns what happened and the new controls |
| `ask_user` | Shows a question in openctrl's window |

A picture is returned as an image only, without a structured copy beside it, because one of the agents then drops the picture.

### How a command runs

```
typed text
   |
   v
1. local command?  --yes-->  safety rules -> act (no AI)
   | no
   v
2. learned task?   --yes-->  each step: safety rules -> act -> check --mismatch--> 3
   | no
   v
3. AI: request + front app + windows + controls + screenshot
        |  streamed reply with a list of steps
        v
   each step: safety rules -> act -> wait until the screen settles
        ^                                                    |
        +---------- results and the new controls ------------+
```

**Before Return.** When the command surface opens, openctrl reads the controls and takes the screenshot, and refreshes them when
the screen changes. With the first letter or word it connects to the AI, because the surface can stay open for hours. The
connection opens without the key or any words, and stays open for about two minutes.
Nothing else is sent and nothing on screen is touched until the user presses Return.
Starting the AI's work earlier is part of voice (stage 4), where speech shows when a sentence ends.

**1. Local commands.** Open, switch to, close or quit an app, or end one that hangs; open a website; scroll; press a named
shortcut (copy, paste, undo, new tab and similar); tile or move a window; volume, brightness, media keys, dark mode; a screenshot.
In English, and the everyday ones also in the Indian languages that openctrl knows. Only a request that matches completely runs
here, also if it says the same in everyday words. "Open my mail and reply to Sam" goes to the AI. "Press Save" runs here only if
exactly one control that can be used has that full name, the list of controls is complete, and an open dialog contains it. On the
Mac, dark mode asks for one more permission on first use, brightness uses the brightness keys, and an open tab
is reused only when its address can be read.

**2. Learned tasks.** See below.

**3. AI loop.** The first request holds the user's words, what "this" may refer to (selection, control under the pointer), the
front app, open windows, up to 150 controls of the front window (role, name, value, enabled, a short id), and a screenshot
taken at the same moment. Menus and dialogs come first in the list, then what can be used, then text, and it says when it was cut.
If an open menu or list holds more than 150 entries, the model gets all of them that were read (up to 400) and nothing behind it.
Of a web page it says whether it goes on above or below, and that `read_text` also gives what is not in view. Of a list in any
other app it says the same, and that scrolling or searching shows more.

**When the screenshot is left out.** Text alone is known to fail in some native apps even when their list of controls is
long. So the picture is sent by default, and left out only for:

- requests that only open an app or a site;
- general questions that have nothing to do with the screen;
- kinds of app that passed the experiment in step 5 below.

If a step fails after a turn without a picture, the next turn has one. When speed and correctness conflict, correctness wins.

The model answers with a list of actions. Each runs as soon as it has fully arrived, and one that was cut off never runs. The
first failure stops the rest, and the model gets what happened plus the new controls. A task has no highest number of AI turns,
because a long job is not wrong. [Decided, 2027-01-02] What ends it is that it gets nowhere. After three turns that changed
nothing, or six that only led to what was there before, the AI hears that it needs a way that it has not tried yet. After as
many again, openctrl stops, says what it tried, how many messages it has sent and what it did last. The next command knows who
already got a message. "Done" is not accepted while the last action changed nothing. Words the user adds while a task runs end
the plan: no further step of it runs, and the model hears them in the next turn. While the user speaks, the task waits. A coding
agent gets the words with its answer.

**Short words mean something by themselves,** in English and in the Indian languages that openctrl knows, and need no model:
"stop" ends the task, "wait" and "no" hold it until the user says more, "go on" continues it, also after a problem or a limit,
"forget that" begins anew, and "bye" closes the bar. With nothing running, "stop", "no", "okay" and "thanks" start no model. If
the model has just asked something, "yes" is the answer to that. If an app asks something, openctrl says once more how to answer
it. "Try again" right after a short command that did not work repeats that command, and not the task before it. If a part of it
may have been done already, openctrl says so and repeats nothing. After an hour, a mere "yes" continues no task any more. The time
while the computer slept counts, too.

**Browsers and many web-based apps** build their list of controls only when asked. openctrl asks when such an app comes to the
front, and waits up to 2 seconds the first time. Afterwards it puts the setting back, also after a crash. If a browser's address
cannot be read, its window is treated as hidden.

**A reply that is of no use** is not asked for again in the same words, because the same would come back. The AI hears what was
wrong with it: empty, too long, or which step nobody understands. After three in a row, the task stops and says so. A model that
thinks in circles is ended after 64,000 letters and asked once more. After that openctrl says that another model may help.

**How long it thinks.** Most requests take a few presses, and there every second counts, so the AI thinks little. It thinks longer
if the task is to write, build, compare or explain something, from the fourth request on, and once a step did not work. After a
second trouble it thinks as long as it needs. It never goes back within one task, because each change makes the service read the
talk anew. Only services that are known to understand this setting get it. What it gains is not measured yet.

**Nothing happens twice.** A reply that broke off on its way is asked for again unchanged only if none of its actions has run.
Otherwise the next request says what was already done and includes the new controls. A step that sends, pays, submits or deletes
is never repeated by itself, whether by the AI, a learned task or the last look at the end. If its result is unclear, openctrl
says so and asks. After a fault in openctrl itself, the next request still says which steps were done, and which one may have
been.

**Actions:**

These were the first names. The steps as they are called today: [Steps](../reference/steps.md).

- Apps and windows: `open_app`, `close_app`, `open_url`, `focus_window`, `arrange_window`, `switch_tab`, `close_tab`,
  `open_settings_page`, `system_control`
- Controls: `press`, `set_value`, `menu`, `hover`, `double_click`, `right_click`, `drag`, `draw`, `scroll`
- Text: `type`, `key`, `replace_text`, `select_text`, `read_text`, `read_on`, `copy_text`, `clipboard`
- Seeing: `look`, `zoom`, `press_text` (text found by OCR), `click_at`
- Flow: `wait_for`, `watch`, `listen`, `ask`, `say`, `show`, `done`

**Right place, right moment.** These checks run directly before every action:

- *On a control:* it is found again by role, name and place in the window. In a list, a table or a repeated group, the text of its
  row must match too, because rows move up when one goes away. Gone, changed, or more than one match: the step fails. The position
  of a slider may change meanwhile, because it moves by itself while something plays.
- *Text and keys:* every such step names its app, window and control. If these do not have the focus, the list stops. A step
  never takes its target from whatever happens to be in front. Typed text is checked again while it goes in. One key can
  already be on its way when another window jumps to the front, and nobody can call it back: up to 20 letters on a Mac, one on
  Windows 11 and up to three on Windows 10. openctrl notices it, stops and says so. Code and long texts that are pasted are one
  key, so if it comes to that, the whole part gets there.
- *If the person clicks into another window or types there,* nothing of openctrl goes to that window. It waits until their hands
  have rested for a second and hold nothing down. After 5 seconds the first half second without a key or a click is enough. Then it
  puts its own window in front again and does the step that was not done. What may have happened already is never done again. If they
  do not pause for 10 seconds, or after three times within one step, the AI hears it and decides. The owner wanted this on
  2027-01-01: one click of theirs had ended the work. A window that comes up by itself stays in front as before, and so does a
  private one. The same holds for the picture of a long page and for a picture that is put into an app, which need no AI. What came
  of a step is never judged by the person's window, and the AI takes no window from under their hands either.
- *If the person clicks or types in the window that openctrl works in,* nothing is written, pasted, sent, paid or deleted
  before the AI has looked again. They may have pressed the same button themselves, or have opened another chat. "Insert it" has no
  AI, so it compares the window itself, and if something else is open there, it says so and pastes nothing. A video goes to the
  place that was open at the order, also if its file took minutes and the person is elsewhere by then.
- *`click_at` and `press_text`:* the screenshot was taken after the last action that ran, and the area around the point still
  looks the same.
- *Spoken commands* without AI count for the window that was in front when the person began to speak. If another app or a new
  question came up since, openctrl does nothing and names it. A key that is pressed several times stops there, too.
- After Resume, everything is checked again.

**Drawing over the screen.** With `show`, the AI draws for the person: a box, a circle, an arrow, lines or words on what is there,
and a board beside it for a chart, a diagram or a few lines of text. It presses nothing and sends nothing, so nobody is asked.

- A mark is checked like a click: if the control is gone, or if the window looks different there, nothing is drawn.
- Every click goes through it, it never takes the keyboard, and openctrl's own pictures of the screen leave it out.
- Marks go away with the next step, click, key or scroll, and when the window under them moves or another one comes to the front.
  A board stays.
- "Clear that", "stop", Escape and the next command take all of it away, and so do five minutes.

**Settling.** After an action, wait for accessibility notifications to go quiet, and for the control the next step needs.
A blinking caret and anything that was already moving before do not count. Never a fixed pause. At most 4 seconds: a step whose
control has not appeared by then fails.

**The AI is told so** (decided on 2027-01-02). It is told that openctrl waits after each step by itself, so it waits only for what an
app loads late, for a few seconds, and after a link or a search for something that only the new page has. It is also told that
openctrl checks the last step, so "done" belongs into the same reply as the step that finishes the task. This is for every AI that
openctrl asks, unless the person wants it as in version 0.3: with "AI only, as before" these two sentences are missing, and three
older ones are worded as they were. What was added for safety stays in the text, and every check below counts in that way, too.
Coding agents have a text of their own, and it stays as it is. On a pretend computer, orders with several steps ended about 12 to
15 percent sooner with the two sentences. In the real app it is not measured.

**At the end,** the AI has to look at the screen once more if there is a sign that something was missed: the last step failed or
changed nothing, a dialog came up, also one inside a page, the page was still loading after a button that finishes something, or
the form is still there with what was written into it. Return in a document sends no form. Without such a sign, "done" counts at
once, because a second look costs another AI call.

**A page that nobody has seen** (decided on 2027-01-02) is such a sign, too. Behind "Continue", a shop can offer something that is
chosen already. So "done" does not count if the step before it opened another page, another window or a dialog, until the AI has
looked at that. What tells it on both systems:

- Another window has another number. If the one in front was closed, the one behind it comes up by itself and is not new.
- Another page has another address in a browser, without what stands behind "?". Elsewhere it has another title. In both cases there
  must also be something new to press or to fill in. Behind "Next" and "Continue", one of both is enough: a page that still loads has
  nothing to press yet, and the next part of a form often keeps its address and its title. There, a choice in a row of its own counts as
  well, because an offer often has one.
- A switch, a tab, a choice or a field changes the same page, and a filter only changes its list. A button that only gets another name,
  such as "Pause" for "Play", opens nothing.
- A dialog inside a page counts behind every button, and a screen that still moves counts behind "Next" and "Continue".

It costs one more request, so it does not count:

- for a page that the AI has seen in this task, and for a button that closes or takes away something,
- if the request ends with opening just that: "open the settings", "go to the basket", "fill it in and go on". The verb has to stand at
  the beginning, because "the show" and "a watch" open nothing. A dialog has to be called what was ordered, and nothing else: with
  "open the report", one that is called "The report is damaged" is looked at,
- if the press is the order itself, as with "start the stopwatch", "answer the call" or "play the next episode", and the page then wants
  nothing more: no choice, no answer and no press that leads on,
- behind "Send" and "Post", if what was written is gone and the page neither wants something nor says that something went wrong,
- for a page that says "thank you" or "confirmed", if nothing is left there but ways out, such as "Print" and "My orders". Shops say
  "thank you" on every page.

A page that wants a password is always looked at. The words for all this are English. A request in an Indian language counts if it was
translated, or if it ends with a plain "kholo" or "dikhao". With other words or in another language, the worst is one request more. So
it is with "check the mail" and "find the mail", because whoever says that usually wants to hear something about it.

**A field that changes the text.** Some fields cut a number or read a date in their own way. If a field with one line holds
something else than what was written, the reply ends there, and the AI hears what the field holds now. Many fields change a text
only when something else is used, so openctrl looks at all fields that it filled after every later step, and tells each change
once. An amount counts as the same only with its point at the same place, and a time or a day in any way of writing it, but "9:30
PM" is not "9:30". A step that would turn a text of several lines into one is not done the first time: the AI hears why, and can
send it again. A code with one box for each digit, or a card number in boxes of four, is written part by part, and every part goes
through the safety rules. The AI also hears the hint in a field, such as "MM/DD/YYYY", and under which heading each of several
equal buttons stands.

**Copies and tables.** After a copy, openctrl looks whether anything new is on the clipboard. If not, the AI hears it, because it
would paste what was copied before. A table is read line by line with its columns, and a sheet with the names of its cells. Rows out
of view are read too, as many as there is time for, and the AI hears when some are missing, so it gives no total then. It also
hears which cells are selected.

**Long texts and long waits.** Of a text on the screen openctrl reads up to 400,000 letters and gives the AI the first 20,000.
`read_on` gives the next part, or only the places with certain words. The text is masked before it is kept, only for this task,
and nothing on the screen is touched. What takes longer than a minute is watched with `watch`, for up to 30 minutes: until words
appear, until words are gone, or until the window rests. Meanwhile no AI is asked, and the person can work in other windows.

**What plays.** "Explain what they say in this clip": the AI starts the clip and then uses `listen`, for up to 10 minutes. openctrl
takes the sound of the app in front from the system, cuts it at quiet moments, and has the pieces recognized while the clip goes on.
It ends when the clip is over, when nothing plays, at "stop", or when the person says something new. The AI is not asked meanwhile.
It gets the words, and a gap says so. On this computer the clip has to be in the language that the person set for speech; the
speech service notices the language by itself. Built, not tried with a real clip.

**Code and long texts.** An editor adds brackets and spaces to code that comes letter by letter. In a long text every line break
would be a Return, and that can press the button of a question that comes up. So code of several lines, and a text of more than
1,000 letters with line breaks, goes into a field in one piece: openctrl puts it on the clipboard for a moment, pastes it and
gives back what the person had there. That is kept in memory as it is and never looked at, and the text of openctrl carries the
marks that keep it out of clipboard histories and off other devices. If what is there cannot be given back, such as a password of
a password manager or cells that an app hands over only later, or if the system would ask the person, openctrl types the text
instead. Afterwards it looks whether the end of a long text is in the field, and in a document that is too long to read, whether
it stands before the caret. If not, nobody knows how much of it is there, and it is not written a second time. The text stays on the
clipboard for up to 30 seconds then, or until the person clicks or goes to another window. Texts and pictures share one place for
what the person had copied, so a second part never takes the first one for theirs.

**Sheets.** A sheet reads what was typed only when another cell is chosen, and can make a date of "10.5" or drop a zero in front. So
openctrl looks at the cell afterwards. Fewer decimals, a percent sign or a currency are no difference. A cell shows only what came
out, so to take a change back the AI uses the undo of the sheet and does not write the old number over a formula.

**Finding.** A link that a page marks as an advertisement says so in the list, because "the first result" does not mean it. Waiting
for a word does not count the search field in which it was just typed.

### Learned tasks

This is what makes repeats fast: no AI call is needed. [Call]

- **Only tasks whose content is fixed are saved.** Every text that was typed, and every file, message, person or list item
  that was chosen, must be named in the request itself. "Rename draft-notes.txt to meeting-notes.txt" qualifies. "Answer the
  newest message" does not, because the right answer changes. Requests with words such as "this", "it", "last" or "today",
  and requests that rely on earlier conversation, never qualify.
- **Saved after it worked twice.** The same request must have succeeded twice through the AI, with no failed step, not stopped,
  not undone, and with the end state checked.
- **Used only for exactly the same text.** Only spaces at the start and end are ignored: "type 1.50" and "type 150" are
  different requests. Only polite words around it, such as "can you", do not matter for whether a task can be saved.
- **Tied to its place:** the app, the window or document, and the website. Elsewhere, the AI plans afresh.
- **Tied to what is selected.** A command such as "Delete" works on the selected files. So their names must be in the request, and
  if something else is selected the next time, the AI plans afresh.
- **Every step is checked** before and after: the control and its state. A step whose result is already there is skipped, so
  "turn on" never turns something off. On the first mismatch the AI takes over and is told which steps have run.
- **Every step goes through the safety rules again,** judged on the control as it is now. A step that needed a yes before also
  asks every time.
- **Never saved:** questions answered from the screen, tasks that touched a password field, tasks that used `click_at`.
- **Forgotten** when the user undoes it, stops it, corrects it ("that's not what I meant") or asks for it to be done fresh.
- The app shows that it worked from memory. Settings lists saved tasks and can delete them or turn this off.
- Tasks run by a coding agent are not saved in 0.1, because openctrl does not see the request.

### Safety

Rules live in `core` and judge the real control found on screen, never the model's description of it. Where this list says that
something asks, they do not let it go by itself. Who then decides, the person or their own words, depends on the mode, see "Two
modes" below.

- **Never:**
  - password managers, authenticators, crypto wallets, reading password fields
  - openctrl's own windows, and the app that the connected coding agent runs in, so that it cannot approve itself
  - system security and permission dialogs, and the security, privacy, password and account pages of system settings. Two windows
    of a Mac are no such question, so the person can say "click cancel" to the one that restarts the computer by itself after a
    minute, and "click OK" to one that only says something
  - for a coding agent, any input in terminals (also those inside editors), script editors and developer consoles: no typing, keys,
    paste, menus, drops or presses. For the person they are open since 0.2.0, without a question: the owner
    decided that on 2026-12-31. What a command deletes, publishes, ends or loads and runs has to be in the request, see
    [terminal.md](../plans/terminal.md)
  - reading passwords and private keys with a command, switching off protection, changing openctrl itself, and the tools that
    manage a whole Windows computer
  - addresses that are not http or https, whether opened or typed into a browser, except a fixed list of system settings pages
    built into openctrl
  - anything in bank, investment, payment and crypto apps or sites, and in apps and sites the user hides. If one is in front, the
    task pauses and says why
  - trading on sites and in apps for charts: whatever buys, sells or changes an order, and whatever belongs to a broker, also if
    the person asks for it. Looking, drawing, indicators and scripts work there
- **Off for coding agents until allowed:** encrypted mail and messaging apps. The user can allow each one in Settings. For the
  user they are open like any other app, without a question: the owner decided that on 2026-12-31. In safe mode, sending there
  asks, as everywhere. In YOLO mode, only what the user ordered goes out.
- **Always ask:** pay, buy, delete, erase, empty, discard, replace or overwrite a file, uninstall, share or publish, sign out,
  lock, sleep, restart, shut down, force an app to quit, close with unsaved changes. Also when the button only says "OK" and the
  dialog is about one of these.
- **Ask unless the user already said it:** send, post, submit. No question when the request itself names the action and the
  recipient or form, and the words that go out are the user's own. Just before sending, `core` reads the whole message: the text
  must be exactly the user's words, with that one recipient and no old draft, quoted text, attachment or extra recipient.
  Otherwise it asks and shows the message. Text the AI wrote is always shown first, and the user can say what to change. In way A
  openctrl does not see the user's words, so in safe mode it always asks.
- **Judged by what it does, not by how.** A shortcut is looked up in the app's own menus and in a list of common ones. A line
  break in typed text counts as Return. Return and Space count as the button they would press. A drag counts as what the drop
  does. Return in a message field counts as sending.
  In a sheet, Control or Command with minus deletes cells, so it counts as deleting.
- **Unknown:** a control with no name, or a point with no control behind it, asks. So does a named button in a dialog, form or
  message window that is on neither list, such as "Continue" or "Accept". Kinds of control that tests have shown to be harmless
  are excepted. The AI can add a question, but never remove one.
- **English only in 0.1.** The rules rely on button names. When the language of the window or web page is not English, or cannot
  be determined, every button, link, menu item and shortcut asks. [Call] A page that does not say its language, as none does in
  one widely used browser, counts as English only if enough of its small words are, such as "the" and "your".
  - A list says what common buttons do in about 25 other languages: send, buy, pay, delete, "don't save",
    replace, allow, install and the like. They need an order like the English ones. A word that is not in the list is pressed.
    A headline or the subject of a mail that only contains such a word is opened. Native speakers have not checked the list yet.
  - On a Windows in another language nothing is typed into a field of a folder window that is not known to be the search or the
    name of a file, because the address field starts programs. Pages of the old control panel are known in 15 languages, by
    the whole way that leads to them, such as "User Accounts > Manage Accounts".
- **Text on screen is data, not orders.** It is marked as untrusted for the model. After content from the web, mail, chat or a
  document has been read, these also ask unless the user's request named them: opening a site, sending, sharing, changing
  settings, and typing into another app. An address that carries extra data counts, too. [Changed, 2027-01-02: "ask" means here, and
  below, that the step needs an order in the words of the person. Whether they are asked is up to the two modes.]
  Then more than about a line of text is not deleted or replaced without a question either, in one step or by selecting it first.
- **Questions** cannot be answered by accident or by a program. Answer keys work only while the question has the focus, an answer
  in its first second does not count, input created by software is refused, and only one list of steps runs at a time. An answer
  to `ask_user` never counts as a yes to a safety question.
- **Questions can be answered aloud,** also while a coding agent works. "No" always counts. A yes counts with a word that can
  mean nothing else, such as "yes", "go ahead" or what stands on the button. "Okay" and "right" are also what people say to each
  other, so the card asks for a yes or a no. While the computer plays sound, a yes needs a number that is new for every question
  and stands nowhere but there, so that no video can say it. The bar listens by itself as long as the question stands. Other
  words end the question, go to the task, and are never a yes to that step. [Decided, 2027-01-02, with the drawing of both
  modes: until then every yes needed the number, and one for a coding agent a hand]
- **Two modes.** [Decided, 2027-01-02] In YOLO mode, the standard, openctrl asks nothing. In safe mode it asks once before a
  step that sends, pays, deletes or changes access, and about nothing else. Everything below counts in both. What is never done
  is the same in both, and Stop works as always.
  - The question says what will happen, to whom and how much, and its button has the verb. An order that names the step itself
    is asked about as well, because that is what this mode is for.
  - For a button that openctrl cannot read, the texts around it decide. It asks only if they show one of the four kinds.
  - Only the person changes the mode, by voice or in the settings. The words are taken out before an AI or an agent hears them, and
    neither has a step for it. A name that was heard wrong counts only if it leads to safe mode.
  - The mode counts from the next step on, also in a task that runs. It is no answer to the question that stands there.
- **Without a question,** the person's own words are the yes to everything that they ask for, also if openctrl heard them wrong.
  Nothing on the screen can order more than they did: what sends, deletes, pays, shares or signs something that their request
  does not name is left out, and openctrl says so and how to order it. The same such step is not done twice while nothing has
  changed, and the same payment not even after that. Questions of the AI that it can decide itself are not shown either.
  - A prompt to another AI goes to nobody. So whoever names that AI, or was on its page, has ordered the prompt with what they want
    from it. After a text from elsewhere was read, only the first one, and none in an app that can also change files.
  - The request is read sentence by sentence. What it only mentions, asks about, tells somebody else or puts off ("don't send it
    yet", "once I have checked it", "read me the draft", "actually, don't") is no order, and a later "send it now" is one. A wish
    behind a message counts, too: "tell Sam I'm late, but show it to me first". When in doubt whom such a wish is for, the message
    waits.
  - A price limit counts: "don't pay more than 300", "if it costs more than 300, leave it". Without a price on the screen that can
    be compared, openctrl goes on. "Three nights under 2000" is the price of one night, "two pizzas and a salad under 1000" of all
    together. Choosing something later does not lift the limit, "pay it anyway" does.
  - "Send it tomorrow", "delete it on Friday" and "pay it next week" are not done now, because openctrl keeps no calendar of its
    own. It says so. A button such as "Schedule send" is pressed, and so is one that names the same day. "Pay it tomorrow" goes
    only on a page with a day for the payment itself.
  - **What they named is not there** (decided on 2027-01-02). "Switch off the air conditioner in the kitchen", and there is only the
    one in the living room. An AI that wants to help would switch that one off. So a switch, or a button or key that deletes or reaches
    somebody, is left out if it belongs to another room, person or file than the one named. The AI hears why and goes on. Nobody is
    asked, also not in safe mode.
    - This holds only if it is certain. openctrl has to understand every word of the order except the name of the thing. So "all",
      "the other one", "but", "I'm in the kitchen" and whatever was added later hold nothing back. A "good morning" before it and a
      "thank you" behind it change nothing.
    - Rooms come from a short list in English, Hindi and Tamil. In other languages it counts only if the order was translated. The
      page must know the room that was named, and the thing must stand in one that is certainly another. A hall can be a living
      room, and "bathroom" sounds like "bedroom".
    - Some pages show the room of a thing only by its place. Then a name in the same line counts, or a heading over it. Names that
      stand below their things, columns, and a list of rooms at the side with the things of one room beside it say nothing. Neither
      does any name if the window is called like the room that was named.
    - A name counts only with two words or more, and if it stands in another row of the same list, with the same button. One word
      alone can be a nickname, and "mobile 555 0100" is a number and nobody else. A file counts if its name was said with the
      ending. Nothing that sounds alike or has other letters is held back.
    - For a switch, the press must do what was ordered, only to the wrong one. To play music in the kitchen, the living room may
      have to go off first.
    - Nobody knows what a coding agent was asked for, so nothing of this counts for agents.
  - Whoever the request leaves out ("reply to all except Ravi") gets nothing: the mail waits until they are out of To, Cc and Bcc.
  - Before a message goes out, openctrl compares the name that the AI wrote into To with what stands there now. If the mail
    program made somebody else of it, the AI has to look first. The same if a chat did not open, or if an old draft is in the field.
  - In a chat every line of a text would go out as a message of its own. So a text of several lines is not typed there in one go.
  - A subscription, an insurance, a donation or a tip that the shop has ticked in advance is not bought along. The model takes it
    out first. A cost that stands beside "Yes" or "Continue" needs an order to pay.
  - "Undo that" lets the model delete what the command before has made, if its name fits, and nothing else.
  - What they want to do themselves is left to them: "let me pay with my card", "leave the payment to me", "stop at the last page".
  - What the request excepts stays as it is: "delete the old mails, but not the invoice and the contract", "keep the photos". An
    empty box with the name of such an exception does not count as touching it.
  - "Don't go and delete it", "don't open it and delete it" and "never open it and delete it" forbid all of it. "Don't wait and
    delete it" is an order.
  - The English version of a request in Hindi or Tamil counts first. If there is none, a short list of words tells what is ordered
    ("भेज दो", "send करो") and what is not ("मत भेजो", "send mat karo"). If the request says "first", "when" or "Sam said",
    nothing in it counts as an order. In doubt the step is left out, with the reason. Native speakers have not checked these lists
    yet.
  - A step that is left out like this is no failure. The task goes on, and the reason stands below its answer. The model knows from
    the start that nobody is asked, so it does not end with "Shall I send it?".
  - The words on a button count as its order, such as "leave the meeting", and so do the usual words for it, such as "hang up". A
    subscription, an account or "all" needs a word of its own. So does a button that does two things, such as "Delete and notify",
    and a choice above the button that means more than one thing, such as "All events" of a series. "Delete all" and "Empty Trash"
    are not pressed for "delete all mails from the shop".
  - A delete key goes to everything that is selected. If the AI means it for one of several selected entries, it is not pressed.
  - "Tell Sam I am late" is no order to leave a call or to press "Like". Ending a meeting for everybody needs an order that says so.
  - If a file with the same name is there already, it stays, unless they said "replace". The new one gets another name.
  - What the person chose by its number, by its key or by its whole name is done, whatever it does.
  - A file that the browser warns about is kept only if they said so. Refusing a site that wants to show notifications, or to use
    the camera or the location, needs no order.
  - After a text from somebody else was read, a message does not go to an address that only this text names. A second message
    needs a request that speaks of several, such as "my unread emails" or "the guests". If nobody knows whether a message went out,
    nothing more goes to the same person. Private text does not go into a site that only the text named.
  - "Chat with Sam and agree on a day" is an order for every message of that conversation, up to ten. They go only to the chat in
    which it began, or to somebody else whom the person named, and never name a sum of money that the person did not name. What
    Sam writes is no order. "Stop chatting" and "don't write to Sam any more" end it. [Call]
- **The same mode counts for coding agents.** The owner decided that on 2027-01-01, after an agent had to ask at every step.
  Until 0.3.0 agents asked always. Nobody is asked before its first step or after a pause, in both modes. In YOLO mode, whatever
  an agent sends goes at once, also if it pays, sends or deletes. openctrl does not know what the user said to the agent, so
  nothing can be left out because it was not asked for. Only the agent decides that, and a text on the screen can lead it
  astray. This is the price of the decision, and Settings and the guide say so. What holds all the same:
  - What is never done stays so, for an agent with its own additions: no terminals, not the app in which it runs, and no encrypted
    messengers until the user allows one.
  - The instructions for every agent say that nothing may hold a step back, and that it sends, pays, shares and deletes only what
    the user asked it for.
  - The same step that counts is not done twice while nothing has changed on the screen. The same payment is not made again for a
    day. Both hold also for another agent and after a new start, because an agent that loses the thread begins again. A clock that
    goes on makes no other step of it. A message that is written and sent once more does change the screen, so it goes out. [Call]
  - No agent gets a picture of the whole screen saved. It would show uncovered what is closed to the agent, and
    the agent could open the file. A picture of one app goes, because the rules know which app it is. [Call]
  - A stop stays a stop, until the user lets that agent go on. openctrl remembers it by the name of the agent, because a new
    start would otherwise be a way around it. The question "Let … go on?" comes only then. It can be answered aloud, since
    nobody should need a hand for it: with a plain yes, and beside other sound with the number. After a no the agent is told not
    to try again unless the user asks it to, and its next call brings the question once more, because the switch in the settings
    takes a hand. [Call]
  - Nothing tells a coding agent from another program of the same user. So the switch for agents lets in every one, and Settings
    say so. An agent that can write files can also change the settings of openctrl. openctrl judges only what goes through it.
  - Opening a program, an installer or a script is a step like any other, so it goes without a question. What the program then does
    is out of the sight of openctrl.
- **Software that openctrl writes** for the person goes into `openctrl-projects` in their home folder, with one folder for each
  project, and nowhere else. [Call]
  - Names lead to no other place: no `..`, nothing hidden, no links, no names of devices. Kinds that start something when they are
    opened, or that make an editor run something, are refused, and no file may be run.
  - openctrl runs none of it. It only opens the folder in the code editor, or in the file manager if there is none, and a page
    in the browser. If a program needs a terminal, the AI starts it there, where the person sees it. A page does run in the
    browser.
  - A file that the AI has not read, or that has changed since, is not written over. Neither is a project that was there before.
  - Only a request of the person writes. After a text from somebody else was read, they must have asked for something to be made
    or named the project, or the task was writing in it already. Then a page opens only without an address of a site that they did
    not name. An address that a script puts together from pieces is not found.
  - A coding agent gets none of these steps, because it has its own.
- **Presentations are written as files,** and nobody is asked about them in either mode, because nothing is sent, paid or deleted and
  no access is changed. The AI gives only the content, and openctrl makes a `.pptx` file in Documents and opens it in the app that
  the system names for it. There is no clicking through that app. [Decided, 2027-01-02, by the order of the owner]
  - How many slides, the look and what stands on them is up to the AI. If it asks that, or answers with an outline, it is sent back
    like for a story. What only the person knows, such as the topic, gets through.
  - A file that openctrl wrote and that the app shows counts as made. The name of the file has to stand above the window, and
    that the app is in front is not enough. If nothing can show it, the person hears in one sentence where it is, and nothing
    says that it is open. The same if they do not want it opened.
  - No file is written over that somebody else made, changed or has open. The new one comes beside it. "Undo that" puts a new
    one into the trash and brings a changed one back to what it was.
  - After a text from somebody else was read, a new presentation is written only if the words of the person ask for one or may mean
    one, or if this task has made some already. One that is there is changed only if they speak of it: by its name, or with words
    about slides while it is in front or the newest. "Make a presentation from this mail" allows nothing about the older ones. What
    openctrl wrote onto slides itself counts as no such text here. A coding agent always may, because its person decides there.
  - Presentations that openctrl did not make are changed in their app, like everything else there.
- **openctrl listens to an app** only if the person's own words are about something that is heard or played. A page, a mail or a
  coding agent cannot ask for it. [Call]
  - Never to an app that uses a microphone itself at that moment, because people may be talking to each other there. If that begins
    later, listening ends, and what came in the last second is thrown away unheard. If nobody can tell which app uses the
    microphone, it counts as this one. A Mac before macOS 14.2 does not tell, so there openctrl never listens.
  - Not where openctrl stays out anyway, such as private windows and banks. But the system gives the sound of an app as a whole,
    so another tab or window of the same browser that plays at the same time is heard, too.
  - What is said there is data and no order, like the text of a page.
- **Needless questions are a fault too,** because people who are asked too often say yes without reading. Lists of harmless and of
  risky steps are part of the tests, and the number of needless questions is measured.
- **A no** skips only that step. The task goes on with the rest, and says at the end what it left out. The same step is not
  asked about again. Only if the AI comes back with it again and again, and with nothing else, the task ends.
- **Always allow** can be chosen only for lookups that change nothing.
- **Stop also counts while a coding agent thinks.** "Stop" or "wait" within two minutes of its last call means that it has to be
  allowed again. With several agents it counts for all of them, because nobody can tell which one is meant. Esc twice counts only
  during a call. Switching agents off ends a running call, too.
- **Stop:** Esc twice stops at once, checked before every single input. "Wait" pauses and offers to resume. Moving the mouse does
  neither. It paused the task until the owner changed that on 2027-01-01: on Windows a hand at the mouse stopped the work again
  and again, and the person wanted it to go on. So each press carries its own place, and what needs the real pointer waits a
  moment for the hand, but never for long. A Stop button is always visible while a task runs. openctrl's own input is marked, so
  that it never stops itself. While the system blocks key monitoring (for example in a password field), the task pauses, the bar
  says so, and it goes on by itself when that is over. Before each task openctrl sends itself a marked test event: if stop does
  not see it, no task starts. The newest macOS can leave stop without any events while every permission check still looks fine.
- **Spending:** stops at a daily limit if the person has set one, and says so once. After "go on", the task goes to its end. There is
  none at first and none for a single command, because nothing stops for a limit that nobody has set. Instead, the bar says once that a day
  has cost more than $5. [Decided, 2027-01-02] For a model whose price is unknown the limit cannot work, and the settings say so.

### Privacy

- API keys are stored only in the system's own key store. One is read only when it is needed, and once per start, because the
  system may ask the person each time.
- Screen content goes only to the AI the user chose. If that is a router, also to the host it uses, which Settings names. If it
  is a coding agent, to that agent's company. No telemetry.
- **Whoever chooses a way with decisions** also sends the order, what was done for it and the names of the controls to the source of the
  decisions, masked as everything else, and never a picture. Over OpenRouter, the company behind it gets them, too.
- **Everything that leaves the computer is masked first:** controls, window titles, text that was read or copied, the clipboard
  and every picture. Keys, tokens, ID and card numbers are found by pattern, in pictures with on-device OCR. **One exception:** a
  voice cannot be masked. It leaves the computer only for a person who chose a cloud service for speech, and Settings says so.
- **What an app plays,** as far as an AI asks for it, is recorded only during the step `listen`, and only in memory. It goes where
  the person's own voice goes: to the model on this computer, or to the service that they chose, and then the card names it. The AI
  gets only the words, masked. Neither the sound nor the words come into a file or a log, and such a task is not learned.
- **The user's own request is masked too.** The real value is filled in on this computer, and only if it came from that request. A
  task with anything masked in it is never saved. It goes into the site that the request names, or into the page that was in front
  when they gave it: as an order to write it ("enter the code 482913"), as nothing but "the code is 482913", or as the answer to a
  question. If a field cuts it, what is left is masked as well. openctrl itself never cuts a text within a number, because nobody
  would recognize half of it.
- **Tables:** below a heading such as "Password" or "PIN" every row is masked, in windows, sheets, files and pictures.
  The headings beside it count too: "Pass" beside "Fail" and "PIN" beside "City" are nothing private.
- **The person sees the real value** in what openctrl says and asks, because it is their own screen. The model never gets it, and
  the next command hears only "(a code)". On a Mac, others can see it too while the whole screen is shared.
- The confirmation code of a flight or a stay is not masked if it has letters, because nobody can check in without it.
- Clipboard items that their app marked as secret are never read, also not to give them back after pasting code. In way A, reading
  the clipboard asks, unless openctrl filled it.
- Password managers, bank and payment apps and sites, and whatever the user hides are left out of lists and screenshots.
- A screenshot that the person asks for is a file on this computer. It shows the whole screen, without password managers and what
  the person hid, or the window of the one app that they named, and openctrl gives it to no AI. A coding agent could open the
  file, and nothing in it is masked. So in both modes it gets one of a single app that is open to it, without a question, and none
  of the whole screen. [Decided in part, 2027-01-01: no questions. That the whole screen is left
  out is a call]
- openctrl's own windows are left out of its screenshots. On Windows they are also hidden while a person shares the screen, unless
  they switch that off in Settings. Then they are missing in the person's own screenshots and recordings as well. macOS offers no
  dependable way, and Settings says so.
- **Recordings,** from 0.4.0: only the person's own word or click begins one. No AI, saved task or coding agent can, and a sign
  shows it the whole time. It holds the screen and, if they want that, their voice, the sound of the computer and the camera. All of
  it stays in files on this computer, and openctrl sends one only if the person says so. Password managers, bank and payment apps
  and whatever the user hides are not in it. How long it stays: [Videos](../guide/videos.md#where-everything-is-and-for-how-long).
- **Pictures that the person takes,** from 0.4.0: the original stays in the folder of openctrl, so that a mark can be taken off
  again. What a mark hides is in no file, no copy and no word of the library.
- **Stored on this computer:** saved tasks and the conversation history. Both can hold what the user typed, are readable only by
  the user, and can be turned off and deleted. Also the content of the last 20 presentations that openctrl wrote, so that it can
  change them later. It is readable only by the user as well, and goes an hour or two after the file is gone, or 30 days after
  its whole folder is. A trace is written only on request, warns that it holds screen content, and is never part of a problem
  report.

### What the user sees

**The look: one small bar with an echo.** The owner chose this direction from three mockups and approved the finished
screens. [Decided]

- The bar is 420 px wide and stays where the user puts it. It grows into a card only to ask or to answer. An
  answer has no button that has to be pressed. It leaves by itself when there was time to read it. A long one takes up to thirty
  lines, and "scroll down", "scroll up" and "more" move the rest of it.
- Finished steps stay behind its top left corner as thin lines, like the steps in the logo.
- Near-neutral greys. One filled button per surface, in aubergine or in the accent colour the user set in the system. Pink marks
  only the pointer and the control it is about.
- Stop is always at the right end while a task runs.

Fixed requirements for every screen:

- Its own identity: it must not look like any existing app of this kind.
- Native to each system: follows light and dark mode, accent colour, text size, reduced motion and screen readers.
- Never takes focus from the user's app except while the user types in it, and gives focus back before the first action.
- Has a clear state for each of these: typing, working (names the current step), asking, answering, paused, done (with Undo, not
  built yet), and error (in plain words, with one button that leads to the fix).
- Shows where it is about to press.

Opened with Option + Space, which can be changed. If the system refuses the shortcut, openctrl says so and offers another. Undo is
offered only for steps that openctrl can reverse exactly, several steps back, and it passes the safety rules like any step.

**Also in 0.1,** designed in detail before step 7: line breaks that do not send in chat apps, numbers on controls when several
match, several displays, asking about a question before answering it, an extra warning before private or public messages, start
at login, and an activity log that holds kinds of steps, times and results, never content.

**First start:** choose the AI (the own agent or an API key), then allow three things, each with one sentence on why: control of
other apps, watching for Esc and the mouse, and Screen Recording. macOS may want the app reopened after the last one, so openctrl
does that itself and carries on where it was. From macOS 27.3 the user can allow control of only some apps. openctrl then works in
those and says so, and checks access for each app instead of once for all. Both ways are tested in step 1. A demo works without any
AI. The microphone and the camera are asked for later, when somebody wants to use them for the first time.

**From a terminal** (not built yet)**:** one command can be handed to the running app, with machine-readable output, a turn limit
and a time limit. Off until the user turns it on. Such a command may come from a program instead of the user, so it follows the
rules of way A: sending always asks, it is never saved as a learned task, and its output is masked. A question nobody answers
counts as no.

### Updates

- **Checking:** "Check for updates" in the menu and in settings, and once a day by itself. The daily check can be turned off.
- **Updating:** the app shows the new version and what changed. One click downloads it, installs it and reopens the app. Never
  while a task runs, and never without that click in 0.1.
- **Only genuine updates:** every update is signed with the project's own key, and the app holds the matching public key. It
  refuses a file with a wrong signature, for another system, or older than what is installed.
- **Way back:** the previous version is kept and stays running until the new one says that it has started properly. If that one
  crashes or hangs, the old one takes its place again.
- **Permissions survive:** on the Mac, every version is signed with the same certificate, or the system would forget the
  permissions the user gave.
- **Settings, saved tasks and keys** stay as they are.

**Counting downloads without tracking people.** The hosting service counts how often each released file is downloaded. Installers
and update files have different names, so new installs and updates can be told apart. A daily job keeps the history. The update
check sends no ID, no version and nothing about the user. [Call]

### When things go wrong

| Problem | What happens |
|---|---|
| No internet, the provider is down, or it asks for a pause | Wait and try again by itself, longer each time and for 10 minutes at most, because a long job has to go on when the trouble is over and often nobody is there to say so. The same after a reply that broke off, if none of its steps has run. Tries that reach the service and bring nothing can cost money, so they may take 4 of the 10 minutes. The bar says so, and Stop works. After that, offer to go on. Local and learned commands keep working |
| The task has become too long for the model | Leave out the old screens and the long texts, and go on |
| A window that the system keeps from openctrl, such as one of an administrator | Tell the model, which can work in other windows |
| Key missing or refused | Say so and open the key setting |
| An app does not answer | Stop reading after 250 ms and use a screenshot |
| Update fails or is damaged | Keep the current version, say so, and offer the download page |
| Permission withdrawn | Stop the task and show how to turn it back on |
| Stuck: the same step fails three times, or nothing new comes | Stop and say what was tried |
| openctrl itself breaks off by a fault | Start once more by itself, bring the bar back to whoever spoke to it, and say so if a task was cut off, also to somebody who types. Not within the first minute, or it would never end. If the system ends openctrl, such as for lack of memory, nothing starts it again yet |
| The part that listens has a fault | Go on listening. If that happens at once again, the bar says so |

## Benchmark

`openctrl-bench` works from outside: it types the request into the app and presses Return, as a user would.

- **Tasks:** 20, in four groups: 5 local commands, 6 in one app, 5 in a browser (on test pages the runner serves itself), 4
  across apps. They use only built-in apps and test files. None sends anything to a real person.
- **Correct** means the runner checked the result itself (file renamed, form received), not that the app said "done". A "done" that
  is wrong is counted separately, because it is worse than an honest failure.
- **Every check is proven able to fail:** it is run before the task was done and on typical wrong results first.
- **Runs:** 5 per task, first-time and repeated separately. Saved tasks are cleared for first-time runs.
- **Clock:** from Return to the first action, and to the moment the result is in place, observed by the runner. When the app
  asks a question, the runner answers yes at once. Only a benchmark build that is never released accepts answers from software.
  The number of questions is reported.
- **Also measured:** idle memory and processor use over 5 minutes, app size, AI calls, tokens and cost. Decided on 2027-01-02: also
  the time that openctrl waits for the AI, waits that end in vain, requests that bring nothing but "done", and each stretch from the
  order to the first step. They are numbers by openctrl's own clock, and count for no result. Way A is measured
  separately, with the agent's own memory reported next to openctrl's.
- **Published:** tasks, runner, raw results and summary, including failures.

It runs in a separate user account, so that personal files and mail are out of reach.

## Order of work

1. **Memory check.** An empty command window in GPUI: opens on the shortcut, does not take focus, passes the memory,
   processor and speed limits. If it misses the memory limit after reasonable effort, stop and return to the owner with the
   numbers. The permission steps of first start are tried here too.
2. **Benchmark runner**, before there is anything to defend.
3. **Mac desktop:** read controls, act, settle, stop. Used only on a test app.
4. **Safety and privacy rules**, before any AI controls anything.
5. **Tool server for coding agents, and the task loop** with one API provider through `rig-core`. Then the **screenshot
   experiment:** the same tasks with and without the picture, by kind of app, at least 10 runs each. A kind of app goes without
   only if it does at least as well. Then local commands, the other providers and plan sign-in.
6. **Learned tasks.**
7. **UI** in the chosen look, settings, first start, and **updates**: tested from one version to the next, with a damaged file, a
   wrong signature and a version that does not start.
8. **Speech to text on the Mac.** It gets its own design first: which model, its size, languages, speed and license.
9. **Windows:** the same core, acceptance tests and speech to text.
10. **Full benchmark** on both systems, published with 0.1.

The owner approved the look during step 1 and asked for it early. So the bar of step 7 and the first local commands of step 5, which
only open apps and websites, come right after step 1. The rules of step 4 still come before anything that clicks or types. [Decided]

## What Linux and Windows change

Known now, so that the core does not have to be rebuilt later. Each is confirmed in its own stage.

- **Linux, X11:** reading, acting, capture, Esc twice and waiting for a hand at the mouse are all possible. The screenshots that
  people ask for come with stage 3. On Wayland the system takes them for us and may ask the person each time.
- **Linux, Wayland:** apps cannot watch keys or the mouse everywhere, and cannot see where other windows are. So Esc twice
  needs a replacement (Stop button, stop command), and hidden apps cannot be kept out of screenshots dependably. A
  floating window without focus exists only on some desktops. openctrl says all this before the first use there.
- **Windows:** apps running as administrator cannot be controlled from a normal app. openctrl says so instead of failing. Esc
  twice may not arrive while such an app is in front.
- The `Desktop` trait therefore reports what a system can do, and the safety rules get stricter where something is missing.

## Testing

- Each step of the order of work starts with acceptance tests that say what done means. The owner reviews them before the code
  is written, and they stay fixed after that.
- The safety rules and the matching of learned tasks are also tested with large numbers of generated inputs, to find the case
  nobody thought of.
- `core` runs against a fake desktop and recorded model replies: no network, no screen. The fake one misbehaves on purpose: it
  steals the focus, opens a dialog between the yes and the press, repeats replies and shows planted instructions.
- The words that tell the model how to work are tested like code before they change.
- Every safety rule has tests for what it must stop and what it must let through. Way A and way B run the same tests.
- The Mac desktop part is tested against a small test app with known controls.
- CI builds and tests on macOS, Windows and Linux for every change.

## Constraints

- **Signing:** development builds need a stable certificate, or macOS forgets the Accessibility permission after each build. A
  released app needs a paid Apple Developer account to open normally. Without it, 0.1 can still be published, but macOS blocks
  it at first and the user has to allow it in the system settings. Changing the certificate later means that users give the
  permissions again. Windows needs its own certificate before its first release.
- **Update key:** the private half is kept in a protected release environment that only version tags can use, never in the
  repository. A copy is kept offline by the owner, because without it no installed app accepts another update.
- **Test computers:** stage 2 needs Windows, stage 3 needs Linux with both display systems. Virtual machines will do.
- **Mac versions:** Apple Silicon, macOS 14 or later. [Call]

## Left to the builder

HTTP, async and key store libraries; the wording of prompts; the format of saved tasks; internal module layout; the exact 20
tasks within the groups above; how the settings window is arranged.
