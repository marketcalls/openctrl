# Step 1: memory check

Date: 2026-12-28. Status: approved by the owner on 2026-12-28. Work through the tasks in order, and tick each step when it is done.

**Goal:** prove, or disprove, that a GPUI command window can open on a shortcut, leave the user's app in front, and stay within the
memory, processor and speed limits. Nothing else is built on GPUI before that is known.

**How:** a plain test window without any design, a tool that measures it from outside, and a report with the numbers. The window is
never released. The three macOS permissions are tried here too, because stop depends on them.

**Design:** [core.md](../design/core.md), "Targets", "First start", and step 1 of "Order of work".

## Limits, from the design

| What | Goal | Limit |
|---|---|---|
| Memory while idle, window hidden (physical footprint) | 60 MB | 100 MB |
| Processor use while idle | under 0.5% of one core | 1% |
| Shortcut to ready for typing, 95th percentile | 50 ms | 100 ms |

1 MB is 1,048,576 bytes. All numbers come from a release build.

## Rules for every task

- Exact versions: `gpui =0.3.0`, `gpui_platform =0.3.0`, `global-hotkey =0.11.0`, Rust `1.101.0` in `rust-toolchain.toml`, edition 2024.
- `openctrl-core` compiles on all three systems. Everything Mac-only sits behind `cfg(target_os = "macos")`, its dependencies too,
  so that CI on Windows and Linux stays green without extra packages.
- No output or log ever contains what was typed, only how many characters.
- No fixed waits in the app. Measuring tools may wait.
- Before a full build, check that at least 4 GB of disk is free. If not, stop and tell the owner.
- `scripts/check.sh` passes before every commit. Push after every task and look at CI.

## What could go wrong for a person

None of these is in the acceptance tests, so each has its own test in the task named.

1. The shortcut is pressed twice quickly: one window, which closes again. Never two. (Task 3)
2. The system refuses the shortcut: the app says so and keeps running. (Task 3)
3. Two displays: the window opens on the one with the pointer. (Task 3)
4. Accents, an input method or emoji: every character arrives once. (Task 4)
5. A password field has the focus somewhere: stop cannot see keys then, and the app must know it. (Task 5)

## Files

| File | Job |
|---|---|
| `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml` | Workspace, exact versions, version `0.1.0` under `[workspace.package]` |
| `crates/openctrl-bench/src/usage.rs` | Memory and processor time of another process |
| `crates/openctrl-bench/src/drive.rs` | Presses keys, reads the app's events, finds the app in front |
| `crates/openctrl-bench/src/main.rs` | `openctrl-bench step1`: runs all measurements and writes the report |
| `crates/openctrl-test-app/src/main.rs` | A window with one text field that reports what reaches it. Also used in step 3 |
| `crates/openctrl-ui/src/{lib,shortcut,command_window,line_input}.rs` | The test window |
| `crates/openctrl-desktop/src/{lib,permissions,stop}.rs` | Permissions and the proof that stop works |
| `crates/openctrl/src/main.rs` | The app |
| `tests/acceptance/` | Package `openctrl-acceptance`, tests in `tests/step1.rs` |
| `scripts/dev-app.sh` | Builds and signs `target/openctrl-dev.app` |
| `docs/benchmarks/step-1-memory.md` | The report |

`openctrl-core` and `openctrl-drivers` start in steps 3 to 5. An empty crate now would prove nothing.

---

## Task 1: Measure another process

**Produces** (`openctrl-bench`, library and program):

```rust
pub struct Usage { pub footprint_bytes: u64, pub cpu: Duration }
pub fn usage(pid: u32) -> io::Result<Usage>;
pub struct Idle { pub max_footprint_mb: f64, pub cpu_percent: f64 }
pub fn measure_idle(pid: u32, settle: Duration, sample: Duration) -> io::Result<Idle>;
pub fn percentile(values: &[Duration], percent: f64) -> Duration; // nearest rank
```

- [x] Create the workspace. In `[profile.dev]` set `debug = "line-tables-only"` to save disk. In `[profile.release]` set
      `lto = "thin"`, `codegen-units = 1`, `strip = "symbols"`.
- [x] Write the failing tests:
  - `memory_grows_when_memory_is_used`: allocate and fill 64 MB. The footprint of this process grows by 60 to 80 MB.
  - `processor_time_is_real_time`: keep one core busy for 300 ms. `cpu` grows by 250 to 600 ms. This catches the classic mistake on
    Apple Silicon, where the system reports ticks instead of nanoseconds and results are 42 times too small.
  - `percentile_uses_nearest_rank`: of 1 to 100 ms, 95 gives 95 ms. Of one value, that value.
  - `a_missing_process_is_an_error`: `usage(u32::MAX)` is `Err`.
- [x] Run `cargo test -p openctrl-bench`. Expected: it does not compile, `usage` is missing.
- [x] Implement with `libc::proc_pid_rusage` and `ri_phys_footprint`. Convert processor time with `mach_timebase_info`.
- [x] Run the tests again. Expected: 4 passed. Compare once by hand with the system's `footprint` command: within 5%.
- [x] Commit: "Measure memory and processor use of another process".

