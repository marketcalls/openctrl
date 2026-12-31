# Code that somebody new can change

Date: 2026-12-31. Status: the check holds the rules from now on, the list below is open.

The owner wants production-grade software. The rules are in [CLAUDE.md](../../CLAUDE.md) under "Code". Those that can be measured
are checked by `scripts/check.sh`: no `unwrap`, `panic` or forgotten debug output in the program, a reason beside every `unsafe`,
and no function over 100 lines.

## Where it stands

Counted on 2026-12-31:

- No `unwrap` and no `panic` in the program. The few `expect` say why they cannot fail.
- The core depends on none of the other crates.
- 15 functions of the program and one of the test app are longer than 100 lines. Each has a mark. A new one fails the check, and
  so does a mark that is no longer needed.
- 15 files have more than 1,000 lines without their tests. No check counts that.

## Functions to split

| Lines | Function | File |
|---|---|---|
| 250 | `attempt` | `crates/openctrl-core/src/task/step.rs` |
| 228 | `harm_of` | `crates/openctrl-core/src/safety/shell.rs` |
| 225 | `attend` | `crates/openctrl/src/voice/hands_free.rs` |
| 196 | `carry_out` | `crates/openctrl-core/src/touch.rs` |
| 187 | `speech` | `crates/openctrl-ui/src/settings/speech.rs` |
| 185 | `meaning` | `crates/openctrl-core/src/steps.rs` |
| 172 | `open` | `crates/openctrl-test-app/src/controls.rs` |
| 170 | `unasked` | `crates/openctrl-core/src/safety/unasked.rs` |
| 159 | `try_to_run` | `crates/openctrl/src/job.rs` |
| 137 | `attend` | `crates/openctrl/src/voice.rs` |
| 135 | `understand` | `crates/openctrl-desktop/src/mac/read.rs` |
| 132 | `search` | `crates/openctrl-desktop/src/mac/find.rs` |
| 125 | `hear` | `crates/openctrl-ui/src/bar.rs` |
| 123 | `see_what_came_of_it` | `crates/openctrl-core/src/task/step.rs` |
| 109 | `pressed` | `crates/openctrl-core/src/safety/press.rs` |
| 109 | `press_named` | `crates/openctrl-core/src/safety/press.rs` |

## Files to split

| Lines | File |
|---|---|
| 1840 | `crates/openctrl-ui/src/bar.rs` |
| 1644 | `crates/openctrl-core/src/task/step.rs` |
| 1614 | `crates/openctrl-core/src/safety/unasked.rs` |
| 1581 | `crates/openctrl-core/src/task/seeing.rs` |
| 1473 | `crates/openctrl/src/engine.rs` |
| 1454 | `crates/openctrl-core/src/safety/ordered.rs` |
| 1418 | `crates/openctrl-desktop/src/mac/act.rs` |
| 1362 | `crates/openctrl-core/src/safety/meaning.rs` |
| 1293 | `crates/openctrl-core/src/safety/typing.rs` |
| 1225 | `crates/openctrl-core/src/task/run.rs` |
| 1125 | `crates/openctrl-desktop/src/windows/act.rs` |
| 1122 | `crates/openctrl-core/src/indian.rs` |
| 1081 | `crates/openctrl/src/ears.rs` |
| 1068 | `crates/openctrl-core/src/safety/reach.rs` |
| 1067 | `crates/openctrl/src/job.rs` |

## How

- One function or file at a time, in a commit of its own that changes nothing about what openctrl does.
- All tests pass before and after. For a safety rule, planted faults show that the tests still catch them.
- First the ones that change most often: `attempt`, `harm_of`, `hands_free.rs` and `bar.rs`.
- Lists of words, cases or tasks may be long, because splitting them helps nobody. Their mark says so.
