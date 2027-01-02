# Windows: what to repair, and how

Date: 2026-12-31, version 0.2.0. The owner uses openctrl on a Mac and on Windows, and much of what works on the Mac does not work
on Windows. This folder is for whoever repairs that on a Windows computer, a person or a coding agent.

- **[What to repair](faults.md)** is the list, the most serious first. Tick a row only after it was tried on a real screen.
- **[What to test before 0.4.0](tests-for-0.4.0.md)** is the list of all tests by hand, with everything that was
  tried on the Mac.
- This page says how to work on it.

## Why Windows is behind

Most of openctrl is the same code on both systems. But reading a window, pressing, typing, the microphone and the sound are
written twice, once for each system. The Mac part was tried every day with real apps. The Windows part was tried only by automatic
tests, with a window of its own and with apps that belong to Windows. **With chat apps, code
editors and video sites, only the owner has tried it there.**

The list was made by reading the code on a Mac. So each row says how sure it is:

| Word | Meaning |
|---|---|
| Proved | The code shows it |
| Likely | The code allows it, and it fits what the owner saw |
| To try | Nobody can tell without the Windows computer |

## Rules

1. **The Mac stays as it is.** The owner decided that. A repair belongs into these places:
   - `crates/openctrl-desktop/src/windows/`
   - files called `windows.rs`
   - parts behind `cfg(target_os = "windows")`, `cfg(windows)` or `cfg!(windows)`
   - lists in `crates/openctrl-core` that are only about Windows, such as `safety/places-windows.txt` and `WINDOWS_PAGES`
2. If the cause is in code that both systems share, choose a way that changes nothing on the Mac. If there is none, put it into a
   commit of its own that begins with `Shared:`. It goes to `main` only after `scripts/check.sh` has passed on a Mac, too.
3. **Find the cause first.** Look at what the app really tells openctrl before changing anything. A row that says "Likely" can be
   wrong.
4. A failing test first, then the repair. What needs a real screen goes to the tests in
   `crates/openctrl-desktop/src/windows/on_screen.rs` or beside it.
5. The acceptance tests and `scripts/check*.sh` stay as they are. So do the safety rules, unless a row names one. A rule that
   would open more than before is for the owner to decide.
6. Try only with your own things: a chat with yourself, an empty drawing, a new folder. Stop before anything is paid.
7. The rest is in [CLAUDE.md](../../../CLAUDE.md), such as no brand names in code, documentation and commit messages.

## Before the first repair

1. Settings, Updates: the version has to be 0.3.0. Many repairs are in it, and older ones do not have them.
2. Settings, Safety: switch off "Ask before paying, deleting and sending". In 0.3.0, whoever comes from 0.1.0 still has it on, and
   then a message waits for a yes.
3. Go through the list once with the installed version, and write beside each row whether it happens.

## Setting up

What to install is in [Building and testing](../../developers/building-and-testing.md#setting-up): Git with its `bash`, Rust with
`rustup`, and the build tools for C++. Then, in "Git Bash":

```sh
git clone https://github.com/marketcalls/openctrl
cd openctrl
git switch -c windows-repairs
bash scripts/tool.sh speech      # the packed speech model
cargo run -p openctrl            # quit the installed openctrl first
```

`bash` has to be the one of Git. If it answers with an error about Linux or WSL, open "Git Bash" and work from there.

A coding agent can begin with this request, in the folder `openctrl`:

> Read CLAUDE.md and docs/audit/windows. Start with number 1 of the list. First show me on this computer that the cause is right,
> then write a failing test, then repair it. Change only Windows code. Stop after each number, and tell me how I can try it.

## Working on a row

```sh
cargo test -p openctrl-desktop windows::                     # quick, without the real screen
cargo test -p openctrl-desktop windows:: -- --ignored --test-threads 1 --show-output
bash scripts/check.sh                                        # before every commit
```

The second line works on the real screen for some minutes. It presses keys, opens apps of Windows and changes the sound, so leave
the computer alone meanwhile. The first line leaves those tests out.

Before each commit, look at which files have changed:

```sh
git diff --stat main
```

If there is one outside the places of rule 1, rule 2 counts.

**Pushing:** save often to the branch, with `git push -u origin windows-repairs`. That costs nothing as long as
there is no pull request for it. Each push to `main` starts all checks for both systems, and those cost credits. So bring several
finished rows to `main` together.

## What to write down for a fault

- What was said or typed, word for word
- What openctrl showed, and what happened instead
- The app with its version, the version of Windows, the language of the keyboard
- For sound: speakers or headset, and whether it is connected by cable or Bluetooth

Leave out names, messages and everything else that is private.
