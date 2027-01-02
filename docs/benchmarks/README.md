# The benchmark

It measures whether openctrl does what it is asked, and how long that takes. Anyone can run it.

**There is no full result yet.** 0.1.0, 0.2.0 and 0.3.0 came out without it. What was run so far is 3 of the 20 tasks, with
[0.1.0](0.1.0.md), 1,000 everyday requests on a pretend computer, before [0.2.0](0.2.0.md), and single repairs for Windows, before
[0.3.0](0.3.0.md). The full results will be added here, with all failures.

## What happens

The runner lays out test files, opens an app, types a request into openctrl and presses Return, as a person would. Then it watches
from outside until the result is there.

- **20 tasks:** 5 local commands, 6 in one app, 5 in the browser and 4 across apps. They are all in
  [tasks.rs](../../crates/openctrl-bench/src/tasks.rs), with their exact words and results.
- **8 whole jobs** as a second list, with `--whole-jobs`: work with many steps, some waiting, and a mind for what was meant. Two
  lines at the right prices of a chart, a script repaired until its test shows no error, the right five of 36 companies, two numbers
  from the middle of a long report, a time agreed on in a chat, an export waited for, a small page written and opened, and a
  presentation with eight slides and a table. They are in [jobs.rs](../../crates/openctrl-bench/src/jobs.rs).
- **Only what every Mac has:** the browser, text editor, picture viewer, calculator and file manager of the system, test files in a
  folder that the runner makes, and [test pages](../../crates/openctrl-bench/src/pages/) that it shows only on this computer.
- **Nothing reaches a real person,** and no account is needed, except for the AI you choose. That may cost money.

## Are the checks any good?

A check that always says yes would make every number worthless. So each one has to refuse wrong results first: the wrong file was
renamed, the form was sent twice, one field is empty. You can see that yourself, without a screen and without openctrl:

    cargo run -p openctrl-bench -- prove

To try the page of a task yourself, open the address that this prints. It also says what the page tells the runner:

    cargo run -p openctrl-bench -- show agree-on-time

## Run it

The benchmark takes over the keyboard, starts apps without their last windows, and closes them without saving. So it gets its
own account on the Mac, away from your files. Do not use that account for anything else.

1. In the system settings, under Users & Groups, add a user with the account name `openctrl-bench`, and sign in as that user.
2. Open the browser, the text editor, the picture viewer and the calculator once, click away their welcome windows, and close
   them.