## Task 2: Acceptance tests

**The owner opens the lock first,** see "What the owner does". These five tests say what done means for step 1. They start the real
app and the test app, need a screen, and are therefore marked `#[ignore = "needs a screen"]`. CI only compiles them.

**Produces** (`openctrl-bench::drive`):

```rust
pub struct App { /* child process, its events */ }
impl App {
    pub fn start(program: &Path, args: &[&str]) -> io::Result<App>;
    pub fn pid(&self) -> u32;
    pub fn wait_for(&mut self, event: &str, limit: Duration) -> Option<Event>;
}
pub struct Event { pub name: String, pub ticks: u64, pub chars: Option<usize> }
pub fn press_shortcut() -> u64;          // Option + Space, returns the time just before
pub fn press_escape();
pub fn type_text(text: &str);
pub fn front_app_pid() -> Option<u32>;   // from `lsappinfo`, which needs no event loop
pub fn between(start: u64, end: u64) -> Duration;
```

Events are single JSON lines on standard output, for example `{"event":"ready","ticks":123}`. `ticks` is `mach_absolute_time`,
which is the same clock in every process.

| Test in `step1.rs` | Passes when |
|---|---|
| `idle_and_hidden_stays_within_the_limits` | After opening and closing 20 times and 30 s of rest, 60 s of measuring show at most 100 MB and at most 1% |
| `ready_to_type_within_100_ms` | 50 openings, 95th percentile from key press to `ready` at most 100 ms |
| `typing_reaches_openctrl_and_not_the_app_in_front` | Typing `hello` and Return gives `submitted` with `chars` 5. The test app saw 0 characters, and its process stayed the front app throughout |
| `escape_gives_the_focus_back` | After Escape, typing `x` gives 1 character in the test app |
| `opens_over_a_full_screen_app` | With the test app in full screen, the window gets ready and the test app stays in full screen |

- [x] Write `openctrl-test-app`: one window, one text field that has the focus. Events: `focused`, `changed` with `chars`.
      `--full-screen` starts it that way and sends `full_screen` when the change is complete.
- [x] Write `drive.rs` and the five tests. A test types only after the test app has sent `focused`, and stops if any other app
      is in front, so that nothing is ever typed into the owner's own windows.
- [x] Run `cargo test -p openctrl-acceptance --release -- --ignored --test-threads=1`. Expected: 5 failed, because the app does not
      start yet.
- [ ] Commit: "Say what done means for step 1". The owner closes the lock.

## Task 3: The window opens and closes

**Produces** (`openctrl-ui`):

```rust
pub enum HideBy { Keep, Close }                  // keep the hidden window, or build a new one each time
pub struct Options { pub hide_by: HideBy, pub events: bool }
pub fn run(options: Options);                    // returns when the app quits
pub enum ShortcutError { Refused(String) }
pub struct Shortcut; impl Shortcut { pub fn register() -> Result<Shortcut, ShortcutError>; }
pub enum Visibility { Hidden, Shown }
pub fn toggle(now: Visibility) -> Visibility;
pub struct CommandWindow;
impl CommandWindow {
    pub fn new(shortcut: Result<(), ShortcutError>, cx: &mut Context<Self>) -> Self;
    pub fn notice(&self) -> Option<&str>;        // text shown to the person
}
```

`openctrl --events` sends events, `openctrl --hide-by keep|close` picks the way. The default is `keep`.

- [x] Write the failing tests:
  - `two_quick_presses_open_and_close_one_window`, with GPUI's `TestAppContext`: after two presses there is at most one window, and it
    is hidden.
  - `a_refused_shortcut_is_shown_and_the_app_keeps_running`: `CommandWindow::new(Err(Refused(..)), cx)` opens by itself, and `notice()`
    is "This shortcut is not available. Choose another one in Settings."
  - `opens_on_the_display_with_the_pointer`: a pure function `place(displays: &[Bounds<Pixels>], pointer: Point<Pixels>) ->
    Bounds<Pixels>`, tested with two displays, and with a pointer outside both, which gives the first.
- [x] Run them. Expected: they do not compile.
- [x] Implement:
  - `ActivationPolicy::Accessory` (no Dock icon) and `QuitMode::Explicit`.
  - The window: `WindowKind::PopUp`, no title bar, 640 by 64 points, a third from the top of the display. It takes the keyboard
    without activating the app. Never call `cx.activate`.
  - `Keep` hides through the window's own handle (`orderOut`), started from `cx.spawn` and not from inside a window update, because the
    system calls back into GPUI at once. `Close` uses `remove_window`.
  - `ready` is sent in `on_next_frame`, after the first picture with the focus in the text field. Not earlier: it has to mean that a
    person can type.
- [ ] Run the tests, then the two acceptance tests on speed and full screen. Expected: passed. If speed fails, note the number and go
      on: Task 6 decides.
- [ ] Commit: "Open and close a test window with a shortcut".

## Task 4: Typing, and giving the focus back

