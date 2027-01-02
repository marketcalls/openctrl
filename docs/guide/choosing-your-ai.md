# Choosing your AI

openctrl has no AI of its own. For everything that is more than a simple command, it asks an AI that you choose. There are three
ways:

| Way | What you need | Who pays |
|---|---|---|
| **An agent that you have:** Claude Code, Codex, Antigravity, OpenCode | It is installed, and you are signed in there | Your plan |
| **A service** such as Anthropic, OpenAI or OpenRouter | A key from its website | You, for each use |
| **A model on your own computer** | A running program such as Ollama, LM Studio or llama.cpp | Nobody |

- With OpenCode, whatever you connected there pays. That can be a plan, a key or a free model.
- With your own key, openctrl can hold a limit for each day, if it knows the price of the model.
- With a model on your own computer, nothing leaves the computer for the AI.

Choose it in the settings, on the page "Your AI", or say it in the bar: "use Claude Code".

You can also use openctrl without any AI. See [what works then](#without-any-ai).

This page is about the AI that openctrl asks. The other way round, where you ask in your coding agent and it works your apps through
openctrl, is on the page [MCP](mcp.md). Both can be on at the same time, and neither needs the other.

## Which one to take

- **You pay for Claude Code or Codex already:** take that one. Both only think, and openctrl does the steps.
- **You have Antigravity:** that works, too. Google keeps what it is sent, unless you switch that off in Antigravity.
- **You want to pay for what you use, with a limit for each day:** take Anthropic, OpenAI, OpenRouter or another service whose price
  openctrl knows.
- **Nothing may leave your computer:** take a model on your own computer. It never gets a picture of the screen, only text.

How fast and how correct openctrl is with each of them: see [the benchmark](../benchmarks/README.md).

## What was tried

The settings say it below the service that you choose:

| Text in the settings | For |
|---|---|
| "Tested with this version of openctrl." | None in 0.3.0. The agents have their own text instead, see below |
| "It should work, but nobody tested it with this version yet." | All services with a key, and all model servers on your computer |

OpenCode was built and tested with recorded replies. It was not tried with a real AI on a real screen before 0.3.0. What was tried
is on the page [Benchmark of 0.3.0](../benchmarks/0.3.0.md).

## Your own agent

openctrl starts the agent in the background, under the sign-in that the agent has. You enter no key. openctrl never sees the
sign-in, and never copies it.

| | Claude Code | Codex | Antigravity | OpenCode |
|---|---|---|---|---|
| Name of its program | `claude` | `codex` | `agy` | `opencode` |
| What it does | It thinks | It thinks | It leads the task | It leads the task |
| Who pays | Your Claude plan | Your ChatGPT plan | Your Google plan | What you connected there |
| Who gets what is sent | Anthropic | OpenAI | Google | The service of the model you choose |
| Price shown in openctrl | No | No | No | No |
| Limit for a day | No | No | No | Not reliable, see [below](#a-limit-for-each-day) |
| Can openctrl start the sign-in | No | Yes | No | No |
| How long it thinks can be chosen | Yes | Yes | If the agent offers it | If the agent offers it |

**It thinks** means: openctrl sends a request, gets a list of steps back, and carries them out. **It leads the task** means: the
agent works in its own loop, and openctrl is the only tool that it has there. For you this looks the same.

### The words that the settings show

- **Claude Code and Codex:** "openctrl thinks with it, on the plan that you have. No API key is needed."
- **Antigravity:** "openctrl lets it do your tasks, on the plan that you have. No API key is needed. Google keeps what it is sent,
  also from your screen, and may improve its products with it, unless you switch that off in Antigravity."
- **OpenCode:** "openctrl lets it do your tasks, with the services that you connected there. No API key is needed here. Some of its
  free models learn from what they are sent, also from your screen."

### What openctrl switches off in it

An agent for writing software can normally run commands and change files. Here it must not, because then it could work around the
safety rules. So openctrl starts it with its own tools switched off, and checks that:

| Agent | How it is started |
|---|---|
| Claude Code | No tools, no MCP servers, none of your settings, no slash commands. The session is not saved |
| Codex | No shell, browser, apps, plugins, memories, hooks, web search or MCP servers. Read only. Nothing can be approved |
| Antigravity | A profile of its own in a folder of openctrl. Commands, files and addresses are denied. Its telemetry is off |
| OpenCode | Settings of its own in a folder of openctrl. All is denied but the tool of openctrl. No sharing, no updates |

- If the agent does not switch its tools off, openctrl does not use it: "{name} does not switch its own tools off here, so openctrl
  can’t keep you safe with it. Update {name}, or choose another AI in the settings."
- Codex has to be version 0.163.0 or newer. An older one does not know every setting that keeps its tools off, and openctrl asks you
  to update it.
- It works in an empty folder of openctrl, not in one of your projects.
- For Antigravity and OpenCode, openctrl opens its tool at `http://127.0.0.1` on a random port. It is open while the agent works,
  and up to 2 minutes longer, because openctrl keeps a started agent ready for your next sentence. It needs a random password that
  only the agent is told. No other computer can reach it.
- Every step goes through the same [safety rules](safety.md), whichever AI wants it.

### Only a plan, no bill for each use

Claude Code, Codex and Antigravity can also be set up with a key that costs money for every use. openctrl would not learn what that
costs. So it refuses, instead of letting a day get expensive:

> {name} does not use a plan here, but something that costs money for every use. Sign in there with your plan. Or choose Anthropic
> in the settings and enter your key, and I keep to your limit for a day.

For Codex the text names OpenAI, and for Antigravity Google Gemini. For Claude Code, the variables `ANTHROPIC_API_KEY` and
`ANTHROPIC_AUTH_TOKEN` are taken out before the start. For Antigravity these are: `GEMINI_API_KEY`, `GOOGLE_API_KEY`,
`GOOGLE_GENAI_API_KEY`, `GOOGLE_GENAI_USE_VERTEXAI`, `GOOGLE_APPLICATION_CREDENTIALS` and `GOOGLE_CLOUD_PROJECT`.

### Where openctrl looks for the program

In this order, from top to bottom. The first one found is used. On Windows the name ends with `.exe` or `.cmd`.

```text
<home>/.local/bin
<home>/.opencode/bin
<home>/AppData/Local/agy/bin
<home>/.claude/local
<home>/.npm-global/bin
<home>/.volta/bin
<home>/.bun/bin
<home>/.local/share/mise/shims
<home>/.asdf/shims
<home>/AppData/Roaming/npm
<home>/.nvm/versions/node/*/bin   (the newest version first)
/opt/homebrew/bin
/usr/local/bin
/usr/bin
every absolute folder in PATH
```

### If the agent is missing, or nobody is signed in

The settings look again by themselves, every 4 seconds for a quarter of an hour, and then once a minute. You do not have to come
back and click.

| What is wrong | What the settings say |
|---|---|
| Not on this computer | "{name} is not on this computer. Install it and sign in there. I notice it by myself." On Windows also: "One that is only in the Linux inside Windows (WSL) does not count." |
| Not signed in | "Nobody is signed in to {name} yet. Open it once and sign in there. I notice it by myself." |
| Not signed in, Codex | "Nobody is signed in to {name} yet. Its own page opens in your browser, and I notice it by myself." |
| All is well | "You are signed in to {name}. That stays there, and openctrl never sees it." |

For Codex there is a button "Sign in". It opens the sign-in page of Codex in your browser. The program of Codex waits there for 15
minutes. For the others, openctrl does not start the sign-in, so open the agent once and sign in there.

### Which model of the agent

The menu "Model" shows the first four, and "Another model" finds the rest. Below the model stands "Part of your plan."

| Agent | What is chosen at first |
|---|---|
| Claude Code | Sonnet, if your plan has it. Then come Haiku, Opus and Fable |
| Codex | The first model in its own list |
| Antigravity, OpenCode | The model that is set there now |

A model of OpenCode gets pictures of the screen only if the public list of models says that it can see them.

## A service with your own key

1. Open the settings, then "Your AI".
2. Choose the service in the menu "Service".
3. Get a key on its website, and paste it into the field "API key". Press "Connect".
4. openctrl asks the service for its list of models. That costs nothing.
5. Choose the model. If openctrl knows a good first one, it has taken that already. You can change it.

If it worked, the row says "Works. It is kept in the key store of your Mac, and nowhere else." On Windows: "Works. It is kept in the
key store of Windows, and nowhere else." The buttons "Change" and "Remove" stand beside it. "Remove" also takes the AI away.

### The services in the menu

| Service | Address | Key | Can openctrl choose how long it thinks |
|---|---|---|---|
| OpenRouter | `https://openrouter.ai/api/v1` | Yes | No |
| Anthropic | `https://api.anthropic.com` | Yes | Yes |
| OpenAI | `https://api.openai.com/v1` | Yes | Yes |
| Google Gemini | `https://generativelanguage.googleapis.com` | Yes | Yes |
| xAI | `https://api.x.ai/v1` | Yes | No |
| DeepSeek | `https://api.deepseek.com` | Yes | No |
| Mistral | `https://api.mistral.ai/v1` | Yes | No |
| Groq | `https://api.groq.com/openai/v1` | Yes | No |
| Together | `https://api.together.ai/v1` | Yes | No |
| Ollama | `http://localhost:11434/v1` | No | No |
| LM Studio | `http://localhost:1234/v1` | No | No |
| llama.cpp | `http://localhost:8080/v1` | No | No |

The agents that are on this computer stand before these in the menu. The last entry is "Another service".

"Yes" in the last column depends on the model, too. If a model has no levels, the settings say that they cannot be chosen.

### 84 more by name

Choose "Another service" and type a part of the name. Up to four are shown, each with a button "Use". The list is a file that comes
with openctrl, made from the public list models.dev on 2026-12-30: [third-party/models.dev](../../third-party/models.dev). It has 92
services with their models and prices. openctrl never loads that list from the internet.

After you used one of them once, it stands in the menu, and you can go back to it by saying its name.

### Any other service, by its address

Choose "Another service" and enter its address. It has to understand the common format of OpenAI, the one with `/chat/completions`.

| You enter | openctrl uses |
|---|---|
| `https://ai.example.com/v1` | As it is |
| `https://ai.example.com/v1/chat/completions` | `https://ai.example.com/v1` |
| `https://ai.example.com` | As it is. If there is no such service, it tries the same with `/v1` |
| `http://localhost:8000/v1` | As it is. `http` is allowed only on this computer |

| It says | Why |
|---|---|
| "This is not an address. It should look like https://ai.example/v1." | It could not be read as an address |
| "An address outside of this computer has to begin with https://." | With `http`, everybody on the way could read along |
| "There is more than an address in it. The key belongs in its own field." | It has a user name, a password, a `?` or a `#` |

The rule for `https` counts for a computer in your own network, too. A service with an address cannot be chosen by voice.

### Models and prices

The menu "Model" shows the ones that openctrl knows well first. "Another model" opens a field for searching. Below each model stands
what is known about it:

| Text | Meaning |
|---|---|
| "Can see pictures and use tools." | It can do everything that openctrl needs |
| "Can’t use tools, so it will often fail." | openctrl gets the steps through a tool. Take another model |
| "Gets no pictures, so it often gets lost in apps that describe themselves badly." | It gets only text. That is so for every [model at home](#a-model-on-your-own-computer) |
| "The service does not say whether it can see pictures and use tools." | Try it |
| "A million tokens cost $2.00 sent and $10.00 received." | The price, if it is known |
| "Costs nothing." | A free model of a service |

A token is a piece of a word, and services count in tokens. The built-in prices, in dollars for a million tokens:

| Service | Model | Sent | Sent again (from memory) | Kept in memory | Received |
|---|---|---|---|---|---|
| Anthropic | `claude-haiku-5-5` | 0.10 | 0.01 | 0.125 | 0.50 |
| Anthropic | `claude-sonnet-5-6` | 2 | 0.10 | 2.50 | 10 |
| Anthropic | `claude-opus-5-6` | 4 | 0.20 | 5 | 20 |
| Anthropic | `claude-fable-5-2` | 8 | 0.20 | 10 | 40 |
| OpenAI | `gpt-6-luna` | 0.10 | 0.01 | 0.125 | 0.50 |
| OpenAI | `gpt-6.1-terra` | 1 | 0.05 | 1.25 | 5 |
| OpenAI | `gpt-6.2-sol` | 2 | 0.10 | 2.50 | 10 |
| OpenAI | `gpt-6.3-astra` | 8 | 0.40 | 10 | 40 |

- With `claude-haiku-5-5`, a request with more than 100,000 sent tokens costs five times as much.
- With the OpenAI models, a request with more than 272,000 sent tokens costs twice as much for what is sent, and one and a half
  times as much for what is received.
- OpenRouter tells the price of each reply itself. Other prices are in the list that comes with openctrl.
- Prices were read at the end of December 2026. Services change them, so your bill is what counts.

### What happens to your key

- It is stored in the key store of the system. On a Mac that is the keychain: look for an entry `openctrl` in Keychain Access. On
  Windows it is the Credential Manager.
- It belongs to the place it is for, such as `https://api.openai.com`. A service at another address never gets it.
- It is read once after each start of openctrl, and stays in the memory of the program until you quit.
- A new key takes the place of the old one only after the service accepted it.
- If a service wants to send the request to another address, openctrl stops: "{name} wants the request to go to another address.
  openctrl sends your key only to the one that you chose."

## A model on your own computer

Start Ollama, LM Studio or llama.cpp, choose it in the menu "Service", then choose a model. No key is needed: "{name} needs none."

- **Give it room.** The settings say: "Set its “context length” to 32,000 or more. With less it forgets a part of what you asked
  for." The context length is how much a model reads at once. Such a server leaves out what it has no room for, and says nothing.
- **If it cuts anyway,** openctrl notices that from the count the server sends back: "Your model server reads only about N,000
  tokens at once…".
- **No pictures.** A server on this computer or in your network gets only text, also if its model can see. The settings say so
  below the model. There is no switch for that. "In your network" means a private address such as `192.168.1.20`, a name without a
  dot, or a name that ends with `.local`, `.lan` or `.home`.
- **More patience.** openctrl waits up to 5 minutes for a sign of life, and 1 minute for a service on the internet.
- **No model there yet:** "There is no model yet. Get one in that program and choose the service again, or enter a name."
- **It costs nothing,** and that is what the limit for a day counts.

A server on another computer in your network needs `https://`. The key and what is on your screen would go through the network open
otherwise.

## Choosing by voice or text

Say or type it in the bar. It needs no AI.

| What you want | What you can say |
|---|---|
| Another AI | "use Claude Code", "use Codex", "think with Anthropic", "work with OpenRouter" |
| The same, longer | "switch your AI to Codex", "change the model to OpenAI", "use Google Gemini as your AI from now on" |
| How long it thinks | "set the effort to high", "low effort", "effort to max", "set your thinking effort to automatic" |
| What is used now | "which AI are you using?", "what model are you", "what is your effort" |

- "use Claude" means Claude Code, and "use ChatGPT" means Codex.
- A name that was heard a little wrong is still understood. If two names sound equally close, openctrl takes neither.
- It goes back to the model that you used there before, if the service still has it. openctrl keeps up to eight earlier choices.
- You choose the model itself in the settings. By voice you choose only the service.
- The settings window does not notice a change by voice while it is open on "Your AI". Open the page again to see it.

What openctrl answers:

| If you change it | Title of the card | Text of the card |
|---|---|---|
| It worked | "I think with Codex now" | |
| Not installed | "Codex is not on this computer" | "Install it and sign in there. Then ask me again." |
| Codex, no sign-in | "Nobody is signed in to Codex yet" | "Its page opens in your browser. Sign in there, and then ask me again." |
| Others, no sign-in | "Nobody is signed in to {name} yet" | "Open {name} once and sign in there. Then ask me again." |
| No key | "There is no key for OpenAI yet" | "Enter it once in the settings." |
| Something else | "I can’t use {name} now" | The reason |

| If you ask which one | Answer |
|---|---|
| An agent with a plan | "I think with Claude Code, on the plan that you have. The model is sonnet. I decide the effort myself." |
| OpenCode | "I think with OpenCode, and with the services that you connected there. The model is {model}." |
| A service with a key | "I think with Anthropic. The model is claude-sonnet-5-6. The effort is high." |
| None is chosen | "I have no AI yet. …", with what you can say to choose one |

If it does not work, the AI that you had stays.

## How long the AI thinks

The row "Effort" in the settings. A higher effort can help with a hard task. It takes longer and uses more of your plan or money.

| In the settings | In `settings.json` | Sent to the service |
|---|---|---|
| Automatic (at first) | `null` | openctrl decides for each request |
| Low | `"little"` | low |
| Medium | `"more"` | medium |
| High | `"much"` | high |
| Extra high | `"very_much"` | xhigh |
| Max | `"most"` | max |

**What Automatic does:**

| Effort | When |
|---|---|
| Low | For everything else, so for most commands |
| Medium | Your request has 30 words or more |
| Medium | It has one of the hard words below |
| Medium | It asks to make something, such as "write a game", "build a website", "fix the code", "create a plan" |
| Medium | From the fourth request of a task on, or after one thing did not work |
| High | After two things did not work |

The hard words are: analyse, analyze, backtest, compare, comparison, debug, diagram, draw, explain, investigate, paint, refactor,
research, sketch.

"Extra high" and "Max" are used only if you choose them. If a model does not have the level, openctrl takes the next lower one, and
the next higher one if there is none below.

**Where it does nothing:** with OpenRouter, with all services that share the common format, and with models on your own computer.
The settings say: "This AI doesn’t let openctrl choose how long it thinks." By voice the answer is: "Kept, but {name} doesn’t let me
choose the effort".

## Who decides

Your AI can decide everything alone. Or a small, quick model helps it, which only picks the button that is pressed. In our test, clicks
that are only described began much sooner with it. It needs a key, and each of its answers costs a little.

| Group | Way | What happens |
|---|---|---|
| **AI only,** the standard | AI only | Your AI decides everything. It knows that openctrl waits and checks by itself, so it is asked less often |
| | AI only, as before | As in version 0.3. Your AI is asked more often |
| **AI + Decisions,** recommended | Decisions first | The quick model picks each press. Your AI gets what is unsure, and everything that is more than a press |
| | AI and decisions together | Both begin at the same moment. The first sure answer counts. You pay for both |
| | Sort first | The quick model says who gets the order, and then that one does it |

It works with every AI, also with your own agent. The quick model never presses what sends, pays, deletes, buys, accepts or signs in,
and no button whose name openctrl does not know. Your AI does that, as always.

**It helps only in windows that are in English.** You can speak any language. But openctrl knows what the buttons of an app do only if
they have English names, so elsewhere your AI decides alone, as quickly as without a key.

**Where the decisions come from:**

| Source | Key of | Works without your choice |
|---|---|---|
| Gemini | Google | First |
| Gemini over OpenRouter | OpenRouter | Second |
| OpenAI | OpenAI | Third |
| OpenAI over OpenRouter | OpenRouter | Fourth |
| Jev over OpenRouter | OpenRouter | Fifth |

- **Which one is best?** In our test on a pretend computer, a click that was only described began within a second in 48 of 54 tries with
  Gemini and in 22 of 36 with Jev. OpenAI's model was hardly ever sure enough, in 0 of 9, so your AI did nearly everything as
  always. In the real app it is not measured yet.
- **One key for both.** If you have entered a key of Google, OpenAI or OpenRouter for your AI, it is used for the decisions, too. You
  need no second one.
- **The sign-in of your agent is no key.** Codex and Antigravity do not bring one for OpenAI or Google.
- **Without your choice** openctrl takes the first one with a key. If that one stops working, the next one takes its place, and after
  the last one your AI decides alone. If you chose a source, only that one is asked.
- **If it is slow or does not work,** your AI does the order as always. openctrl waits for a decision one second at most, and tells you once
  what is wrong: [Messages](../reference/messages.md#if-the-decisions-do-not-come).
- **What it costs** counts for the limit of the day. Once that is reached, your AI decides alone until the next day.
- **What goes out for it:** your order and the names of the buttons, covered as always, and no picture. See
  [Privacy](privacy.md#what-the-decisions-get).

**By voice,** from start to end:

1. "Decisions first". openctrl keeps that, and says which keys fit if there is none.
2. Open the page of the service, and copy a key there. "Click copy" does it, if the page has such a button.
3. "Use the key I copied". openctrl reads the clipboard only now. It tries the key with one tiny question of its own words, keeps it
   in the key store of your system, and takes it off the clipboard. The key is never shown or read out. This also works while a task
   is writing or inserting a picture: openctrl waits until the app has that, and the key does not come back later.
4. "What are you using?" tells what is on.

Also: "use AI only", "turn off the decisions", "take the decisions from Jev", "forget my Google key", and "undo that" right after a choice.
All sentences: [Commands](../reference/commands.md#who-decides). You can say them while a task runs, too, with "use" and the whole
name. It goes on as it began, and what you chose counts from the next order on. They also work with a picture or a video in front, while
you choose an area, and while openctrl records.

- openctrl looks first whose key it is, and sends it only there. If it cannot tell, it asks you to say the company.
- Windows can keep a history of the clipboard, and so do some apps. The key may still be there. Delete it there.
- A good key without credit is kept, if you had none of that company. Add credit, and say "decisions first".
- A Mac may ask you whether openctrl may paste from another app. Only you can answer that.

Tried with a real key until now: the three sources over OpenRouter, in a test of its own. Google and OpenAI directly were only tried
with a pretend service, and a real clipboard was not tried yet.

## A limit for each day

The row "Daily limit": $1.00, $2.00, $5.00, $10.00, $20.00, $50.00 or "No limit". At first there is none, because no work
shall stop for a limit that nobody has set. In `settings.json` it is `daily_limit`, in cents: `1000`, and `null` for no limit.

- Below it stands how much was used: "$0.42 used today. openctrl tells you before going over." Or, without a limit: "$0.42 used
  today. There is no limit. openctrl tells you once it is more than $5.00."
- Without a limit, the bar says once a day, and while it goes on: "Today has cost more than $5.00 so far. I go on. You can set a limit for a
  day in the settings."
- **After an update to 0.4.0** you have no limit if yours was $5.00. Every older version had that from the start, and its file does not say
  whether you wanted it. Choose it once more if you do. Any other limit stays.
- When the day is over the limit, the card says: "This would cost more than you allowed" and "Your limit for a day is $5.00. If you
  say “go on”, I do the rest and do not stop for it again." Say "go on" or press "Keep going". That counts for this one task. The
  next one of the day stops once as well.
- There is no limit for a single task. So a long one can use up the whole day. Set the limit as high as a day may cost you.
- openctrl looks before each request. So the last request of a day can go a little over.
- The day is the one of your computer's clock. The sum is in the file `spent-today.json`.
- The sum comes from the published prices, or from the service itself, if it tells. Until a service tells, openctrl estimates: 3
  letters are one token, and a picture is 5,000 tokens.
- Requests that were thrown away count, too, see [What an early start costs](#what-an-early-start-costs).

**When openctrl can hold no limit:**

- **Claude Code, Codex and Antigravity.** The settings say: "The plan that you have with this AI pays, so there is no price here and
  no limit to hold. When the plan has reached its own limit, openctrl says so."
- **A service whose price is unknown.** The settings say: "openctrl does not know what this AI costs, so it can’t tell you before a
  day gets expensive. Please look at your account with the service." Nothing is counted, so the limit never applies.
- **OpenCode.** The settings say: "This AI tells what it costs only when it has finished. openctrl counts that and tells you before
  the next request, but a day can get more expensive than you allowed." Do not rely on it.

### What an early start costs

While you speak, openctrl can send the words so far to the AI at a short pause. If you go on speaking, that request was for nothing.
That can be up to two requests for each sentence. With a key they cost money and count towards the limit. Nothing is pressed or sent
before you have finished. More about it: [Speaking](speaking.md).

## What each way costs, and who keeps what is sent

| Way | Who gets it | Cost | What openctrl asks for |
|---|---|---|---|
| Claude Code | Anthropic | Part of your plan | Not to save the session on this computer |
| Codex | OpenAI | Part of your plan | Not to keep the thread |
| Antigravity | Google | Part of your plan | No telemetry. Google keeps the rest, see above |
| OpenCode | The service of the model | What that service costs | Not to share the session, and to delete it at the end |
| OpenRouter | OpenRouter, and the host of the model | The price of the model | Only hosts that keep nothing, the quickest first |
| OpenAI | OpenAI | The price of the model | Not to store the reply. Otherwise it is kept for 30 days |
| Every other service | That service | Its price | Nothing special |
| A model on your computer | Nobody | Nothing | Nothing |

openctrl cannot know what a company does with what it gets. The rules of your plan or your account count there, so read them. Some
free models of OpenCode learn from what they are sent.

With OpenRouter: if no host that keeps no data has the model, openctrl does not use another one. It says: "No service that keeps no
data offers this model right now. openctrl does not use another one by itself, so choose another model in Settings."

What is sent, and what is covered before: [Privacy](privacy.md).

## If the AI does not answer

**The limit of your plan is used up**

The card is called "Your AI service lets me ask nothing more". Its text depends on the AI:

- **Claude Code:** "Your Claude plan has reached its limit for now. Claude Code shows when it goes on. Until then you can choose
  another AI in the settings."
- **Codex:** "Your ChatGPT plan has reached its limit for now. Codex shows when it goes on. Until then you can choose another AI in
  the settings."
- **Antigravity and OpenCode:** "{name} says: …", with the words of the agent, 300 letters at most.

It has the button "Try again". If you choose another AI in the meantime, "Try again" goes on with that one. What is done so far
stays done.

openctrl never changes to another AI by itself.

**Other things that can happen**

| Title of the card | What to do |
|---|---|
| "I can’t reach your AI" | The agent is not on this computer any more. Install it, or choose another AI |
| "I cannot use the AI that you chose" | Not signed in, or a model that your plan does not have. The text says which |
| "The key for your AI is missing" | "Enter it in the settings." |
| "Your AI service did not accept the key" | "It may have been deleted or mistyped." |
| "Your AI service needs a pause" | Wait. If the service said how long, the card says it, too |
| "Your AI service does not answer" | Try again. If it is a model on your computer, look whether its program runs |
| "There is no internet connection" | "What is done so far stays done. I can go on from here." |
| "Your AI cannot read so much at once" | Take a model that reads more, or a smaller task |
| "Your AI came to no end" | "It thought for a very long time and sent no step. Another model may help. …" |
| "The AI gave no answer that I can use" | Try again. If it comes often, take another model |
| "The reply of the AI broke off" | Try again |
| "Your AI service has a problem" | Read what the service says below it, and try again |
| "This needs an AI" | None is chosen yet |

If the trouble can pass, openctrl first tries again by itself for up to ten minutes. It repeats only the question to the AI, never a
step in your apps. All cards and their words: [Messages](../reference/messages.md).

## Without any AI

In the first start there is a button "Try it without AI first". These work without one:

- Simple commands: "open Calculator", "click Save", "go back", "type hello", "volume 40"
- Speaking into text fields
- [Saved tasks](saved-tasks.md), as long as everything is as it was
- Choosing the AI and its effort by voice

Everything else shows "This needs an AI". The list of what works by itself is in
[Everything you can say](everything-you-can-say.md).

## For the technically minded

- Settings: `ai`, `ais_before`, `thinks`, `decides`, `decisions_from` and `daily_limit` in `settings.json`, see
  [The settings file](../reference/settings-file.md). The key is never in there.

  ```json
  {
    "ai": { "provider": "Anthropic", "model": "claude-sonnet-5-6" },
    "ais_before": [{ "provider": "Claude Code", "model": "sonnet" }],
    "thinks": null,
    "daily_limit": 1000
  }
  ```

  A service with an address has it, too:
  `{ "provider": "ai.example.com", "address": "https://ai.example.com/v1", "model": "small" }`.
- Code: `crates/openctrl-drivers/src/own_agent/` for the agents, `provider.rs` for the short list, `listed.rs` for the long one,
  `level.rs` for the effort, `crates/openctrl/src/services.rs` for connecting. For the decisions: `decisions.rs` in the same crate for
  the services, `crates/openctrl/src/decisions.rs` for the keys, the sources and what you hear if one does not work.
- To add a service or an agent: [Extending openctrl](../developers/extending.md).
