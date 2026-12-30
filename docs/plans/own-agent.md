# Thinking with the person's own agent

Date: 2026-12-30. Status: built, except for whole tasks on a real screen with each of them. The owner decided it on this day:
openctrl uses the Claude Code, Codex, Antigravity or OpenCode that a person already has, with their sign-in, instead of an API
key. Nobody has to connect a tool server for it.

**Goal:** a person who has Claude Code or Codex says what they want, and openctrl does it. They enter no key and pay nothing on
top of their plan.

## How it works

- openctrl starts the agent's own program in the background, exactly as its company published it, and sends it the same request
  that a service would get: what the person said, what came of the steps so far, and the controls on the screen. All of it is
  masked as always.
- The agent answers with steps. Each one goes through the same safety rules as every other step, as soon as it arrives.
- **The agent only thinks.** Its own tools are switched off: no terminal, no files, no web. The tool servers that the person
  connected to it stay out, too, and so does a program that it starts after each answer. openctrl reads back what the agent
  says about itself. If anything is still on, openctrl does not use it, and if it begins to use a tool all the same, openctrl
  ends it and says so. Otherwise it could do something that the safety rules never see.
- **Its sign-in stays with it.** openctrl starts the program and never reads a password, a token or a mail address.
- **Only a plan pays.** If the agent would use an API key or another service that costs money for every use, openctrl says so and
  does not use it. It could not hold the limit for a day there, because the agent does not say in time what a reply costs. Keys
  that lie in the environment for other programs are not passed on to Claude Code.
- The settings and the start programs of the person stay out, also while openctrl only asks for the models.
- What the person wrote into the general instructions of their agent does not count here. Claude Code leaves them out. Codex has
  no switch for that, so openctrl tells it to pay no attention to them.
- One program answers one request. The next one is started while the first still works, so nobody waits for the start. After two
  minutes without a request it is closed, because it needs about 130 MB.
- What stands on the screen could pretend to be the person. So every part of the request stands between marks with a number that
  is new for every task and that no page can know.

## What the companies allow

Read on 2026-12-30, and to be read again before each release:

| Agent | What their pages say | What openctrl does |
|---|---|---|
| Claude Code | A product may run the unchanged program if everybody signs in with their own plan or key and the publisher agrees to the commercial terms. Nobody else may offer the Claude sign-in or pass on its tokens | Starts the program. Whoever is not signed in does that in Claude Code itself |
| Codex, with a ChatGPT plan | Local open-source apps may build on it. Commercial and hosted ones may not | Starts the program. For the sign-in button, Codex makes its own page, and openctrl opens it in the browser |
| Antigravity | Its unchanged program may be started by other apps in the ways that Google supports, and it may be given tools. It may not be used as a bare model for somebody else's loop, and nobody may take its tokens or share an account | Starts the program. It does the task itself and calls openctrl for its steps. See below |
| OpenCode | It is open source and made to be started by other programs. Its free models work only through OpenCode itself | The same |

## Antigravity and OpenCode lead, and openctrl is the tool

- openctrl starts the program over the common protocol for this, the Agent Client Protocol, and gives it the task and one tool:
  "do these steps". A call stays open while openctrl does the steps, and the answer says what came of them and what is on the
  screen now. When the agent ends its turn with words, those are for the person.
- The tool is at an address that only this computer can reach. It exists only while the task runs, and nobody gets an answer
  there without a secret that is new each time. A page in the browser gets none at all.
- Each start has settings of its own in a folder of openctrl: no other tools, no tool servers, rules or start programs of the
  person. openctrl checks that this counts before it sends the task. Afterwards the folder is deleted, because the agent writes
  down there what was on the screen. OpenCode is also asked to take the talk out of the person's list.
- **Nothing of a call runs if one of its steps is not understood.** A second call that was written before the answer to the first
  one does not run either. The agent hears why.
- **Who pays, and who keeps what is sent,** stands beside the choice in the settings. With Antigravity, the plan pays, and Google
  keeps what it is sent unless the person switches that off there. With OpenCode, the services count that the person connected
  there. That can cost money, and OpenCode says how much only at the end. So openctrl calls the costs unknown and does not
  promise to hold the limit for a day.

One sentence of Anthropic's page still leaves room for doubt: developers may not "route requests" through the plans of their users.
The owner knows this, and decides before the release whether to ask Anthropic.

## Parts

1. **Claude Code and Codex as the AI.** Choosing one in the first start and in the settings, the models of the plan, what is
   missing in plain words, stopping at once, limits of the plan.
   - Done when: a real task runs with each of them on a real screen without a key, and tests with a fake agent show the rest.
   - Built on 2026-12-30, except for the real task.
2. **By voice.** "Use Claude Code" and "use Codex" change the AI, and "which AI do you use?" gets an answer. It works for every
   service in the list. Going back to one takes the model from before. If something is missing, openctrl says what, and the page
   for the sign-in of Codex opens at once.
   - Built on 2026-12-30.
3. **Antigravity and OpenCode,** in the way described above.
   - Done when: each does a real task on a real screen, and nothing stays behind, neither a program nor a file.
   - Built on 2026-12-30. Antigravity did a made-up task correctly each time. OpenCode was tried with a made-up AI, because
     its free models were used up on that day.

## Measured on the owner's computer, 2026-12-30

First words of an answer to a small request, with the program already started: Claude Code with Haiku 5.5 after 0.7 to 0.9 seconds,
with Sonnet 5.6 after 0.8 to 1.4. Codex with GPT-6 Luna after 1.0 to 1.4 seconds, with GPT-6.3 Astra after 2.3 to 2.4. Three or four
requests each, so this is a first look and no benchmark.

Antigravity needs much longer: 2 to 16 seconds for a reply, most of them 8 to 15, with both of its models. For quick work,
Claude Code or Codex is the better choice.

A whole task on the real screen, renaming a file, with the benchmark in the owner's own account. Runs in which somebody used the
mouse are not counted.

| Agent | Correct | First time, half within |
|---|---|---|
| Claude Code with Sonnet | 10 of 10 | 4.8 s |
| Codex with GPT-6.3 Astra | 21 of 21 | 8 s |
| Antigravity with Gemini Helium, before the repair | 0 of 6 | |
| Antigravity with Gemini Helium, after it | 8 of 8 | 11.6 s |

The repair: Antigravity does not pass the format of the steps on to its model, so openctrl now also sends it as text.
