# The documentation

Date: 2026-12-30. Status: the pages are written (2026-12-31), trying them out is open. The owner asked for them: they stand in
`docs/`, go deep, and any coding agent can use them as a reference.

**Goal:** a person finds the answer to any question about openctrl without asking anybody. A coding agent can use openctrl, and
change it, from these pages alone and without guessing.

## How every page is written

- The first lines give the short answer. Everything below goes into depth, so nobody has to read more than they need.
- Plain words. A technical word is explained where it comes first.
- Every setting, command and limit is taken from the code of the released version, tried once, and shown with a picture of the
  real window. The pictures are drawn by the same test that draws the screens today.
- What does not work, or was never tried, is said on the page where somebody would look for it.
- Numbers only from the published benchmark.
- macOS and Windows side by side wherever they differ.

## So that a coding agent can rely on it

- Everything is Markdown in the repository. Nothing important stands only in a picture.
- `docs/llms.txt` lists every page with one line on what it answers, so an agent opens only what it needs. `AGENTS.md` in the main
  folder leads there, with the rules for whoever changes the code.
- Every page can be read alone. It names things exactly as the program does, and links instead of saying "see above".
- The reference was written by reading the code, not by a program: no program can say what a message means and what to do. The test
  `crates/openctrl-core/src/pages.rs` fails when a step or a setting is missing, when an example is not understood by the reader of
  the app, or when a page is on no list.
- Examples are complete: what is sent and what comes back.

## Pages

| Page in `docs/guide/` | What it covers |
|---|---|
| Start here | What openctrl is, what it can and cannot do, which page to read next |
| Install and update | Both systems, permissions one by one and why each is needed, updating inside the app, checking a download, removing everything |
| First five minutes | The first start step by step, five commands to try, how to stop |
| Speaking | Hands-free, holding a key, pauses, correcting yourself, languages, what stays on the computer, larger model, speech service, names of sites, dictation |
| Everything you can say | Every local command with all its wordings, what needs an AI, tasks of many steps, questions instead of actions |
| Choosing your AI | Your own Claude Code, Codex, Antigravity or OpenCode, an API key, any address, a model on your computer, effort, daily limit, what each costs and who keeps what is sent |
| MCP | What it is, connecting Claude Code, Codex and any other app, every tool with its parameters and answers, all steps with examples, questions, limits |
| Whole jobs | Writing software, building games, drawing, diagrams, photographs, long tasks, chat and mail, with real examples from start to end |
| Saved tasks | What is remembered and when, why some tasks never are, looking at them and forgetting them |
| Safety | What openctrl never does, what it asks, with and without questions, hidden apps and sites, stopping, a hand at the mouse |
| Privacy | What leaves the computer in which case, what is masked, where keys are, what stands in the logs |
| When something does not work | By what a person sees: no reaction, not heard, wrong window, AI does not answer, permission missing, with the way to send a useful report |
| Settings, one by one | Every switch and menu, what it changes and what it is at first |

| Page in `docs/reference/`, written from the code | What it covers |
|---|---|
| Tools | The tools of the MCP server: parameters, answers, limits, examples |
| Steps | Every step with its fields, when to use it, how it can fail |
| Keys and controls | How keys are written, which kinds of controls there are and what each allows |
| Settings | Every setting with its name in the file, its values and what it is at first |
| Commands | Every sentence that works without an AI |
| Messages | Every message to a person or an agent, why it comes and what to do |
| Command line | Every option, what it prints and its exit codes |

| Page in `docs/developers/` | What it covers |
|---|---|
| How it works | From a spoken word to a click: the parts, the way of a request, reading the screen, finding a control again |
| The safety rules | How a step is judged, with the types that make a way around impossible, and how to add a rule |
| Speed | Where the time goes, early start, many steps in one call, learned tasks |
| Building and testing | Setting up on each system, the fake desktop, tests on a real screen, the benchmark |
| Adding a system, an AI or an agent | What to write and which tests have to pass |
| Release and update | How packages are built, signed and checked |

## Steps

- [x] `docs/README.md` leads to every page, and the README of the project leads there. `AGENTS.md` and `docs/llms.txt` do it for
  coding agents.
- [x] The guide, the reference and the pages for developers. Six writers read the code, and three others checked every claim against
  it: 101 corrections. All of that was reading; nothing on the pages was tried in the running app.
- [x] A test for steps, settings, examples and lists of pages. `scripts/check-repo.sh` looks whether every link leads somewhere.
- [ ] The same for the local commands and the messages.
- [ ] Pictures of the real windows, drawn by the test that draws the screens.
- [ ] What is in `docs/design/core.md` moves over where it describes what is built, so nothing is said twice.
- [ ] Somebody who has never seen openctrl installs it with nothing but these pages.
- [ ] Two different coding agents, given only these pages, connect openctrl and do three tasks with it. What they ask or get wrong
  is a fault of the pages.