**Produces:** `LineInput`, a view with `pub fn text(&self) -> &str` and `pub fn clear(&mut self, cx: &mut Context<Self>)`.

- [x] Write the failing tests with `simulate_input` and `simulate_keystrokes`:
  - `characters_arrive_once`: `é`, `ü`, `你好` and `👍🏽` give exactly that text.
  - `an_unfinished_input_method_text_is_replaced_not_added`: marked text `ni`, then committed `你`, gives `你`.
  - `backspace_removes_a_whole_emoji`: `a👍🏽` becomes `a`.
  - `return_submits_and_clears`: sends `submitted` with the number of characters a person sees, and the field is empty.
- [x] Implement `EntityInputHandler` with `unicode-segmentation`. Only typing, Backspace, Return and Escape. Selection, copy and
      paste come with the real design in step 7.
- [ ] Run the tests, then the acceptance tests on typing and Escape. Expected: passed.
- [ ] Commit: "Type into the test window and give the focus back".

## Task 5: Permissions, and proof that stop works

**Needs** the owner's development certificate, see below. Without one, macOS forgets the permissions after every build.

**Produces** (`openctrl-desktop`):

```rust
pub enum Permission { ControlApps, WatchInput, RecordScreen }
pub fn granted(permission: Permission) -> bool;
pub fn ask(permission: Permission);
pub fn can_control(pid: i32) -> bool;            // really reads one value from that app
pub enum StopProof { Works, NoEvents, SecureInput }
pub struct StopWatch;
impl StopWatch {
    pub fn start() -> Result<StopWatch, StopError>;
    pub fn prove(&self, limit: Duration) -> StopProof;
}
```

- [ ] Write `scripts/dev-app.sh`: release build, `target/openctrl-dev.app` with a fixed identifier and `LSUIElement`, signed with the
      certificate "openctrl development". Without that certificate it stops and says how to make one.
- [ ] Write the failing tests:
  - `only_our_own_test_event_counts`: a pure function that accepts an event only with the marker of this run, and not one with another
    marker or none.
  - `no_event_within_the_limit_means_no_events`: with an empty channel and 50 ms, the result is `NoEvents`.
  - `secure_input_is_named`: when the system reports secure input, the result is `SecureInput`, without sending an event.
- [ ] Implement. The tap only listens. The test event is the release of F20 without a press, which no app reacts to, and it carries the
      marker in the event's user data.
- [ ] Add `openctrl --permissions`: lists the three permissions with one sentence each, asks for what is missing, then shows the result
      of `prove` and of `can_control` for the app in front.
- [ ] With the owner, by hand on the signed app, writing down each result:

  | Try | Expected |
  |---|---|
  | All three allowed | `Works` |
  | Watching input withdrawn while running | `NoEvents` within one second, no crash |
  | Control of apps withdrawn | `can_control` is false |
  | A password field has the focus | `SecureInput` |
  | New build, same certificate | The permissions are still there |

- [ ] Note as **not tested**: allowing only some apps, which needs macOS 27.3, and whether macOS 27 warns when an app reads the
      clipboard. Both must be tested before step 4 is finished, and until then the README does not claim that macOS 27 works.
- [ ] Commit: "Ask for permissions and prove that stop works".

## Task 6: Measure and decide

- [ ] Write `openctrl-bench step1`: starts the signed app once with `keep` and once with `close`, and for each measures idle use
      (30 s rest, 60 s measuring) and 50 openings. Then once more for the better one: 5 minutes idle, and again after the Mac has slept
      and woken up. It writes the numbers as a table.
- [ ] Run it with nothing else heavy open. Run the five acceptance tests. Expected: 5 passed.
- [ ] Decide:

  | Result | What happens |
  |---|---|
  | One way meets all limits | Take it. If both do, take the one with less memory, unless only the other meets the 50 ms goal |
  | Memory above 100 MB both ways | Look for the cause with `footprint` and `vmmap`, try at most three changes, one at a time, and write each down |
  | Still above | **Stop.** Bring the numbers to the owner, with the alternatives from the design. No step 2 |
  | Only speed misses its limit | Not a blocker by the design. Write the real number down and claim nothing |

- [ ] Remove the way that lost, with its option.
- [ ] Write `docs/benchmarks/step-1-memory.md`: hardware class, system version, commit, every run, what was not tested, the decision.
- [ ] Link it from the README, still as "test window, not the app". Commit, push, look at CI, and tell the owner the result.

## What the owner does

1. **Reviews this plan,** above all the five acceptance tests in Task 2.
2. **Opens and closes the lock on the acceptance tests.** `.claude/settings.json` keeps the coding agent from changing them, and right
   now also from creating them. The owner removes the line `Edit(/tests/acceptance/**)` before Task 2 and puts it back after it.
   The open lock is never committed.
3. **Makes a development certificate** before Task 5, once: Keychain Access, Certificate Assistant, Create a Certificate, name
   `openctrl development`, type Code Signing. It costs nothing and is not the paid account for releases.
4. **Allows the three permissions** when macOS asks, and helps with the table in Task 5.
