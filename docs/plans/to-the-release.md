# From the engine to the release, built in parallel

Date: 2026-12-28. Status: 0.1.0 was published for Windows on 2026-12-31. The Mac version follows under the same number, as soon
as Apple has checked it. The owner decided to publish before the full benchmark, so step 2 under "Order after that" comes after
step 3. The owner asked for several agents at once and said not to wait for a review of this plan.

**Goal:** everything that 0.1.0 needs beside the engine, on macOS and Windows.

**How:** as in [the-engine.md](the-engine.md), with the same rules for every part. The shared types come first, so that the parts
fit together. Whoever needs a change in one of them says so in the report instead of making it.

## Parts

| Part | Files | Done when |
|---|---|---|
| 1. Learned tasks | `openctrl-core/src/learned/`, hooks in `task/` | A task with fixed content that worked twice runs without the AI. A changed control, a no or an undo ends that, and nothing happens twice |
| 2. Speech engine | crate `openctrl-speech` | A test clip gives the known text. A damaged, cut off or unexpected file is never loaded. The helper gives its memory back |
| 3. Microphone and hold key | `openctrl-desktop`: `microphone`, `hold`; `openctrl-core/src/dictation.rs` | Tap, hold, shortcut, lost release and a lost microphone are tested without real keys. Words never land in another field |
| 4. Windows desktop | `openctrl-desktop/src/windows/`, `stop` for Windows | Reads, finds, acts, settles and stops in a small test window on the Windows computer of CI |
| 5. Packages and release | `.circleci/config.yml`, `scripts/`, `packaging/` | One tag builds, checks, signs the update list and publishes for both systems, and stops if anything is missing |
| 6. Local commands | `openctrl-core/src/command.rs`, `openctrl` | "Mute", "put this left" or "dark mode" run at once, without AI, through the same rules |
| 7. Settings and first start | `openctrl-ui`, `openctrl` | The approved screens work: AI, key, limit, agents, saved tasks, privacy, speech, and the three steps of the first start |

Parts 1 to 5 are built by agents, 6 and 7 in the main folder. Then three fresh reviewers go through everything: one for ways
around the rules, one for what a person would notice, one for Windows and the release.

## Order after that

1. A test version for Windows, which the owner tries on a real computer.
2. The benchmark with a real AI, as soon as there is a key with a little credit.
3. Version 0.1.0, when the limits in [core.md](../design/core.md) are met. The owner hears about it before the tag.
