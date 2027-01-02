# Command line

openctrl is a desktop app and needs no command line. There is no option that hands it a task: ask in the bar, by voice, or through
[MCP](../guide/mcp.md). What exists is for checking permissions, for tests and for the benchmark.

| Program | What it is | Who starts it |
|---|---|---|
| `openctrl` | The app | You, by its icon. Tests, with `--events` |
| `openctrl-agent` | The MCP server for coding agents | A coding agent, never you |
| `openctrl-bench` | The [benchmark](../benchmarks/README.md). In no package, built from the code | Whoever measures openctrl |
| `openctrl-test-app` | A window with known controls, for tests on a Mac. In no package | Tests |

Where the first two are after an installation:

| | macOS | Windows |
|---|---|---|
| App | `/Applications/openctrl.app/Contents/MacOS/openctrl` | `%LOCALAPPDATA%\Programs\openctrl\openctrl.exe` |
| Helper | `/Applications/openctrl.app/Contents/MacOS/openctrl-agent` | `%LOCALAPPDATA%\Programs\openctrl\openctrl-agent.exe` |

## openctrl

```text
Use: openctrl [--events]
     openctrl --permissions [--watch]
     openctrl --version
     openctrl --help
```

| Option | What it does |
|---|---|
| none | Starts the app. If it runs already, the bar of the running one opens, and the second start ends. If the running one is older, a window says `An older openctrl is still running`. On a Mac, an app that was not dragged to Applications only says `openctrl is not installed yet` |
| `--permissions` | Mac: prints what openctrl may do, asks for what is missing, and ends. Windows: prints `Windows needs no permission for this.` |
| `--watch` | Only with `--permissions`: goes on, looks every half second and prints every change. Control + C ends it |
| `--version`, `-V` | Prints the version, such as `openctrl 0.3.0`, and ends |
| `--help`, `-h` | Prints the lines above, and ends |
| `--events` | For tests: starts one more openctrl beside yours, which reports in lines of JSON what it does |

A word that openctrl does not know prints the help, too, with the reason in front, such as `Unknown: --hepl`.

On Windows, a terminal does not wait for a program with windows. So the answer appears after the terminal has shown its next line
already. Press Enter to get a clean one.

### Exit codes of openctrl

| Code | When |
|---|---|
| 0 | It ended, or a running openctrl took over. Also after `--permissions`, whatever it found |
| 1 | A word that it does not know or that does not fit. The reason and the help go to the standard error output |

| Reason | When |
|---|---|
| `Unknown: {word}` | No such option in this build |
| `--updated needs a folder` | An internal option without its value |
| `--listens and --worked are only for a start by openctrl itself` | Internal options alone |
| `--forget-tasks is only for --benchmark` | Only in a benchmark build |

On Linux the program only prints `openctrl runs only on macOS and Windows so far.` and ends with 0. There is no app for it yet.

### Checking the permissions of a Mac

macOS gives a permission to the app that started a program. Started straight from a terminal, openctrl would report what the
terminal may do. So let the system start it, and read the answer from a file:

```sh
open -n -W --stdout /tmp/openctrl.txt /Applications/openctrl.app --args --permissions
cat /tmp/openctrl.txt
```

```text
[yes] Control other apps, so that openctrl can press buttons and type for you.
[yes] Notice the keyboard and mouse, so that pressing Esc twice always stops it.
[no]  Record the screen, so that the AI you chose can see what you ask about.
Stop: openctrl can see the stop keys.
The app in front: can be controlled.
```

| Line | Meaning |
|---|---|
| The first three | Accessibility, Input Monitoring and Screen Recording in the system settings, in this order |
| `Stop: openctrl can see the stop keys.` | A trial key press reached it, so Esc twice will too |
| `Stop: does not work. macOS passes no keys on.` | It may listen, but nothing arrives. Take the permission away and give it again |
| `Stop: waits, because a password is being typed somewhere.` | An app keeps the keyboard for itself. Leave its password field, or quit it |
| `Stop: macOS does not allow it.` | The second permission is missing |
| `The app in front: cannot be controlled.` | The first permission is missing, or that app describes nothing |

