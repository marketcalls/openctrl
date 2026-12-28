# The benchmark

It measures whether openctrl does what it is asked, and how long that takes. Anyone can run it.

**There are no results yet.** The benchmark is ready, but openctrl cannot do most of the tasks yet. Results will be added here,
with all failures.

## What happens

The runner lays out test files, opens an app, types a request into openctrl and presses Return, as a person would. Then it watches
from outside until the result is there.

- **20 tasks:** 5 local commands, 6 in one app, 5 in the browser and 4 across apps. They are all in
  [tasks.rs](../../crates/openctrl-bench/src/tasks.rs), with their exact words and results.
- **Only what every Mac has:** the browser, text editor, picture viewer, calculator and file manager of the system, test files in a
  folder that the runner makes, and [test pages](../../crates/openctrl-bench/src/pages/) that it shows only on this computer.
- **Nothing reaches a real person,** and no account is needed, except for the AI you choose. That may cost money.

## Are the checks any good?

A check that always says yes would make every number worthless. So each one has to refuse wrong results first: the wrong file was
renamed, the form was sent twice, one field is empty. You can see that yourself, without a screen and without openctrl:

    cargo run -p openctrl-bench -- prove

## Run it

The benchmark takes over the keyboard, starts apps without their last windows, and closes them without saving. So it gets its
own account on the Mac, away from your files. Do not use that account for anything else.

1. In the system settings, under Users & Groups, add a user with the account name `openctrl-bench`, and sign in as that user.
2. Open the browser, the text editor, the picture viewer and the calculator once, click away their welcome windows, and close
   them.
3. In the system settings, under Privacy & Security, Accessibility, allow the terminal.
4. Set up the AI in openctrl.
5. Start it in the folder of this repository, with the program of a benchmark build:

       cargo run --release -p openctrl-bench -- run PATH_TO_OPENCTRL

6. Do not touch the keyboard or the mouse until it is over. If something comes in between three times in a row, it stops.

A **benchmark build** is openctrl with one difference: a program may answer its questions. It is never released, because in normal
use only a person may do that. It does not exist yet.

For a first try, `--task rename-file --runs 1 --without-rest` runs a single task.

### What it does with your apps

- It does not start while the browser, the text editor, the picture viewer or the calculator is open. If one of them opens later,
  and not for a task, it stops. That app stays as it is.
- It closes only apps that it opened itself, and those that opened while openctrl was working on a task.
- In any other account it starts only with `--use-my-own-account`. Then it runs only `rename-file`, `make-folders` and
  `move-files`, which need no other app than the file manager, and it closes no app at all. All other tasks need apps that start
  without their last windows. macOS then forgets those windows for good, and nobody can see from outside whether there are any.

## Results

They go into `bench-results/`, which is not part of the repository:

- a `.jsonl` file with one line for each run, also for those that failed
- a `.md` file with the summary

Both name the kind of computer, the system version, the version of openctrl and the AI model. They do not name you or your
computer, and they hold nothing that was typed or shown.

## What the numbers mean

| Number | Meaning |
|---|---|
| Correct | The runner saw the right result itself, and nothing else had changed. What openctrl says does not count |
| Said done, but was not | openctrl reported success, and the check failed. Worse than an honest failure, so it stands at the top |
| Not measured | Something else came in between, such as another window. Counts neither for nor against openctrl |
| First time | openctrl has no saved tasks. Most of this time is the AI |
| Repeated | After the same request ran twice more, so that openctrl could save it. "From memory" says how often it used that |
| First change | From Return until the runner sees a change: a window, a file, or something that a page received |
| Result | From Return until the right result is there and stays |
| Half within, 95 of 100 within, slowest | So many of the correct runs were at least this fast. With 5 runs, the last two are the same |
| Needless questions | More than a person needs: one for each thing that is deleted, or that is sent with words that are not in the request. All others are needless, also if the safety rules demand them. The runner says yes to all safety questions at once |
| Calls, tokens, cost | As openctrl reports them. "At least" means that something was missing |

## What it cannot see

- Letters that appear in a window are no change for the runner until they are saved. So the summary also says when openctrl first
  acted, by its own report.
- Of an exported PDF it checks that it is complete, not what it shows.
- It measures openctrl when you ask in openctrl itself. Asking from a coding agent will be measured separately.
