# Speed

**The short answer.** Most of the time of a task goes into waiting for the AI. So openctrl asks it as rarely as it can, lets one
reply carry many steps, runs each step as soon as it has arrived, and does without the AI whenever the words are clear. It begins
to work while the person still speaks. It waits for signals, not for fixed times. Correct comes before fast: nothing on this page
skips a rule, a check of the focus or the masking.

This page describes the code of version 0.3.0. **How fast it really is has not been measured in full yet.** What exists stands in
[the benchmark of 0.3.0](../benchmarks/0.3.0.md). The numbers below are limits and pauses from the code, no measurements.

## Where the time goes

| Part | What happens | What keeps it short | In the code |
|---|---|---|---|
| The end of a sentence | openctrl waits until the person is done | The pause depends on what was said | `early.rs`, `sentence.rs` |
| The words | A small model on the computer recognizes them | It works while the person speaks | `openctrl-speech` |
| Understanding | Is it a command that needs no AI? | No network, no model | `command.rs`, `local.rs`, `touch.rs` |
| The look | The controls of the window are read | Many values per question, and limits | `mac/read.rs`, `windows/desk.rs` |
| The line | A connection to the AI service | It is opened before it is needed, and kept | `network.rs`, `engine.rs` |
| Thinking | The AI reads and thinks | It thinks little unless the task is hard. Text is cached | `thought.rs`, `talk.rs` |
| Writing | The AI writes its steps | Each step runs while the next one is still being written | `list.rs`, `run.rs` |
| The input | A click or keys | Exact checks instead of pauses | `mac/act.rs`, `windows/act.rs` |
| The app | It reacts | openctrl listens for changes | `seen/quiet.rs`, `seen/shown.rs` |
| One more round | The AI sees what came of it | Only where it is needed | `run.rs` |

## No AI at all

