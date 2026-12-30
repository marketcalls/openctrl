# Effort

Date: 2026-12-30. Status: built. The owner asked to choose how long the AI thinks. Until now, only openctrl decided it.

## What a person notices

- **Settings, Your AI, Effort:** Automatic, Low, Medium, High, Extra high or Max. Automatic is chosen at first.
- **By voice:** "set the effort to high", "effort medium", "set the effort to automatic". Then "what is your effort?" and "which AI
  are you using?" tell it. None of this needs the AI.
- It counts from the next task on.

## How it works

1. **Automatic** is what openctrl did before: little for a few presses, more for a hard task and after steps that did not work.
2. **A level that the person chose is used for every request,** also for the one that is sent while they still speak.
3. **A model that lacks the level gets the next lower one,** or its lowest if there is none.
4. **Extra high and Max** may take minutes. openctrl waits up to five minutes in silence there, and allows longer replies.
5. **Some services do not let openctrl choose:** OpenRouter, everything that shares the common format, and model servers on the
   computer. They would refuse a setting that they do not know. The settings and the answer by voice say so.
6. The benchmark always uses Automatic, so that its results can be compared.

## Which levels there are

| AI | Levels | Known from |
|---|---|---|
| Claude Code | all five | its own list of options |
| Codex | all five for each of its nine models | what it answered on 2026-12-30 |
| Antigravity, OpenCode | what the model offers | what it says at the start of a task |
| Anthropic, OpenAI, Google with a key | depends on the model | the list of models in the library that openctrl uses |

How much better a task gets with more effort, and how much slower, is not measured yet.

## Steps

- [x] The task uses the level that was chosen.
- [x] Each service gets a level that it has.
- [x] The row in the settings, and the sentences.
- [ ] Measure one task with three levels.
