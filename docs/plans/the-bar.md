# The bar, and commands that need no AI

Date: 2026-12-28. Status: in progress. The owner approved the screens, asked to have them built now, and said not to wait for a
review of this plan.

**Goal:** press Option + Space, type "open calculator" or "open example.com", and it happens, in the chosen look. Everything else
gets an honest answer.

**How:** `openctrl-core` starts with what a command means and what a task can show. The UI draws those states and nothing more. The
desktop crate opens apps and websites. The app connects the three. This brings forward the bar from step 7 and the first local
commands from step 5. Nothing here clicks or types into another app, so the rules of step 4 still come before anything that does.

**Design:** [core.md](../design/core.md), "What the user sees", "Local commands" and "When things go wrong".

## Rules for every task

- The versions, limits and checks of [step 1](step-1-memory-check.md) stay as they are. The five acceptance tests still pass.
- Sizes, colours and words come from the design file, not from a screenshot of it.
- `openctrl-core` has no system, network or UI dependency.
- No output or log ever contains what was typed.
- Test first: every test fails before the code for it exists.

## What could go wrong for a person

1. "Open budget.pdf" is a file, not a website. It must not open a stranger's site with that name. (Task 1)
2. An address that hides where it leads, such as `https://mybank.com@192.0.2.7`, or one that is not a web page, is refused. (Task 1)
3. Two apps fit the words: openctrl does not guess, it shows both. (Task 1)
4. An app was removed after the list was made: the bar says so, and the next command works. (Task 4)
5. The bar covers something: it can be dragged away, stays there, and never opens on a display that is gone. (Task 3)

## Tasks

### Task 1: What a command means

`crates/openctrl-core/src/command.rs`

- [ ] `understand(text, apps) -> Meaning`: `Open(App)`, `Visit(Address)`, `Several(Vec<App>)` or `Unknown`. The words `open`,
      `start`, `launch`, `switch to`, `go to` and `visit`, with or without "please". Only a complete match counts.
- [ ] `Address`: `http` and `https` only, no user name in it, shown by its real host.
- [ ] `suggest(text, apps)`: at most three apps whose name, or a word of it, begins with what was typed.

### Task 2: The look

`crates/openctrl-core/src/scene.rs`, `crates/openctrl-ui/src/{theme,icon,parts,surface}.rs`

- [ ] `Scene`: working, paused, question, answer, done, problem.
- [ ] Colours for light and dark. The accent colour of the system replaces aubergine if the person chose one, and the text on it
      stays readable.
- [ ] Every state as a view, 420 px wide, with finished steps behind the top left corner. Stop is always at the right end.
- [ ] Draw all states in light and dark into pictures without opening a window, and compare them with the design.

### Task 3: The real bar

`crates/openctrl-ui/src/{text_input,command_window,panel,place,overlay}.rs`

- [ ] Text that wraps, with caret, selection, copy, paste and undo. Shift + Return makes a new line.
- [ ] Suggestions while typing, with arrow keys and mouse.
- [ ] The window is as large as what it shows, and clicks next to it reach the app below.
- [ ] It gives the keyboard back before the first action. Done goes away after six seconds, unless the pointer is on it.

### Task 4: It really opens things

`crates/openctrl-desktop/src/apps.rs`, `crates/openctrl/src/engine.rs`

- [ ] Finds the installed apps in the background, with the names the person sees.
- [ ] Opens an app or a website and reports when it is there, or why not.

### Task 5: Menu bar

`crates/openctrl-ui/src/menu_bar.rs`

- [ ] An icon with Open, the shortcut, and Quit. Settings and updates join it with their own plan.

### Task 6: Prove it

- [ ] The five acceptance tests, by hand on the signed app, and the measurement from step 1 again with the real bar.
- [ ] README and coverage list. Commit, push, look at CI.

## Not in this plan

Settings, first start, updates, any AI, quitting apps, and arranging windows. New acceptance tests need the owner, because that
folder is locked. The tests of this plan live next to the code.