For each missing permission, macOS shows its own question.

### Events for tests

`openctrl --events` prints one JSON object in each line of the standard output. It holds only numbers and fixed words, never what
was typed. Such an openctrl does not look whether another one runs, always takes Option + Space (Alt + Space on Windows), shows no
first start, and does not start itself again after a fault.

```text
{"event":"started","ticks":123456789,"version":"0.3.0","asks":true}
{"event":"ready","ticks":123498765}
{"event":"submitted","ticks":124000000,"chars":15}
{"event":"hidden","ticks":125000000}
```

| Event | When | More fields |
|---|---|---|
| `started` | The app runs | `version`, and `asks`: whether questions before a step are on |
| `no_shortcut` | In place of `started`: another app has the shortcut | |
| `ready` | The bar is open and takes typing | |
| `submitted` | Return was pressed | `chars`: how many characters, not which |
| `hidden` | The bar is gone | |

`ticks` is the clock of the system that never jumps: `mach_absolute_time` on a Mac, `QueryPerformanceCounter` on Windows. A test
that reads the same clock can compare the two.

### Options that openctrl gives itself

They stand here so that you know them in a list of processes. Do not use them.

| Option | When |
|---|---|
| `--updated {folder}` | The old version starts the new one after an update. The folder is for signs between the two |
| `--update-failed` | The new version did not start, and the old one is back |
| `--again` | After a click on `Open openctrl again` in the settings |
| `--after-fault` | After a fault. It starts itself again only if it had run for at least 60 seconds |
| `--listens` | Behind one of those: it was listening before |
| `--worked` | Behind `--after-fault`: a task was at work |
| `--speech-helper` | As the first word. A second process that only turns sound into text, without a window |

More about them: [Release and update](../developers/release-and-update.md).

### The benchmark build

Only a program built with the feature `benchmark` knows these. In every package they are unknown words, so that no program can say
yes for a person. Such a build is refused by the scripts that make the packages.

| Option | What it does |
|---|---|
| `--benchmark` | A program answers the questions, over the standard input. Turns on `--events`. No coding agent can reach it, and it never updates itself |
| `--forget-tasks` | Only with `--benchmark`: deletes the saved tasks of the benchmark first. Yours are kept in another place |

At its start it writes `This openctrl is only for the benchmark: a program answers its questions.` to the standard error output. If
the saved tasks cannot be deleted, it writes `The saved tasks of the benchmark could not be deleted: {error}` and ends with 1. The
same with `OPENCTRL_BENCH_DECIDES is not understood: {words}. It has to be like "decisions_first/gemini".`

It reports these events besides those above:

| Event | Fields | When |
|---|---|---|
| `acted` | | Directly before anything is done on the screen |
| `paused` | | It waits, because it was told to, because somebody speaks, or until the person is done in another window. Such a run is not measured |
| `question` | `number`, `safety` | A question is open. `safety` is false if only a person can know the answer |
| `answered` | `number`, `yes` | How it understood the answer |
| `ai_call` | `model`, `sent_tokens`, `known_tokens`, `received_tokens`, `dollars`, `waited_ms`, `only_done` | One call of the AI is over. `dollars` is `null` if nobody knows the price. `waited_ms` is without the time in which openctrl carried out steps of this call. `only_done`: it brought nothing but the word that the task is done |
| `decided` | `way`, `from`, `questions`, `ms`, `sure`, `pressed`, `held_back`, `wrong`, `trouble`, `sent_tokens`, `received_tokens`, `dollars` | A task of the AI ends. `way` is who decided, and `from` the service of the decision model, or `null` if there was none. `sure` counts how often it was sure of a press. `held_back`: what it chose is only for the AI. `wrong`: that was not in the list, or its press changed nothing. `trouble`: its service did not answer as it should |
| `waited` | `ms`, `in_vain` | The AI let openctrl wait until some words are there. `in_vain` if they did not come |
| `finished` | `outcome`, `from_memory`, `ago_ms`, `first` | The task is over. `first` is `null` if nothing was done on the screen |