| Way | When | More |
|---|---|---|
| Local commands | The words name an app, a site, a control, a key or a dial | [commands.md](../reference/commands.md) |
| Everyday words for them | The whole sentence, also with its reason, is a way to say one of them, in English or a language of India | `everyday.rs`, [Everyday words](../reference/commands.md#everyday-words) |
| Sums | The whole sentence is a plain sum, and nothing else fits it | `sum.rs`, [Sums](../reference/commands.md#sums) |
| Saved tasks | The very same words worked twice in the same way | Below, and [saved-tasks.md](../guide/saved-tasks.md) |

All of them go through the same safety rules as everything else. In doubt the AI gets the sentence: a wrong guess costs more than
the seconds that it saves. For each way to say something, the tests hold a sentence that looks alike and must not count.

## One call, many steps

The only tool that the AI gets is `do_steps`, and its only argument is a list. The rules for the AI say it plainly: "Every reply
costs time. Send all the steps that you are sure of in one reply. End it where you have to see what comes next."

```json
{"steps":[
  {"do":"press","control":12,"n":1},
  {"do":"type","control":14,"text":"Lunch with Sam","n":2},
  {"do":"key","control":14,"keys":"return","n":3},
  {"do":"done","text":"It is in your calendar.","n":4}
]}
```

These are four steps and one request. Two more sentences of the rules, in `task/rules.rs`, keep the AI from losing time:

- **It need not wait.** openctrl waits by itself after each step until the window is quiet. So `wait_for` is only for something that
  an app loads late, with few seconds and with words that are certain to be there. Words that never come cost all the seconds. After
  a link or a search, the AI waits for something that only the new page has.
- **"Done" comes with the last step,** in the same reply. openctrl checks that step and asks again if it did nothing, or if it opened a
  page or a window that the AI has not seen. That second look is not taken where the request ends with opening something, as in "open
  the settings", or where the press is the order itself. What counts as another page is in `task/step/unseen.rs`, what a page still
  wants in `task/step/unseen/wants.rs`, and what ends with opening in `task/step/opening.rs`.

On a pretend computer, orders with several steps ended about 12 to 15 percent sooner with them. That is no measurement of the app,
and it is not known yet what they bring there. Coding agents over MCP have their own text, without these sentences.

Whoever wants it as in version 0.3 sets `decides` to `"ai_only_as_before"` in the [settings file](../reference/settings-file.md#how-openctrl-decides).
Then the two sentences are missing. Whoever changes a sentence in `RULES` that stands in `SAVE_TIME` or `WORDED_ANEW`, changes it
there as well. The tests in `task/rules.rs` fail otherwise.

Some steps exist because they save a request:

| Step | What it saves |
|---|---|
| `wait_for` | A request that only asks whether something is there by now |
| `also` | A reply for each one of several chosen things |
| `set_value`, `replace_text` | A click, a key to select, and the typing |
| `watch` | Looking again and again while something long runs. It waits up to 30 minutes without a request |
| `read_text`, `read_on` | Scrolling through a page with one request for each part |
| `write_file` | Typing a program into an editor |
| `done` | A last request that only says that it is over |

All steps are in [../reference/steps.md](../reference/steps.md). A coding agent has the same list and should use it the same way.

A reply ends early if a step fails. Then the AI gets a new look and plans again. Nothing after the failed step runs.

## Steps run while the AI still writes

1. The reply arrives in pieces. `List::add` in `openctrl-drivers/src/list.rs` reads them letter by letter.
2. As soon as the closing bracket of a step is there, `steps::read` turns it into a `Step`.
3. The function `each` of `Ai::ask` hands it to the task loop, which carries it out.
4. In the meantime the rest of the reply arrives.
5. If the loop has enough, such as after a failed step, it answers `ControlFlow::Break`, and the connection reads on for at most 2
   s to learn what the reply cost.

So the first click does not wait for the last word. The test `a_step_is_there_while_the_next_one_is_still_being_written` holds
that.

Two things follow from it:

- A step that breaks off in the middle is never carried out. Every step carries its own number `n` as its last part.
- If the line breaks after a step has run, the request is not sent again. The loop looks at the screen and asks anew.

## A decision model for presses

With a key for one, a decision model picks a press from the list, in a fraction of the time that the AI takes for a request. It writes
nothing and plans nothing, so it is asked only for what looks like presses. The three ways in which it takes part, and when it is not
asked, stand in [how-it-works.md](how-it-works.md#with-a-decision-model).

It can also cost time. A question that is of no use makes the order longer by as much as the answer takes, and a service that hangs by
1.1 seconds. So "Decisions first" stops asking after two answers in a row that were of no use, and earlier if they and one more would
take longer than a second together. Every way stops after the first trouble. After an answer that did not come, after three slow
or odd ones in a row, or if the key is refused, the service is left alone for a while.

Nobody is asked where no press could be made: in a window that is not in English, because the rules cannot read its names, and where
nothing in the list may be pressed. To know the language, openctrl looks up one control of each new page as a press would
(`looks_one_up`).

"AI and decisions together" loses no time, but both are paid. The AI is stopped only for a press that nothing can hold back any more.

## Beginning while the person still speaks

Nothing of this presses, types or sends anything.

### Opening early

In "open the browser and look for a flat in Pune", the first part is certain long before the end. `early::opens_first` finds the
apps and addresses at the start of a sentence, but only if something else already stands behind them, after one of these: `and`,
`then`, `also`, `और`, `फिर`, `तो`, a comma or a point, or the beginnings `go to`, `search for`, `look for` and `look up`. Those
open at once. To open one too many does no harm.

### Thinking early

When the person rests for a moment, openctrl already sends the request, and keeps the steps back. The parts:

| Part | What it does |
|---|---|
| `rests` in `voice.rs` | True after 250 ms of quiet, if 150 ms of sound went by without a new word |
| `is_worth_a_try` in `early.rs` | At least 3 words, not cut off in the middle, no short command, nothing that works without an AI |
| `Draft` in `draft.rs` | Runs the task up to its first request, on a desktop that can only look (`OnlyLooks`) |
| `Aside` in `draft.rs` | Holds back every step of the reply. It asks once, and never with a picture |
| `is_as_good` in `early.rs` | When the sentence is over: are the words, the rules and the screen still the same? Only a translation may be new |
| `Ahead` in `draft.rs` | The AI of the real task. It goes on with the early reply, or asks anew |

A small change on the screen does not spoil it. A clock or a counter may differ, at most in one line of eight, or in two of a
short list. A step that names such a control is dropped, and the AI is asked again (`Moved::touches`).

**In every language.** With a cloud service for speech, the translation into English comes only with the end of the sentence. The AI
begins without it, from the person's own words. If they are the same at the end, and the translation is all that is new, its reply
counts. Three things keep that safe:

- No step runs before the sentence is over, and each one is judged in the real task, which knows the translation. So "do not delete
  this" holds back an early "delete", also if openctrl only understands the translation.
- A command that needs no AI comes first. Often only the translation tells that it is one. Then the early reply is ended
  (`Early::ends_for`).
- All later requests of the task have the translation in them. Only an agent of the person, which keeps the whole talk by itself,
  goes on without it. It has understood the words already.

**What it costs.** An early request that turns out to be wrong is thrown away, but the service still wants its money. So there are
at most 2 for each sentence (`MOST_DRAFTS`), and both count towards the daily limit.

**With a decision model** (`draft/decided.rs`), the same early look asks that one, at the same rest and with the same limit of two
tries. If it is sure, its press waits until the sentence is over. If it is not, the AI begins at once, still early. With "AI and
decisions together", both begin early. At the end, `Known` gives the task the early answer if the words, the list and what was done are
the same, and waits for an answer that is on its way. Otherwise it asks again. The press itself is found and judged only then. The
early question is paid once: by the task that has its answer, or by the early look, also if it came to nothing.

**When it does not happen:** while a task runs, while a dictated text may go on, after "no" when the last wish is being corrected,
if the words are a command that needs no AI, and if the request needs a picture. In a language that puts no spaces between words,
such as Japanese, a sentence counts as one word and nothing begins early.

### When is a sentence over?

Too soon cuts people off, too late feels slow. `early::pause_after` decides by what was said:

| What was said | Pause | Name |
|---|---|---|
| It ends with a word like "and" or "to" | 2 s | `BREATH` |
| The voice sounds as if it goes on | 1.5 s | `THINKS` |
| A press, a text to type, a few words, or something that is final | 900 ms | `CAREFUL` |
| A wish of at least 4 words for the AI, or a command that only zooms | 600 ms | `LONG` |
| Volume, brightness, music, scrolling, windows, a site, a screenshot, "show numbers", "show grid" | 450 ms | `WHOLE` |

`BREATH` and `WHOLE` come first, whatever the voice sounds like. Otherwise the voice counts: if it sounds finished and nothing of
the sentence can do harm, `LONG` becomes `WHOLE`, and `CAREFUL` becomes `LONG`, but never for a press or a text to type. Only the
small speech models can tell how a voice sounds, see [Speaking](../guide/speaking.md). Whoever says more after the pause is heard
as well: the running task gets it. While the person holds the key, only the key ends the sentence.

## Saved tasks

A task that worked twice in the same way runs again without the AI. The code is in `openctrl-core/src/learned/`.

| Question | Answer |
|---|---|
| When is it saved? | After the second good run, if both ways agree and nothing in it can change from day to day |
| When does it run? | Only for exactly the same words. Spaces around them do not count |
| What must the words be? | An order such as "rename", no question, and no word that points at something or at a day |
| What is never saved? | Points in a picture, drawings, reading, replaced or selected text, places of windows, pictures of a window, ending an app by force. More than 30 steps |
| How does it find things? | By name, role and place, like a person would describe them. Never by the number |
| What if it does not fit? | The AI takes over from there, and hears what was done already |
| How long does it try? | At most 4 s and 40 looks for each step. Before the first step it does not wait at all |
| What makes it forget? | Stop, a no, a correction, or a way that does not fit any more |
| How many? | 100 that are saved, and 100 that ran once |

A step that needed a yes needs one every time. Tasks of a coding agent are never saved.

## Waiting for signals

A fixed pause is either too long or too short. openctrl waits until the app is quiet, with an upper limit.

| What | How it notices | Upper limit |
|---|---|---|
| After a step (`Desktop::settle`) | The app reports changes. It is quiet after 120 ms without one | 4 s, in 8 parts for Stop |
| After typed letters (`seen/shown.rs`) | The field shows the letters | 4 s, if the app is busy |
| A sign that an input has worked (`SIGN`) | Something changes | 800 ms |
| After a text was pasted (`PASTES`) | Its end is in the field, or the person says "stop" | 2 s |
| `wait_for` | The text appears. It looks after every change, and at least every 250 ms | 60 s |
| `watch` | A look every second. If a look takes long, 4 times as long as that | What the AI chose, at most 30 minutes |
| The page of a browser | It has told its address | 10 looks, 300 ms apart |

What moves by itself, such as a clock or a progress bar, would never be quiet. So `quiet.rs` remembers for 10 s what moved while
openctrl did nothing, and does not wait for it.

| | macOS | Windows |
|---|---|---|
| Where the changes come from | An observer of the accessibility interface | Events of the windows, and events of UI Automation |
| Apps made of web pages | They build their list only when asked. openctrl asks and waits up to 1 s, then up to 3 s | Up to 1.5 s |
| How long they stay awake | 5 minutes after the last command | openctrl does not switch it |

How long openctrl waits for typed letters before it sends more:

| What the field shows | Wait | Name |
|---|---|---|
| All letters | None | |
| All words, but a space or a sign is different | 50 ms | `NEARLY` |
| Something else | 300 ms without a change | `OTHERWISE` |
| Nothing at all | 800 ms | `NOTHING` |

## The line to the AI service

A new connection takes three trips to the service and back. So it is opened as soon as the person begins, before there are any
words.

| What | Value | Where | Why |
|---|---|---|---|
| Opened early | When the bar is used | `warm_up` in `engine.rs` | It sends no key and no words |
| Not again before | 100 s | `STAYS_OPEN` in `engine.rs` | A line that nobody uses is closed soon after this |
| Kept open | 120 s | `KEEP_OPEN` in `network.rs` | Most tasks need the next one long before this |
| Asked whether it still lives | Every 30 s | `STILL_THERE` | So that no request gets lost in a dead line |
| New lines after a sleep | From 10 s of sleep | `A_NAP` | After that no connection can be trusted |
| To connect | At most 10 s | `TO_CONNECT` | |
| Silence of a service | At most 60 s | `SILENCE` in `connection.rs` | |
| Silence of a local model | At most 300 s | `SILENCE_HERE` | It may first have to be loaded from the disk |
| Silence at the highest levels | At most 300 s | `LONG_SILENCE` in `level.rs` | Long thoughts can be silent |

## Text that stays the same

Services can reuse the beginning of a request that they have seen before. So everything that stays the same comes first:

1. The rules, which are the same for every task, and the description of the tool.
2. The older turns, which are never changed afterwards.
3. The newest screen.
4. Pictures, at the very end, because the next request has another one.

`with_pictures` in `openctrl-drivers/src/talk.rs` marks two places for this: after the rules, and before the pictures. OpenAI and
OpenRouter are asked to keep it for a short time. A service that only speaks the common format gets no such setting, because an
unknown one can make it refuse.

If you change a rule for the AI, keep it free of anything that changes from task to task. The date and the open window belong into
the turn of the screen.

## How long the AI thinks

`task/thought.rs` chooses for every request, unless the person has chosen a level themselves:

| When | Level | The name for the person |
|---|---|---|
| Usually | `Thought::Little` | Low |
| One thing went wrong, or 3 requests went out already, or the request is a hard one | `Thought::More` | Medium |
| Two things went wrong | `Thought::Much` | High |

A request is a hard one if it has at least 30 words, or a word like "compare", "debug" or "draw", or if it wants something made,
such as "build a game". `VeryMuch` and `Most` (Extra high and Max) come only from the person. If a model does not have a level,
the next lower one is taken, or the lowest that it has (`level.rs`).

With OpenRouter, with services of the common format and with models on this computer, openctrl cannot choose this.

## An agent of the person

Claude Code and Codex are programs that need time to start. So one waits, ready for the next request (`own_agent/pool.rs`).

| What | Value | Why |
|---|---|---|
| Kept waiting | 120 s | It needs about 130 MB |
| At most waiting | 2 | For different ways to think. More would only fill the memory |
| Looked through | Every 10 s | |
| Time to end by itself | 2 s | |
| Counts only if the same | Model, level, rules and steps (`How`) | They are given to it at the start |

- When the bar is used, one starts for the same model as last time. The very first request after the start of openctrl has to
  wait.
- One program answers one request. In that time the next one already starts.
- Antigravity and OpenCode lead the talk themselves. They call a tool of openctrl, so one program does the whole task, and no
  spare one starts during it.

## Speech

- The small models run in a process of their own. It ends 60 s after the last sentence, so that its memory comes back
  (`Limits::idle` in `openctrl-speech/src/speech.rs`).
- Sound is kept from the first moment, also while the model still loads. Nothing that was said gets lost.
- A sentence takes along the 0.4 s before the voice was noticed.
- The microphone is asked every 30 ms.

## Keeping the window quick

Nothing that can block runs on the thread of the windows. The threads are in [how-it-works.md](how-it-works.md#the-threads). A
look at apps, a key from the key store, a list of models, a file: all of that has its own thread. If a thread cannot be started,
openctrl does the work later or slower, and does not fail.

## All numbers in one table

| Constant | Value | File |
|---|---|---|
| `LOST`, `USELESS` | 12, 3 replies. One in which nothing changed counts twice for `LOST` | `openctrl-core/src/task/run.rs` |
| `SETTLE`, `SETTLES` | 500 ms, 8 | `openctrl-core/src/task/run.rs` |
| `PATIENCE` for one request with all its tries, `PATIENCE_PAID` for the tries that reached the service | 10 min, 4 min | `openctrl-core/src/task/run.rs` |
| Pauses between the tries | 1, 2, 4, 8, 16, 32, 60 s, without internet at most 16 s, or longer if the service asks | `Waits` in `openctrl-core/src/task/run.rs` |
| `PAGE_COMES`, `MOST_LOOKS_FOR_A_PAGE` | 300 ms, 10 | `openctrl-core/src/task/run/looking.rs` |
| `LONGEST_WAIT` | 60 s | `openctrl-core/src/task/step.rs` |
| `EVERY`, `PART_OF_THE_TIME` | 1 s, 4 | `openctrl-core/src/task/watch.rs` |
| `LONG_TASK`, `LONG_REQUEST` | 3 requests, 30 words | `openctrl-core/src/task/thought.rs` |
| `LONGEST`, `LOOKS` | 4 s, 40 | `openctrl-core/src/learned/play.rs` |
| `BREATH`, `THINKS`, `CAREFUL`, `LONG`, `WHOLE` | 2 s, 1.5 s, 900 ms, 600 ms, 450 ms | `openctrl-core/src/early.rs` |
| `MOST_DRAFTS` | 2 for each sentence | `openctrl/src/engine/early.rs` |
| `MOST`, `LOOK`, `LONGEST` | 150 ms, 20 ms, 20 s | `openctrl/src/draft.rs` |
| `LONGEST_DECISION` for one answer of a decision model with the way there, and `GRACE` after it | 1 s, 100 ms | `openctrl-core/src/ai/decision.rs`, `task/deciding.rs` |
| `FIRST_REST`, `SHORT_REST`, `LONG_REST` for a service for decisions that does not work | 60 s, 5 min, 1 h | `openctrl/src/decisions/health.rs` |
| `SLOW` for one of its answers, and `MOST_IN_A_ROW` of these or of odd ones | 800 ms, 3 | `openctrl/src/decisions/health.rs` |
| `MOST_QUESTIONS`, `USELESS_QUESTIONS` to a decision model in one task | 30, 2 in a row | `openctrl-core/src/task/run/picking.rs` |
| `STAYS_OPEN`, `FOUND_IS_OLD` | 100 s, 30 s | `openctrl/src/engine.rs`, `openctrl/src/engine/apps.rs` |
| `KEEP_OPEN`, `STILL_THERE`, `A_NAP`, `TO_CONNECT` | 120 s, 30 s, 10 s, 10 s | `openctrl-drivers/src/network.rs` |
| `SILENCE`, `SILENCE_HERE`, `READ_ON`, `READ_ON_SILENCE` | 60 s, 300 s, 2 s, 500 ms | `openctrl-drivers/src/connection.rs` |
| `KEEP`, `SWEEP`, `MOST`, `TO_END` | 120 s, 10 s, 2, 2 s | `openctrl-drivers/src/own_agent/pool.rs` |
| `STILL`, `RECENT`, `STEADY` | 120 ms, 10 s, 500 ms | `openctrl-desktop/src/seen/quiet.rs` |
| `REACTION`, `STILL`, `NEARLY` | 150 ms, 20 ms, 50 ms | `openctrl-desktop/src/seen/shown.rs` |
| `OTHERWISE`, `NOTHING`, `BUSY` | 300 ms, 800 ms, 4 s | `openctrl-desktop/src/seen/shown.rs` |
| `LOOK`, `SIGHT` | 1 s, 300 ms | `openctrl-desktop/src/mac/mod.rs`, `windows/desk.rs` |
| `ANSWER` | 250 ms | `openctrl-desktop/src/mac/ax.rs`, `windows/uia.rs` |
| `PAINTS`, at most three times | 30 ms | `openctrl-desktop/src/windows/act/click.rs` |
| `WAKING`, `PATIENCE`, `MOMENT` | 1.5 s, 500 ms, 150 ms | `openctrl-desktop/src/windows/desk.rs` |

`MOST` in `draft.rs`, and in `draft/decided.rs`, needs a word: if the early request was sent later than this after the real task was
ready, it is no gain, and the task asks by itself.

## Before you change something for speed

- [ ] Does it save a request to the AI? That is worth more than faster code.
- [ ] Does it wait for a signal, with an upper limit?
- [ ] Is the stop signal still looked at in between, and before every input?
- [ ] Is everything still masked before it leaves the computer?
- [ ] Does an early start still press, type and send nothing?
- [ ] Is a step that sends, pays or deletes still never repeated?
- [ ] Does nothing block the thread of the windows?
- [ ] Did you measure it with [the benchmark](../benchmarks/README.md), before and after? A guess is no result. Its part "Where the
      time goes" says which stretch became shorter. The app tells these numbers in `openctrl/src/benchmark/stopwatch.rs`, and the
      runner adds them up in `openctrl-bench/src/spent.rs`. What a decision model did is counted in `openctrl-bench/src/quick.rs`.
      `OPENCTRL_BENCH_DECIDES` chooses the way, so that all five can be compared.

Tests that hold these things: `openctrl-core/src/early.rs`, `openctrl/src/engine/tests/early.rs`,
`openctrl/src/engine/tests/deciding.rs`, `openctrl-drivers/src/tests/warming.rs`, `openctrl-drivers/src/tests/stopping.rs` and
`openctrl-core/src/learned/tests.rs`. How to run them stands in [building-and-testing.md](building-and-testing.md).

## Known limits

- An early start can cost up to two thrown-away requests for one sentence.
- Saved tasks do not cover words that point at something, such as "this", "it" or "the first one". They need the AI every time.
- With an agent of the person, its own start and its own rules cost time that openctrl cannot save.
- There is no full benchmark yet. Nobody should say how fast openctrl is until there is one.
