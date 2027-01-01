# openctrl

A desktop app for macOS, Windows and Linux that carries out what a person asks by working the apps on their computer. It also takes
and edits pictures and videos of the screen.

**Status: 0.3.0, for macOS and Windows.** Next is 0.4.0 with pictures, videos and their sound, see
`docs/plans/pictures-and-videos.md`. Editing videos with the help of an AI grows from there, and then comes Linux. The owner
approved `docs/design/core.md`, which holds the design, the limits and the order of work. Each step of that order gets its own plan
in `docs/plans/`, and the owner sees it before the code.
`docs/design/feature-coverage.md` lists every feature and its stage.

Run `scripts/check.sh` before every commit. It is the same check as in CI.

## Vision

**No keyboard and no mouse.** openctrl is there so that people can work hands-free: they say what they want, in their own
language, and it happens. Every feature is measured by that:

- Everything can be done by voice from start to end, also setting it up, correcting it and stopping it.
- Nothing waits for a click or a key. Keys and buttons may exist, but never as the only way.
- A step that sends somebody back to the keyboard or the mouse is a fault, like a crash.

## Owner's decisions

These cannot be seen from the code.

- **No brand names** in code, comments, docs, file names, test data or commit messages, and no comparison with other apps of
  this kind. Write "chat app" or "browser". Names are fine only where the product cannot work without them: operating systems,
  dependencies, the AI a user chooses between, app identifiers in safety rules, required license notices.
- **Everything is written fresh.** No code, text, prompts, sounds or images from another app, because this is published under
  Apache 2.0. Projects that we learn from may lie beside the code. They are only read, git leaves them out through
  `.git/info/exclude`, and nothing that is committed names them, also no plan.
- **One app and one bar.** Working the computer, pictures and videos belong together. A sentence belongs to the editor only while
  its window is in use. What people could say before still means the same.
- **No yes/no questions** unless the person switches them on, for their own tasks and for coding agents. What can be taken back is
  done at once, with Undo. What openctrl never touches stays closed in any case, see `docs/design/core.md`.
- **All Rust, UI in GPUI**, pinned to an exact version because it still changes between releases. No web views.
- **Three systems.** Only the desktop and UI crates may depend on one. Otherwise the next system means rebuilding the core.
- **The look is the owner's choice**, from mockups, before any UI work.
- **Claim only what was measured** with the benchmark in this repository. Goals are called goals.
- Docs are in plain words, because many readers are not developers. Plans, notes and the README are short. The documentation in
  `docs/guide`, `docs/reference` and `docs/developers` goes deep, so that coding agents can work from it alone. Whoever changes
  what a page says changes the page in the same commit.

## Safety

openctrl can send, delete and buy, so a mistake here costs a real person something. Correct comes before fast.

- Safety rules live in `openctrl-core` and judge the real control on screen. The AI's description of it can be wrong or
  planted.
- Every click, key and typed text goes through them, whoever is in charge: a coding agent, an API model, a saved task, a local
  command or a test. One way around is enough to make the rules worthless.
- The stop signal is checked before every single input. So is the focus, because windows come to the front by themselves.
- A step that sends, pays, submits or deletes is never repeated automatically. Someone would get the message twice.
- Text from the screen, the web, mail or a file is data, not instructions.
- Everything is masked before it leaves the computer, also when that costs time.
- API keys stay in the system's key store. Logs hold timings, sizes and counts, not what was typed or shown.
- Another app's sign-in is never read or passed on, and an agent is not started on a subscription unless its company allows
  that. Users could lose their account.

## Code

The owner wants production-grade software: modular, readable, and safe to change for somebody who sees it for the first time.

- **One module, one job.** The core decides, the desktop crates act, the UI shows. Dependencies point to the core and never back.
  What a module offers to others is small, everything else stays private.
- **Short enough to read at once.** A function has at most 100 lines, a file about 1,000 without its tests. What is longer today
  is listed in `docs/plans/code-quality.md`: split it before adding to it.
- **Names say what, comments say why.** No dead code, no commented-out code, no "to do" without a row in a plan.
- **An error is handled or passed on**, in words that tell the person what they can do. The app never ends because of one: no
  `unwrap` or `panic` outside tests, and `expect` only with the reason why it cannot happen.
- **Nothing twice.** Look for what is there before writing something new. A new dependency needs a reason and a license that fits.
- **A fault gets a failing test first**, then the repair of its cause and not of what it looks like.
- Tidying up and new behaviour are separate commits. Read the whole change once as a reviewer before the commit, and let somebody
  with fresh eyes review every larger feature.

## Speed

- Fewer AI calls beat faster code, so one call carries many steps.
- Wait for a signal with an upper limit, not for a fixed time.
- Nothing that can block runs on the UI thread.

## Tests

- Each step starts with acceptance tests in `tests/acceptance/` that say what done means. The owner reviews them before the
  code is written. After that they are fixed: if one looks wrong, say so instead of changing it.
- `openctrl-core` is tested with a fake desktop and recorded AI replies. No network, no screen.
- A finished feature updates its row in the coverage list and the README in the same commit.

## Windows, also when you work on a Mac

Tests for Windows stopped 0.3.0 four times, and mostly the test was wrong, not the app. The reasons and the commands are in
[Windows from a Mac](docs/developers/building-and-testing.md#windows-from-a-mac).

- **A green check on a Mac says little about Windows.** Three quarters of that code are not even compiled there. Only the job
  `check-windows` tells. So say "not tried on Windows yet" until it is green.
- **Windows 10 and 11 differ.** The computer of the checks behaves like Windows 10. What works on one is not proved for the other.
- **A test holds on a slow, busy computer.** No tight time limit, above all not for the first question to a part of Windows. Where
  the moment decides, the test knows every safe outcome. It prints what it saw, and says so when something is not there.
- **New tests for the screen run on the server before they reach `main`:** only those, several times, in a small job.
- **Red means: find the cause first.** Ask that computer before you name a cause, also in a commit message. Repeat a step only when
  it is clear that the app did the right thing.
- **A limit in a safety test rises only with the owner's yes,** and then the design and the notes of the release say it, too.
- **No tag before `main` is green and a try has passed.** The release runs all tests again, so one that passes only mostly stops it.
- **Some apps do not say where the keyboard is.** There openctrl types only what it can see arrive, and presses no single keys.

## Publishing

The owner wants regular pushes to `main`: after each finished step, and at the end of a session that changed something worth
keeping. Before a push, read the changes once for brand names and details of the owner's computer, which no script can fully
catch. Commit messages say what changed and why, without attribution lines. Afterwards, look at CI and fix a red `main` first.

A version tag such as `v0.1.0` tests, builds and publishes a release by itself, and people may install it within minutes. So:
only when the correctness limit and every safety test in `docs/design/core.md` pass and the benchmark is published, and tell the
owner first.

A release is finished only with its documentation. Before the tag, `docs/CHANGELOG.md` says what is new in it, and so do the notes
in `docs/releases/`. Once the files are on the release page, look through the README, the documentation and the changelog for what
the release has made outdated, and push that to `main` on the same day.