3. Make a [benchmark build](#the-benchmark-build) in the folder of this repository:

       cargo build --release -p openctrl --features benchmark

4. In the system settings, under Privacy & Security, allow the terminal in Accessibility, Input Monitoring and Screen Recording.
   This shows whether something is missing:

       target/release/openctrl --permissions

5. Set up the AI: start `target/release/openctrl` once without anything behind it, choose the AI in its settings, and quit it. Use
   this same program, because the key store may not give the key to another one. openctrl asks before it sends, deletes or pays.
   To measure it without these questions, turn them off there under Safety. The summary says which of the two it was.
6. Start the benchmark:

       cargo run --release -p openctrl-bench -- run target/release/openctrl

7. Do not touch the keyboard or the mouse until it is over. If something comes in between three times in a row, it stops.

For a first try, `--task rename-file --runs 1 --without-rest` runs a single task. If openctrl is already running in this account,
quit it first, because only one program can have the shortcut. The benchmark always uses Option + Space, whatever the settings say.

To measure another AI than the one in the settings, name its service and its model in front of the command. That changes no setting:

    OPENCTRL_BENCH_AI="Claude Code/sonnet" cargo run --release -p openctrl-bench -- run target/release/openctrl

Without a word about it, the AI decides alone, whatever the settings say, so that two results can be compared. To measure another way
of deciding, name it and, after a slash, where the decision model is asked. Its key has to be in the settings already:

    OPENCTRL_BENCH_DECIDES="decisions_first/gemini" cargo run --release -p openctrl-bench -- run target/release/openctrl

| Way | In the settings |
|---|---|
| `ai_only` | AI only |
| `ai_only_as_before` | AI only, as before |
| `decisions_first` | Decisions first |
| `together` | AI and decisions together |
| `sort_first` | Sort first |

The services are `gemini`, `openai`, `gemini_over_openrouter`, `openai_over_openrouter` and `jev_over_openrouter`. Without one, it is
the first that there is a key for. openctrl does not start with a word that it does not know. The summary says under "Who decides"
what it was, also if there was no decision model although you wanted one.

### The whole jobs

    cargo run --release -p openctrl-bench -- run target/release/openctrl --whole-jobs --runs 3

- Each job runs only for the first time, because no such job comes twice. It may take 12 minutes, four times as long as a task.
- Turn off the questions of openctrl for them. With them, it would ask before every message in the chat.
- `make-page` lets openctrl write into `~/openctrl-projects/clicker`. The runner deletes that folder after the run. If there is one
  already, it leaves it alone, and the job is not measured.
- `make-presentation` lets openctrl write `Rain barrels.pptx` into Documents. The runner deletes that file after the run. If there is
  one already, it leaves it alone, and the job is not measured. Make one presentation with openctrl before, and type `ls ~/Documents`
  in the terminal, because macOS asks once for each of the two whether it may use that folder.
- If a presentation app opens that file, the app stays open at the end. While it shows the file, the next one gets another name, and
  the runner does not find it. So run this job with `--runs 1`, and quit that app afterwards.
- They say nothing about real charts, chats and video editors, which look different. For those there is only trying it by hand.

### The benchmark build

It is openctrl with one difference: when it is started with `--benchmark`, a program may answer its questions. The safety rules
are the same, and they ask as the settings say. **Do not use it for anything else, and do not pass it on.** In normal use only a
person may answer. So no package is built like this, and every other build refuses the word `--benchmark`.

- It says in short lines what it does: that it acted, that it asked, what a call to the AI cost, how the task ended. They hold no
  words of yours, and nothing from the screen.
- A program can answer only the question that is open at that moment, and only those of the safety rules with yes. To all others,
  such as what the AI wants to know, its answer counts as no.
- It keeps its saved tasks apart from yours. The settings are the same, so the daily limit for costs also holds for the benchmark.
- Some AI services send the last costs after the reply. It waits for them for up to 2.5 seconds after a task. That is in none of
  the measured times.
- While the benchmark runs, coding agents cannot reach it, and it does not update itself.
- It has no engine for the large speech models, and it brings no model along. So its size is that of openctrl without them. To
  measure with that engine, build with `--features benchmark,engine`. [Cargo.toml](../../crates/openctrl-speech/Cargo.toml) of that part says which files this needs.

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
| Waited for the AI | By the clock of openctrl, without the time in which it carried out steps of the same reply |
| Calls that brought only "done" | The AI was asked once more only to say that the task is done |
| Waits for words, in vain | The AI let openctrl wait until some words are there. In vain means that they never came, and then all of that time is lost |
| Quick decisions | How often a decision model was asked, how long each question took, how often it was sure, and how often that became a press. Held back: what it chose is only for the AI. Wrong: what it chose was not in the list, or its press changed nothing. Its cost is in "Cost", and not in the number of AI calls |
| Until the first step | One stretch after the other, by the clock of openctrl: until it looks at the screen, until the request goes out, until the first step of the AI or of the decision model is there, and until something happens on the screen. Each number is the middle one, so they do not add up exactly. Orders whose first step needed no AI stand in a column of their own, with the whole time |

## What it cannot see

- Letters that appear in a window are no change for the runner until they are saved. So the summary also says when openctrl first
  acted, by its own report.
- **Where the time goes** is what openctrl says about itself. Nobody has measured the app with these numbers yet.
- openctrl does not know whether its first step was the right one. So the stretches count only runs with the right result.
- The runner types. How long it takes from the last spoken word to the order, openctrl tells only if somebody speaks to the benchmark
  build. Even then it knows the moment in which the last word was recognized, and not the one in which the sound ended.
- **The runner works only on a Mac.** On Windows, the benchmark build tells the same events, and the tests check them there, too.
  But nothing lays out the tasks and looks at the results there.
- Of an exported PDF it checks that it is complete, not what it shows.
- Of a presentation it reads the file: how many slides there are, that none is empty, and the table. It does not see whether the
  presentation app shows it, and it cannot tell whether the slides are good.
- It measures openctrl when you ask in openctrl itself. Asking from a coding agent will be measured separately.
