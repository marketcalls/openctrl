# Thinking with the person's own agent

Date: 2026-12-30. Status: part 1 is being built. The owner decided it on this day: openctrl uses the Claude Code, Codex or
Antigravity that a person already has, with their sign-in, instead of an API key. Nobody has to connect a tool server for it.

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
| Antigravity | Its program may be started by other apps, but not as a bare model for their own loop | Not in part 1. It has to do its work itself and call openctrl for each step |

For Antigravity, part 3 needs: its program as a server for other apps, a folder of its own so that the person's sign-in there stays
untouched, only the tools of openctrl, and a check that no other tool is on. The person enters nothing, because openctrl sets that up.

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
3. **Antigravity,** in the way its company allows.

## Measured on the owner's computer, 2026-12-30

First words of an answer to a small request, with the program already started: Claude Code with Haiku 5.5 after 0.7 to 0.9 seconds,
with Sonnet 5.6 after 0.8 to 1.4. Codex with GPT-6 Luna after 1.0 to 1.4 seconds, with GPT-6.3 Astra after 2.3 to 2.4. Three or four
requests each, so this is a first look and no benchmark.
