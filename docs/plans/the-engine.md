# The engine, built in parallel

Date: 2026-12-28. Status: done, it is the engine of 0.1.0. The owner asked for several agents at once and said not to
wait for a review of this plan.

**Goal:** a typed request is carried out by an AI on a real Mac, within the safety rules, and a benchmark can measure it.

**How:** steps 2 to 5 of [core.md](../design/core.md) and the design for step 8, each part on its own. They fit together because
the shared types in `openctrl-core` were written first: `screen`, `action`, `ai`, `privacy`, `safety`, `task`. Two rules are part
of those types. Only the safety rules can make an `Approved`, and a desktop accepts nothing else. Only the privacy rules can make
`Masked` text, and an AI connection accepts nothing else.

## Rules for every part

- Each part changes only its own files. Whoever needs a change in a shared type says so in the report instead of making it.
- Test first: every test fails before the code for it exists.
- Nothing presses keys, clicks or opens windows on the owner's computer while someone uses it, and then only in the test app.
- No request to a paid service. Replies of an AI are recorded or written by hand.
- No output or log holds what was typed or shown.
- Read before use: the documentation of a library in the version that is used, not from memory.

## Parts

| Part | Files | Done when |
|---|---|---|
| 1. Safety rules | `openctrl-core/src/safety/` | Every rule under "Safety" in the design has tests for what it stops and what it lets through, also with many generated inputs |
| 2. Privacy | `openctrl-core/src/privacy/` | Keys, tokens, ID, card and account numbers are masked everywhere, and the real value comes back only if the person wrote it |
| 3. Task loop | `openctrl-core/src/task/` | It works against a fake desktop that steals the focus, opens dialogs at the worst moment and repeats replies. Nothing happens twice |
| 4. Mac desktop | `openctrl-desktop/src/mac/`, `openctrl-test-app` | Reads, finds, acts and settles in the test app |
| 5. AI connection | `openctrl-drivers` | Steps arrive one by one from recorded replies of three providers, and a cut-off step never does |
| 6. Benchmark | `openctrl-bench` | 20 tasks, each check proven to fail when the task was not done |
| 7. Speech | `docs/design/speech.md` | Model, size, languages, speed and license are chosen from measurements on this Mac, for macOS and Windows |

Afterwards two fresh reviewers look for ways around the rules and for errors that a person would notice.

## Not in this plan

The tool server for coding agents, learned tasks, settings, updates, and Windows. They follow, and they use the same types.
