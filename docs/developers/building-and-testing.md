# Building and testing

```sh
git clone https://github.com/marketcalls/openctrl
cd openctrl
bash scripts/check.sh        # everything that has to pass before a commit
```

- openctrl is written in Rust. The right version is in `rust-toolchain.toml` and loads by itself, if Rust was installed with
  `rustup`.
- `scripts/check.sh` needs no screen, no AI, no key and no account. CI runs the same script on macOS, Windows and Linux.
- Tests that touch a real screen, a real keyboard or your plan are left out. Each says why, and runs only when you ask for it.
- The app runs on macOS and Windows. On Linux you can build and test the core, but there is no app.

| You want to | Go to |
|---|---|
| build it for the first time | [Setting up](#setting-up) |
| start your own build | [Start your build](#start-your-build) |
| know in which crate something belongs | [The crates](#the-crates) |
| test a change of the core | [The fake desktop](#the-fake-desktop-and-prepared-replies) |
| try it on a real screen | [Tests on a real screen](#tests-on-a-real-screen) |
| know which tests you may not change | [Acceptance tests](#acceptance-tests) |
| measure it | [The benchmark](#the-benchmark) |
| see what it makes of many requests | [Many requests at once](#many-requests-at-once) |

## Setting up

Everybody needs `git`, `bash` and Rust from [rustup.rs](https://rustup.rs). `rust-toolchain.toml` says `1.101.0`, with `rustfmt`
and `clippy`.

| | macOS | Windows | Linux |
|---|---|---|---|
| Compiler for C and the linker | `xcode-select --install` | Visual Studio Build Tools with "Desktop development with C++" | `gcc` or `clang` |
| `bash` | comes with it | Git for Windows brings it along. Run the scripts in "Git Bash" | comes with it |
| What CI uses | Xcode 27.3.0, Apple Silicon | Windows Server 2022 with a screen | Ubuntu 24.04 |
| What gets built | everything | everything, except what is only for a Mac | everything but the app: its crates are empty there |

- More is needed only for packages: `jq` for the licenses, and OpenSSL 3 for signing. See
  [Release and update](release-and-update.md).
- `shellcheck` is optional. `check.sh` uses it if it is there.
- Nothing is installed by the scripts. What they load goes to `target/tools/`, and a file with another hash is never used.
- The folder `target` grows to several gigabytes.

### The two engines for speech

| | Packed small model | Larger models |
|---|---|---|
| Code | `third-party/tinyasr`, always built | The engine sherpa-onnx, only with the feature `engine` |
| Files for a build | none | 23 to 130 MB of libraries, once |
| Files to run | the model, from `bash scripts/tool.sh speech` | the model, loaded in the settings of the app |

A plain `cargo build` has no engine for the larger models. Then the page Speech offers none, and if there is no packed model
either, it says `This build of openctrl was made without it.` To build with the engine:

```sh
export SHERPA_ONNX_LIB_DIR="$(bash scripts/tool.sh engine)"
cargo build --release -p openctrl --features engine
```

On Windows also set `RUSTFLAGS="-C target-feature=+crt-static"`. Without it, the program needs extra files from Microsoft.
`crates/openctrl-speech/build.rs` compares the hashes of the libraries and stops if one is different.

A debug build looks for the packed model in `target/tools/speech`, where the script puts it. A release build looks beside itself,
as in a package.

## Start your build

| System | Command | Good to know |
|---|---|---|
| macOS | `bash scripts/dev-app.sh`, then `open target/openctrl-dev.app` | An app with a name of its own, `openctrl (development)`, and a lasting signature. macOS remembers its permissions after the next build |
| macOS, only to look at something | `cargo run -p openctrl` | macOS asks for the permissions of your terminal |
| Windows | `cargo run -p openctrl` | A debug build opens a console and prints there |

- **The script for a Mac needs a certificate of your own once.** If there is none, it says how to make it: Keychain Access,
  Certificate Assistant, Create a Certificate, with the name `openctrl development`, the type "Self-Signed Root" and "Code
  Signing".
- **Only one openctrl runs at a time.** Quit the installed one first, or your start only opens its bar.
- **Your build uses the same settings folder** as the installed app: `~/Library/Application Support/openctrl` or
  `%APPDATA%\openctrl`. The key store may ask before it gives a key to another program.
- **Start the development app with `open`.** Started directly, it gets the permissions of the terminal. To see what it may do:

```sh
open -n -W --stdout /tmp/openctrl.txt target/openctrl-dev.app --args --permissions; cat /tmp/openctrl.txt
```

All options: [Command line](../reference/command-line.md).

## The crates

Two rules decide where something belongs. **`openctrl-core` knows nothing** about the system, the network or the windows, and all
safety rules are in it. **Only the crates for the desktop and the windows** may depend on a system.

| Crate | What it is for | Uses |
|---|---|---|
| `openctrl-core` | What openctrl decides: safety rules, the task loop, steps, short commands, masking, saved tasks, settings | none of the others |
| `openctrl-desktop` | What openctrl needs from the system: reading windows, clicks, keys, the stop keys, microphone, sound of an app, pictures, key store, connection of the helper. From 0.4.0 also recording, playing and saving videos, the printer and the trash | core, picture |
| `openctrl-picture` | Changes a picture by orders and draws it, and what lies over a video. Writes and reads PNG, JPEG, PDF and GIF. From 0.4.0 | core |
| `openctrl-drivers` | The way to the AI: services with a key, and Claude Code, Codex, Antigravity and OpenCode | core |
| `openctrl-ui` | What a person sees: bar, settings, first start, drawings on the screen. From 0.4.0 also the editor, the library and the window for cutting. Built with GPUI | core, picture |
| `openctrl-speech` | Turns speech into text on this computer, in a process of its own | |
| `openctrl-cloud-speech` | Turns speech into text with Sarvam | speech |
| `openctrl-slides` | Writes a presentation as a `.pptx` file | core, and `openctrl-picture` for measuring text |
| `openctrl-update` | Finds, checks and installs a new version | |
| `openctrl` | The app: puts all of it together | all above |
| `openctrl-agent` | The MCP server that a coding agent starts. Passes calls on to the app | core, desktop |
| `openctrl-bench` | The benchmark. Looks at openctrl from outside | core, only in tests |
| `openctrl-test-app` | A window with known controls, so that tests never touch your own apps. Only on a Mac | |
| `openctrl-acceptance` | In `tests/acceptance`: what done means, step by step | bench |

Folders beside them:

| Folder | What is in it |
|---|---|
| `scripts/` | Checks, packages, release. Each script says in its first lines what it does |
| `packaging/` | What goes into the packages: the setup for Windows, the rights of the Mac app, licenses |
| `third-party/` | Code and lists of others, each with a README or a source. Our format and lints are not for them |
| `docs/` | These pages, the design, the plans, the release notes |

What talks to what while openctrl runs: [How it works](how-it-works.md).

## scripts/check.sh

It runs all checks, also after one has failed, and lists at the end what failed. It ends with 0 and `All checks passed.`, or with
1 and `FAILED: {name}` for each.

| Name | What it runs | What it finds |
|---|---|---|
| Repository | `scripts/check-repo.sh` | Keys, e-mail addresses and personal paths in any file, and links between documents that lead nowhere |
| Shell scripts | `shellcheck scripts/*.sh .claude/hooks/*.sh` | Mistakes in scripts. Only if `shellcheck` is there |
| Format | `cargo fmt --all --check` | `cargo fmt --all` repairs it |
| Lints | `cargo clippy --workspace --all-targets --locked -- -D warnings` | Every warning counts as an error. `Cargo.toml` adds what we want beyond the usual: no `unwrap` or `panic` outside tests, a reason beside every `unsafe`, no function over 100 lines |
| Tests | `cargo test --workspace --locked` | All tests that are not left out |

`check-repo.sh` looks only at files that git knows, so add a new file first.

CI does the same for every push to `main` and to a branch with an open pull request, and more on each system:

| Job | More than `check.sh` |
|---|---|
| `check-linux` | nothing |
| `check-mac` | The real key store, the [benchmark build](#the-benchmark), and a clip that the packed model has to understand |
| `check-windows` | The real key store, the benchmark build, and the tests on a real screen, because nobody works at that computer. It installs the part of Windows for videos first. With `OPENCTRL_TESTS_NEED_VIDEO` a test that finds no such part is an error there, and on any other computer it only says so |

The checks run on CircleCI. Pull requests from forks are checked on GitHub instead, so that they come near no key.

## The fake desktop and prepared replies

The core is tested without a screen, without a network and without an AI. In their place there are
[made-up ones](../../crates/openctrl-core/src/task/fake/):

| Part | Name | What it does |
|---|---|---|
| Desktop | `FakeDesktop`, `World`, `Pane`, `Thing` | Windows with controls. Each control has an `Effect`, such as `Send`, `Open` or `Switch` |
| AI | `FakeAi`, `says([...])` | Gives prepared replies. They can break off, repeat themselves, make no sense or claim what is not true. With `thinks_until_stopped`, it is always slower than a decision model |
| Decision model | `FakeDecisions`, `decides(from, [...])` | Gives prepared answers, each with how sure it is. It can also be sure of something wrong, or fail |
| Person | `FakePerson` | Answers questions from a list, and says no when the list is empty. Can say something in between, tell it to wait, or leave |
| All together | `Stage` | `stage(windows, replies)`, then `play("the words of the person")` |

A complete test, as it stands in [tests.rs](../../crates/openctrl-core/src/task/tests.rs):

```rust
#[test]
fn a_request_is_carried_out_with_one_reply() {
    let reply = says([fill("Message", "hi"), press("Send"), done("Sent.")]);
    let mut stage = stage(vec![chat()], [reply]);
    let report = stage.play("send hi to Sam");
    assert_eq!(report.outcome, done_with("Sent."));
    assert_eq!(stage.sent(), ["hi"]);
    assert_eq!(report.turns, 1);
    assert!(stage.person.questions.is_empty());
}
```

| Helper | Meaning |
|---|---|
| `press("Send")`, `fill("Message", "hi")`, `types(...)`, `opens("Notes")`, `done("Sent.")`, `step(...)` | Steps of the AI, found by the name of the control |
| `says([...])`, `breaks_off([...])`, `makes_no_sense([...], "why")` | One reply: complete, cut off, or useless after these steps |
| `picks("Unread", 0.99)`, `picks_no_control(...)`, `leaves_it_to_the_ai(0.99)`, `decides_nothing(trouble)` | One answer of the decision model, for `stage.decisions` |
| `pane(number, app, title, things)`, `dialog(...)`, `chat()` | Windows |
| `button(name, effect)`, `field(name, value)`, `text(words)` | Controls |
| `stage.after(1, Moment::Think, \|w\| ...)` | Changes or looks at something at an exact moment |
| `stage.person.yes`, `stage.person.answers`, `stage.person.questions` | What the person will say, and what they were asked |

The app has its own for what surrounds a task: `FakeTools` in the tests of `openctrl/src/job.rs`, and a decision model in
`openctrl/src/draft/decided/fake.rs`. A test puts `Decisions::saying([Says::Press("New note")])` into `decisions` of `FakeTools`, and
the way into `decides`.

**The fake world has rules of its own.** It writes down what must never happen, such as a click after Stop or a step without the
yes that it needs. Every test fails if there is something on that list, also if it checks something else.

Run one group of tests: `cargo test -p openctrl-core task::tests`. All of the core: `cargo test -p openctrl-core`.

### Which tests are where

| Place | What is tested |
|---|---|
| `openctrl-core/src/task/` | The task loop. `patience` for an AI that needs time, `slips` for small mistakes, `forms`, `recipients`, `conversation`, `software`, `real` with the real safety rules |
| `openctrl-core/src/task/random.rs` | 2,000 random worlds in which anything goes wrong at any moment. Each has a number, so a failure can be seen again |
| `openctrl-core/src/safety/tables.rs` | What must not ask, what must ask and what must be refused, one line each. **A new way around the rules becomes a new line here** or in `ways_around.rs` |
| `openctrl-desktop/src/mac/fake.rs` | An app that exists only in a test, and can hang, lose the focus or change its list at the wrong moment |
| `openctrl-desktop/src/film/`, `video/` | Recording, cutting and saving with a made-up screen and a made-up tone. The files are real |
| `openctrl/src/stories` | From the spoken sentence to the file on the disk, for pictures and videos: the real engine, windows, recorder and library around a made-up computer. One of them takes some seconds, because a recorder needs as long as it records |
| `openctrl/src/stories/videos/slides.rs` | The same for somebody who makes slides while a video is recorded, or while the editor or the window for cutting is open, by voice and through a coding agent |
| `openctrl/src/stories/videos/slides/ways.rs` | The same in each of the five ways to decide, with a decision service that answers, that is silent, and that is wrong and sure of it |
| `openctrl-core/src/pages.rs` | The pages in `docs/`. It reads the examples out of them, such as every sentence about pictures and videos |
| `openctrl-drivers/src/tests/` | A small web server on this computer that plays every service in its real format, as slowly and as badly as the test wants |
| `openctrl-drivers/src/own_agent/` | Own agents, with a prepared program in their place |
| `openctrl-drivers/src/decisions/tests.rs` | The services for decisions, with the same small web server |
| `openctrl-ui/src/` | Windows and bar, without showing anything |
| `openctrl-speech/tests/` | The process for speech, also with one that breaks |
| `openctrl-slides/src/tests.rs` | Finished presentations, read again. `tests/check.rs` holds what the apps are strict about, and `tests/looks.rs` that every text has its place, size, font and color |
| `openctrl-desktop/src/slides/tests.rs` | Which app gets a presentation, and that no file is written over that somebody has changed or has open. Asks the system and opens nothing |
| `openctrl-slides/src/place/tests.rs` | That nothing on a slide stands outside or over something else |
| `openctrl/src/slides/tests/` | What becomes of the files of presentations: writing, keeping, "undo that" and "do it again". In folders and with a trash of their own, and no app opens |
| `openctrl/src/engine/agents/tests/played.rs` | A whole order for a presentation: from the spoken sentence, or from a coding agent, to the file and back with "undo that". The screen, the app and the AI are pretended. What stands in the file is read with `slides.rs` of the benchmark, which shares no code with the part that wrote it |
| `openctrl-update/src/` | Loading, checking, installing and going back, in folders for the test |
| `openctrl/tests/who_may_answer.rs` | That a normal build cannot let a program say yes |

## Tests on a real screen

These are marked with `#[ignore = "why"]`. They run only with `-- --ignored`.

**Before you start one:** save your work, and do not touch the keyboard or the mouse until it is over. On a Mac, allow your
terminal under Privacy & Security in Accessibility, Input Monitoring and Screen Recording, and start it again.

### macOS

| Command | What it does to the computer |
|---|---|
| `cargo test -p openctrl-desktop mac::on_screen -- --ignored --test-threads=1` | Opens the test app, and presses and types only in it. No other app is read |
| `cargo test -p openctrl-desktop stop:: -- --ignored --test-threads=1` | Presses Esc and other keys, to show that Stop is noticed |
| `cargo test -p openctrl-desktop dials -- --ignored --test-threads=1` | Changes the sound and the look of the Mac for a moment, and takes a picture of the screen |
| `cargo test -p openctrl slides::on_screen -- --ignored --nocapture --test-threads=1` | Opens your app for presentations with small files of the test, changes one, minimizes a window, closes their windows with the keys, and puts one into the trash and back |
| `cargo test -p openctrl-acceptance --release -- --ignored --nocapture` | Starts openctrl and presses real keys, only while the test app is in front |

### Windows

| Command | What it does to the computer |
|---|---|
| `cargo test -p openctrl-desktop windows:: -- --ignored --test-threads 1 --show-output` | What CI runs. Works a window of its own, and also presses keys, opens the settings of Windows, a folder, a console, a terminal, a browser and the window to run a program, shows the desktop, puts a file on it for a moment, takes a picture of the screen, plays a tone, changes the clipboard, the sound and the colors. From 0.4.0 it also does everything of `film::windows` [below](#pictures-and-videos) |
| `cargo test -p openctrl-ui by_hand -- --ignored --nocapture` | Shows the sign of a recording and waits up to two minutes until somebody has dragged it and pressed Stop on it. Nothing is recorded |
| `cargo test -p openctrl slides::on_screen -- --ignored --nocapture --test-threads 1` | The same as on a Mac. CI cannot run it, because its computer has no app for presentations |

**`--ignored` without a name runs everything that is left out,** also the microphone and a tone from the speakers. Give the name,
as above.

### Pictures and videos

From 0.4.0. Most of it is tested without any of these: with made-up pictures and a made-up tone that go through the real files. What
follows needs the real computer, so it is left out. On a Mac, `film::mac::real` has run. On Windows, those for videos and for recording
the screen have run on two servers, which have no loudspeaker, microphone or camera. **None of those with the camera or the microphone
had run with a real one when this was written.** So a first run may also find a fault in the test.

What is recorded is thrown away right after each test. Still, close what nobody may see. Most tests on a Mac record a window of the
test app that [shows in each picture when it was drawn](../reference/command-line.md#openctrl-test-app), and a display only while that
window covers it. So they say by themselves whether a video is in step.

| Command | System | What it does to the computer |
|---|---|---|
| `cargo test -p openctrl-desktop --lib film::mac::real -- --ignored --nocapture --test-threads 1` | Mac | Records windows, the screen and the sound of the computer, opens windows of the test app, plays quiet tones, moves the pointer and puts it back. Takes about five minutes |
| `cargo test -p openctrl-desktop --lib film::mac::camera -- --ignored --nocapture` | Mac | Turns on the camera. The system asks for the permission |
| `cargo test -p openctrl-desktop --lib mac::taking -- --ignored --nocapture --test-threads 1` | Mac | Takes pictures of the screen. `mac::on_screen::taking` does it with the test app |
| `cargo test -p openctrl-desktop film::windows -- --ignored --nocapture --test-threads 1` | Windows | Records windows, sound, pointer and camera, plays a quiet tone, moves the pointer and clicks. One test waits 20 seconds for somebody to lock the computer |
| `cargo test -p openctrl-desktop video::windows -- --ignored --nocapture` | Windows | Only measures how large a video this Windows can write. Takes long |
| `cargo test -p openctrl-desktop --lib film::voice -- --ignored --nocapture` | Both | Turns on the microphone for a moment |
| `cargo test -p openctrl-desktop --lib trash -- --ignored --test-threads 1` | Both | Puts a file and a recording into the trash and takes them out again |

`cargo run --release -p openctrl-desktop --example record-screen 5` records the whole screen for five minutes beside a window of its
own, on both systems. Every minute it says how much memory and processor that takes, and at the end whether that window is in the
video, which it must not be.

What each of them proves, by its name:

| Where | Tests |
|---|---|
| `film::mac::real` | `a_window_that_has_to_go_is_in_no_picture_any_more`, `a_screen_on_which_nothing_moves_gives_pictures_all_the_time`, `the_sound_of_the_computer_arrives_without_a_gap`, `the_sound_of_a_hidden_app_is_not_recorded`, `a_recording_of_the_screen_can_be_opened` |
| `film::mac::real`, whole recordings | `a_video_of_a_window_is_in_step_and_has_the_pointer`, `a_video_of_a_display_is_in_step_and_has_the_pointer`, `sound_and_picture_stay_together_for_two_minutes`, `nothing_of_a_pause_is_in_the_video`, `what_is_cut_out_is_gone_and_what_is_hidden_is_black`, `a_recording_that_is_killed_is_there_afterwards` |
| `film::mac::real`, windows that change | `a_window_stays_in_its_video_wherever_it_is`, `a_window_that_its_app_only_hides_ends_the_recording`, `a_window_in_the_dock_does_not_end_the_recording`, `a_hidden_app_is_in_no_picture_of_a_display` |
| `film::mac::camera`, `film::voice` | `a_real_camera_gives_pictures_with_the_right_times`, `a_real_microphone_gives_its_sound_with_the_right_times` |
| `mac::taking` | `every_display_is_there_with_all_its_pixels`, `a_display_with_fewer_pixels_is_made_larger`, `a_window_is_the_same_alone_and_on_the_screen_and_can_be_left_out`, `the_pointer_is_drawn_in` |
| `mac::on_screen::taking` | `a_picture_to_work_on_says_what_is_in_the_window`, `one_control_has_a_little_room_around_it`, `what_is_left_out_of_the_screen_is_not_there` |
| `windows::on_screen::taking` | `a_picture_to_work_on_says_what_is_in_the_window`, `a_window_looks_the_same_alone_and_on_the_screen`, `a_window_that_must_not_be_in_the_picture_is_painted_over`, `the_whole_screen_has_all_pixels_of_every_display` |
| `film::windows::on_screen`, recording | `a_window_is_recorded_while_a_clock_runs_in_it`, `a_video_shows_the_same_as_a_picture_in_both_ways`, `a_picture_comes_again_and_again_although_nothing_changes`, `a_window_moves_changes_its_size_and_closes_while_it_is_recorded`, `a_window_that_changes_its_size_again_and_again_is_recorded_to_the_end`, `an_area_is_cut_out_exactly_there` |
| `film::windows::on_screen`, what has to stay out | `a_hidden_app_is_in_no_picture_of_a_video`, `a_hidden_app_is_in_no_picture_behind_a_window_that_lets_it_through`, `a_hidden_app_that_hangs_is_in_no_picture`, `a_hidden_window_that_is_recorded_alone_stays_covered_while_nobody_sees_it`, `a_hidden_dialog_is_in_no_picture_of_a_window_that_moves_below_it`, `a_window_of_openctrl_is_in_no_picture_of_a_video_and_can_be_seen_again_afterwards` |
| `film::windows::on_screen::devices` | `what_another_app_plays_is_recorded`, `what_openctrl_plays_is_left_out_if_windows_can_do_that`, `what_a_hidden_app_plays_is_left_out_if_windows_can_do_that`, `the_camera_gives_pictures_with_the_right_times`, `the_pointer_is_where_one_sees_it_on_every_display`, `a_click_is_heard`, `a_computer_that_is_locked_ends_the_recording`, `everything_together_becomes_a_recording_that_can_be_opened` |
| `windows::clipboard` | `everything_that_was_copied_comes_back_in_all_its_forms`, `a_picture_comes_and_goes` |
| `trash` | `a_file_goes_to_the_trash_and_comes_back` on a Mac, `a_file_goes_to_the_bin_and_comes_back` on Windows, `a_recording_goes_to_the_trash_as_a_whole_and_comes_back` on both |

**To look at.** These draw into files, and nothing appears on the screen. Make the folder first.

| Command | What is in the files |
|---|---|
| `OPENCTRL_PICTURES=/tmp/look cargo test -p openctrl-ui --lib pictures -- --ignored` | Every window of openctrl, also the editor, the darker screen, the library, the sign and the window for cutting. Without the variable they go into `target/pictures` |
| `LOOK=/tmp/look cargo test -p openctrl-picture look -- --ignored` | Every mark, and what lies over a video: camera, pointer, covers |

**To measure.** These prove nothing, and print how long something takes. Close other programs first.

| Command | What it measures |
|---|---|
| `cargo test --release -p openctrl-picture speed -- --ignored --nocapture` | Drawing marks, effects, a very long page, writing files |
| `cargo test -p openctrl-ui --lib tests::speed -- --ignored --nocapture` | Dragging in a picture with 50 marks, a video of an hour with 300 cuts |
| `cargo test --release -p openctrl-desktop --lib -- --ignored --nocapture hundreds_of_cuts how_long_an_hour how_large_and how_fast_with` | A timeline of an hour, hundreds of cuts, and how large and how fast files become. With `OPENCTRL_LOOK` and a folder, the files stay there |
| `cargo test --release -p openctrl-desktop --lib after_an_hour -- --ignored --nocapture` | Whether sound and picture still go together after an hour. It takes some minutes, and it can fail |
| `cargo test --release -p openctrl pictures::tests::speed -- --ignored --nocapture` | The library with 10,000 pictures |

A computer without the part for videos, such as some editions of Windows, makes the quick tests print `NOT TRIED`, and they pass.
With `OPENCTRL_TESTS_NEED_VIDEO=1`, as in CI, they fail instead.

### Windows from a Mac

You can write code for Windows on a Mac, but hardly try it there.

| What | On a Mac |
|---|---|
| The parts that only decide: `habits`, `input`, `keys`, `kind`, `names`, `notice`, `pages`, `pixels`, `points`, `same`, `sheet` | `scripts/check.sh` tests them. That is about a quarter of `crates/openctrl-desktop/src/windows` |
| Everything else there, and what is behind `cfg(target_os = "windows")` | Not compiled by `check.sh`, which passes with any mistake in it. `scripts/lint-windows.sh` compiles it, and runs nothing |
| The tests on the screen of Windows | Only on a Windows computer, or in the job `check-windows` |
| The setup for Windows | CircleCI builds and tries it: `circleci run trigger --branch main --param run=try` |

So put what can be decided without Windows into one of the parts above, where a quick test on any computer reaches it. This finds
the mistakes that the compiler can see, in the code for Windows of all crates:

```sh
bash scripts/lint-windows.sh                   # everything, one to two minutes
bash scripts/lint-windows.sh openctrl-desktop  # one crate, some seconds
```

Nothing is linked and nothing runs, so it says nothing about what openctrl does there. Parts in C are left out: small stand-ins
write empty files in place of a compiler.

**What is different on the computer of the checks.** It is a server with the windows of Windows 10, and it is slower than yours:

- The first question to a part of Windows starts that part. "What plays?" took 2.4 seconds there, and some milliseconds afterwards.
- The service for sound is off. The job turns it on.
- Windows 10 lists a program that plays without its name.
- Another window that comes to the front gets up to three letters that were on their way. On Windows 11 it is none or one.
- A console of the service that runs the checks is open all the time. A press of the middle button there lets it scroll, and then it
  takes the front from the next window that opens. So a test presses only in a window of its own.
- Nobody has used the browser yet. So it first shows a window without a name for its first steps, and hides the one with the page
  until somebody has gone through them. In a second run, a page therefore never comes to the front there.

**What stopped 0.3.0,** and what to do instead:

| What happened | Why | Instead |
|---|---|---|
| The test of the player crashed | It took the first of an empty list | Use `get`, and say in words what is missing |
| The same test found no player | It looked for a name that Windows 10 does not give. Before that, we had wrongly said that no player works there | Ask the computer with a small script before naming a cause |
| A question took 2.4 seconds, and 2 were allowed | The limit was measured on a fast computer without other work | Ask several times, and one answer has to be in time. A question that hangs is still noticed |
| openctrl refused before the first letter, and the test did not know this refusal | Another window came up at a moment that had not been seen before | List every safe outcome, and count what matters: here, that no letter was typed |
| Three letters went to another window, and two were allowed | The limit came from 16 measurements | The owner decides about such a limit. The design, the notes and the benchmark page say the new number |

**Trying a few tests there.** The whole job takes 17 to 29 minutes, and a push to `main` costs about 1,400 credits. A small job
takes 5 minutes and about 200. Make a branch such as `try-player`, and only there put this job into `.circleci/config.yml`, with
a workflow that has nothing else:

```yaml
  only-some:
    executor: windows
    steps:
      - rust-and-earlier-work:
          of: check-windows
      - run:
          name: Turn on the sound service
          shell: powershell.exe -ExecutionPolicy Bypass
          command: Start-Service AudioEndpointBuilder, Audiosrv
      - run:
          name: Some tests, several times
          command: |
            for n in 1 2 3; do
              cargo test --locked -p openctrl-desktop --lib -- media:: --include-ignored --test-threads 1 --show-output
            done

workflows:
  some:
    jobs: [only-some]
```

Before you push it, `git diff --stat main` has to show this file and what you want to try, and nothing else. Then
`circleci run trigger --branch try-player`. Afterwards delete the branch: `git push origin --delete try-player`. If `circleci`
names a project without any runs, it needs `--project`, see [Releasing openctrl](../releasing.md#each-release).

**One test fails on a computer with two displays:** `whoever_has_one_display_hears_that_there_is_no_other` in `openctrl-ui`. It
counts the real ones, so that is not your change.

### Single ones

| Command | What it does |
|---|---|
| `cargo test -p openctrl-desktop keys:: -- --ignored` | Writes into the real key store, and cleans up |
| `cargo test -p openctrl-desktop --lib -- --ignored --nocapture what_the_microphone_hears` | Turns on the microphone. The system asks for the permission |
| `cargo test -p openctrl-desktop --lib -- --ignored --nocapture what_the_watcher_tells` | Prints what the watcher sees while you hold keys |
| `OPENCTRL_SHARED=/Volumes/Shared cargo test -p openctrl-desktop --lib -- --ignored --nocapture a_folder_on_another_computer` | Saves a file into this folder of another computer, reads it again and deletes it. Prints whether its disk promised to have written it down |
| `cargo test -p openctrl-ui pictures -- --ignored` | Draws the windows of openctrl into files, to look at them |
| `cargo test -p openctrl-drivers --lib -- --ignored --nocapture the_real` | **Uses a little of your plan:** asks the real Claude Code, Codex, Antigravity and OpenCode, whichever are here |
| `cargo test -p openctrl-core --release speed -- --ignored --nocapture` | Prints how fast masking is |

With `CI` set, two more tests press real keys and change the setting "open at login" of Windows. Do not set it on your own
computer.

### Speech

```sh
bash scripts/tool.sh speech
cargo test -p openctrl-speech --test packed the_packed_model_understands_a_clip -- --ignored --nocapture
```

The larger English model, which loads 463 MB into the folder that you name, and needs `SHERPA_ONNX_LIB_DIR` from above:

```sh
export OPENCTRL_SPEECH_FOLDER="$HOME/openctrl-speech-test"
cargo test -p openctrl-speech --features engine --test engine -- --ignored --nocapture
```

Nothing is played aloud: the voice of the system reads a sentence into a file.

## Acceptance tests

They are in [tests/acceptance](../../tests/acceptance/) and say what "done" means for a step of the plan. The rule:

1. A step begins with its acceptance tests, before any other code.
2. The owner of the project looks at them.
3. **After that nobody changes them** to make them pass. If one looks wrong, say so.

`.github/CODEOWNERS` asks for the owner's yes for this folder, and also for `scripts`, `docs/design`, `.github`, `.claude`,
`CLAUDE.md` and `REVIEW.md`.

There is one file, for step 1. It runs only on a Mac:

| Test | What has to be true |
|---|---|
| `idle_and_hidden_stays_within_the_limits` | At most 100 MB of memory and 1 % of a processor core while hidden. The goal is 60 MB and 0.5 % |
| `ready_to_type_within_100_ms` | 95 of 100 times, the bar takes typing within 100 ms of the key press. The goal is 50 ms |
| `typing_reaches_openctrl_and_not_the_app_in_front` | No letter lands in the app behind |
| `escape_gives_the_focus_back` | After Esc, the next letter goes to the app in front |
| `opens_over_a_full_screen_app` | That app does not have to leave full screen |

The later steps have no file there. What they do is tested in the crates.

## The benchmark

It measures from outside whether openctrl does what it was asked, and how long that takes. **0.1.0, 0.2.0 and 0.3.0 were
released without the full benchmark.** What was run, and what was not, is in [the results](../benchmarks/0.3.0.md).

```sh
cargo run -p openctrl-bench -- prove                              # are the checks any good? Needs no screen
cargo build --release -p openctrl --features benchmark            # a build that lets a program answer the questions
cargo run --release -p openctrl-bench -- run target/release/openctrl
```

- **`run` takes over the computer** and closes apps without saving. It wants an account of its own with the name `openctrl-bench`.
  How to set it up, and what every number means: [the benchmark](../benchmarks/README.md).
- **Never give a benchmark build to anybody.** In it, a program can say yes for a person. The scripts for packages refuse it.
- `scripts/check.sh` compiles the code of this build together with the tests, so it notices if something that it uses has changed.
  Whoever changes the feature itself also runs the two lines that CI runs:

```sh
cargo clippy --locked -p openctrl --features benchmark --all-targets -- -D warnings
cargo test --locked -p openctrl --features benchmark
```

The options: [Command line](../reference/command-line.md#openctrl-bench).

## Many requests at once

`asks` shows what openctrl makes of a whole list of requests, with the real safety rules and a pretend computer. Nothing on your
screen moves. Without an agent it says only what openctrl does without any AI:

```bash
cargo run -p openctrl-drivers --example asks -- computer.json requests.jsonl
cargo run -p openctrl-drivers --example asks -- computer.json requests.jsonl "Claude Code" haiku 4
```

The second line gives the rest to an agent on your computer and asks it at most four times for each request. That counts toward its
plan. `computer.json` holds the apps and what they show, `requests.jsonl` one request in each line. The comment at the top of
`crates/openctrl-drivers/examples/asks.rs` says how both are written. The pretend computer only says that it did something, so this
tells whether the steps are the right ones, not whether they work.

## One small question to a service for decisions

`decides` asks each source for which a variable holds a key. Two questions each, about a made-up window, for far less than a cent. It
never prints the key:

```bash
OPENROUTER_API_KEY=... cargo run -p openctrl-drivers --example decides
```

## Before you send a change

- `bash scripts/check.sh` passes.
- A new path that clicks, types, presses a key or opens an address goes through the safety rules and the stop check. A new way
  around them has a line in the tables. See [The safety rules](safety-rules.md).
- Whatever goes to an AI, a log or a file is masked, or holds nothing private.
- No names of other products, except where openctrl needs them, and no copied code, text or picture.
- No key, address or path of your computer, also not in test data. Use `example.com`.
- A finished feature changes its line in [the list of features](../design/feature-coverage.md) in the same commit.
- [REVIEW.md](../../REVIEW.md) says what is looked at.