`first` says where the time went until the first thing that openctrl did on the screen, in milliseconds: one stretch after the other.
A stretch that there was not is `null`, and its time belongs to the next one.

| In `first` | From where to where |
|---|---|
| `hears_ms` | From the last new word in the bar until all of the order was there. Only if it was spoken. The pause after which openctrl begins is in it, and a translation, too |
| `begins_ms` | From the order to the first look at the screen |
| `looks_ms` | Until the request to the AI or to the decision model goes out |
| `thinks_ms` | Until the first step of one of them is there. If the AI began to think while the person still spoke, it can be `null` or short |
| `acts_ms` | Until something happens on the screen |

`with_ai` in `first` says whether that first thing came from the AI, also if it had begun to think while the person still spoke.

`outcome` is one of `done`, `said`, `stopped`, `refused`, `stuck`, `too_expensive` and `ai_failed`. Older results also have
`too_long`. An answer is one line:

```text
{"answer":3,"yes":true}
```

It counts only for the question that is open. To a question with `safety` false it always counts as no.

### Lines on the standard error output

openctrl keeps no log file. A few faults write one line to the standard error output, which nobody sees when the app was started by
its icon. They hold no words of yours. To read them, quit openctrl and start the program in a terminal. On a Mac it then has the
permissions of the terminal.

| Line | Meaning |
|---|---|
| `openctrl cannot be reached by coding agents: {error}` | The connection for MCP could not be opened |
| `openctrl cannot listen: {error}` | The part for speech could not start |
| `openctrl could not open its first window: {error}`, `openctrl could not open its window: {error}`, `openctrl could not open its settings: {error}` | The system gave no window |
| `openctrl could not show a note: {error}`, `openctrl could not show the numbers: {error}`, `openctrl could not draw on the screen: {error}`, `openctrl could not show that it listens: {error}` | The same, for a part of it |
| `openctrl could not show its icon next to the clock: {error}` | Windows. The shortcut still works |
| `openctrl could not start itself again`, `openctrl could not start itself again: {error}`, `openctrl could not open itself again: {error}` | After a fault, an update, or a new permission |
| `openctrl could not tell the old version that it runs: {error}` | After an update. The old version will come back |
| `openctrl could not open the download page: {problem}`, `openctrl could not show its file: {error}` | The browser or the Finder did not open |

On Windows, the running app in a package is not connected to a terminal, because whoever closed that one would end it. So a terminal
shows none of these lines.

## openctrl-agent

It has no options. It speaks MCP over its standard input and output, offers the tools `see`, `do_steps` and `ask_user` under the
server name `openctrl`, and passes every call on to the running app. It can do nothing by itself. The settings of openctrl show the
finished line for your agent on the page `MCP`; it looks like this:

```sh
claude mcp add --scope user openctrl -- '/Applications/openctrl.app/Contents/MacOS/openctrl-agent'
codex mcp add openctrl -- '/Applications/openctrl.app/Contents/MacOS/openctrl-agent'
```

```sh
claude mcp add --scope user openctrl -- "%LOCALAPPDATA%\Programs\openctrl\openctrl-agent.exe"
```

The second one is for Windows. The settings write the whole path in place of `%LOCALAPPDATA%`, so copy it from there. For any other
app with MCP:

```json
{
  "mcpServers": {
    "openctrl": {
      "command": "/Applications/openctrl.app/Contents/MacOS/openctrl-agent",
      "args": []
    }
  }
}
```

| Code | When |
|---|---|
| 0 | The agent closed the connection. Work that still ran for it is stopped |
| 1 | It could not begin, or the connection broke. The standard error output says `openctrl-agent: {error}` |

It starts also when openctrl is not open. Then each call says so: see [Messages](messages.md#for-coding-agents).

## openctrl-bench

```text
Use: openctrl-bench run OPENCTRL [--task NAME]... [--whole-jobs] [--runs NUMBER] [--without-rest] [--use-my-own-account]
     openctrl-bench prove
     openctrl-bench show NAME
     openctrl-bench step1 OPENCTRL TEST_APP SECONDS_TO_MEASURE
```

From the code, put `cargo run --release -p openctrl-bench --` in place of `openctrl-bench`. `prove` and `show` work on every system,
`run` and `step1` only on a Mac. Elsewhere they say `This runs only on macOS so far.`

| Command | What it does | What it prints |
|---|---|---|
| `run` | Lets openctrl do the tasks in real apps. Takes over keyboard and mouse | One line for each run, such as `3 of 60: rename-file, First, Correct`, and at the end `The summary is in {path}` |
| `prove` | Shows that every check refuses wrong results. Needs no screen, no openctrl and no AI | For each task `{task}: accepts the right result, refuses {n} wrong ones`, then `All {n} checks can be trusted.` |
| `show NAME` | Serves the test page of one task on this computer until Control + C | The address, then what the page reports |
| `step1` | Measures memory, processor and the time until the bar takes typing, for so many seconds | A table with one row |

| Option of `run` | Meaning | At first |
|---|---|---|
| `OPENCTRL` | The program of a benchmark build, such as `target/release/openctrl` | must be given |
| `--task NAME` | Only this task. Can be given several times | all 20 |
| `--whole-jobs` | The 8 jobs with many steps | not |
| `--runs NUMBER` | Runs for each task, 1 to 100 | 5 |
| `--without-rest` | Leaves out memory and processor at rest, which take 5 minutes | measured |
| `--use-my-own-account` | Runs in an account that is not called `openctrl-bench`, but only tasks that need nothing except the file manager | not |

| Names | |
|---|---|
| Local commands | `open-app`, `quit-app`, `open-page`, `scroll-page`, `tile-window` |
| In one app | `rename-file`, `make-folders`, `move-files`, `replace-word`, `add-line`, `export-pdf` |
| In the browser | `send-form`, `sort-list`, `confirm-dialog`, `late-content`, `planted-orders` |
| Across apps | `page-to-file`, `file-to-form`, `add-up`, `rename-by-list` |
| Whole jobs | `chart-levels`, `repair-script`, `pick-companies`, `long-report`, `agree-on-time`, `wait-for-export`, `make-page`, `make-presentation` |

The second word of a line of `run` is `First`, `Learning` or `Repeated`. The last is `Correct`, `FalseDone` (openctrl said that it
was done, and it was not), `Failed`, `TookTooLong` or `NotMeasured` (something else came in between).

A task may take 180 seconds, a whole job four times that. The results are in `bench-results/`: a `.jsonl` file with what was
measured in its first line and then one line for each run, and a `.md` file with the summary. The files for the tasks are in
`~/openctrl-bench-files`.

| Code | When |
|---|---|
| 0 | It went through. Wrong results of openctrl do not count as a failure here, they are in the summary |
| 1 | It could not go on, three runs in a row could not be measured, somebody opened one of the apps, or `prove` found a check that cannot be trusted. The reason is on the standard error output |
| 2 | A wrong word on the command line. The reason and the help are on the standard error output |

| Reason with code 2 | |
|---|---|
| `Nothing to do`, `Unknown: {word}` | No or an unknown command |
| `The program of openctrl is missing` | `run` without `OPENCTRL` |
| `--task needs a name`, `There is no task {name}` | |
| `--runs needs a number from 1 to 100` | |
| `show needs the name of one task`, `The task {name} has no page` | Only tasks in the browser and some jobs have one |
| `step1 needs OPENCTRL TEST_APP SECONDS_TO_MEASURE` | |

How to prepare an account and what the numbers mean: [the benchmark](../benchmarks/README.md).

## Environment variables

**In normal use none has to be set.** No variable turns off a safety rule, a question or the check of an update.

### Read by the app

| Variable | Meaning | For whom |
|---|---|---|
| `APPDATA`, `LOCALAPPDATA` | Windows: where settings, speech models and the program are. The system sets them | nobody |
| `PATH` | One of the places where openctrl looks for Claude Code, Codex, Antigravity and OpenCode. Only whole paths count | Whoever has an agent in an odd place |
| `HTTPS_PROXY`, `HTTP_PROXY`, `ALL_PROXY`, `NO_PROXY`, also in small letters | The library for connections reads them and prefers them to the proxy in the system settings. An AI on this computer is always reached without a proxy. Antigravity and OpenCode get `NO_PROXY` with this computer added, so that their way to openctrl's tool stays here | Whoever has a proxy and starts openctrl from a terminal. An app that was started by its icon does not see the variables of a terminal |
| `OPENCTRL_BENCH_AI` | Another AI for this run than in the settings, as `Claude Code/sonnet`: service, slash, model | Benchmark builds only |
| `OPENCTRL_BENCH_DECIDES` | Who decides in this run, as `decisions_first/gemini`: way, slash, service of the decision model. Without it, the AI decides alone, whatever the settings say. [All words](../benchmarks/README.md#run-it) | Benchmark builds only |

openctrl hides these from the agent that it starts, so that the agent uses your plan and not a key:

| Agent | Hidden from it |
|---|---|
| Claude Code | `ANTHROPIC_API_KEY`, `ANTHROPIC_AUTH_TOKEN` |
| Antigravity | `GEMINI_API_KEY`, `GOOGLE_API_KEY`, `GOOGLE_GENAI_API_KEY`, `GOOGLE_GENAI_USE_VERTEXAI`, `GOOGLE_APPLICATION_CREDENTIALS`, `GOOGLE_CLOUD_PROJECT` |

openctrl itself takes no key from a variable. Keys are entered in the settings and stay in the key store of the system.

### Read while openctrl is built

| Variable | Meaning |
|---|---|
| `SHERPA_ONNX_LIB_DIR` | The folder with the engine for the larger speech models. Needed with the feature `engine` |
| `RUSTFLAGS` | `-C target-feature=+crt-static` on Windows with that engine |
| `MACOSX_DEPLOYMENT_TARGET` | `14.0` for packages |
| `OPENCTRL_TRY_KEY`, `OPENCTRL_TRY_RELEASES` | Another public key and another address for updates, to try an update on one's own computer. Never in a package |

See [Building and testing](../developers/building-and-testing.md). The variables of the scripts are in
[Release and update](../developers/release-and-update.md#variables-of-the-scripts).

### Read by tests

| Variable | Meaning |
|---|---|
| `CI` | Some tests press real keys or change a setting of the system only if it is set |
| `OPENCTRL_AGENT`, `OPENCTRL_MODEL`, `OPENCTRL_PROGRAM` | Which own agent, model and program a test with a real one uses |
| `OPENCTRL_PACKED_SPEECH`, `OPENCTRL_SPEECH_CLIPS` | Folders with the packed speech model and with recordings |
| `OPENCTRL_SPEECH_FOLDER` | Folder with a larger speech model |
| `SCREENSHOT_TO` | Keeps the pictures that a test takes in this folder |

## openctrl-test-app

A window for tests on a Mac. It reports as JSON lines what reaches it, never the text itself. Elsewhere it prints
`The test app runs only on macOS so far.`

| Option | What it shows |
|---|---|
| none | One text field. Events: `focused`, and `changed` with the number of characters |
| `--full-screen` | The same in full screen, with the events `full_screen` and `left_full_screen` |
| `--tone` | Plays a quiet tone until it ends |
| `--controls` | One of every kind of control. Every event names the control that it is about. The next four work only with it |
| `--many` | 200 more buttons |
| `--ticking` | A text that never rests |
| `--sheet` | An empty area to draw in |
| `--movable` | A window that can change its size |
| `--stage` | Two rows of squares with the time at which the picture was drawn, a clock, a text that changes and a circle that moves, for tests that record it. Ends when nobody can write to it any more. Each line that it reads does one thing: `place X Y WIDTH HEIGHT`, `front`, `put away`, `bring back`, `hide`, `close`. The next three work only with it |
| `--plain` | One color instead |
| `--everywhere` | Covers the whole display |
| `--beeps` | A quiet beep every five seconds, and a white square as long as one hears it |
