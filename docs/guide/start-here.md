# Start here

openctrl is a desktop app for macOS and Windows. You say or type what you want done, and it does that in the apps on your
computer: it opens them, clicks, types and reads what comes back. Simple commands run on your computer alone. For everything
else it asks an AI that you choose.

- **New here?** Read [Install and update](install-and-update.md), then [First five minutes](first-five-minutes.md).
- **You want your coding agent to work your apps?** Read [MCP](mcp.md).
- **You want to change openctrl itself?** Read [How it works](../developers/how-it-works.md).

These pages are about version 0.3.0.

## What it runs on

| System | In 0.3.0 |
|---|---|
| Mac with Apple Silicon, macOS 14 or later | Yes |
| Mac with an Intel processor | No, there is no package for it |
| Windows 10 and 11, 64 bit | Yes |
| Linux | Not yet. The core is tested there, but there is no app |

openctrl costs nothing. The AI that you choose may cost something, see [Choosing your AI](choosing-your-ai.md).

## How it looks

openctrl has no window that is always open. It has three parts:

| Part | Where | What for |
|---|---|---|
| The icon | macOS: in the menu bar. Windows: next to the clock | Its menu has "Open openctrl", "Settings…", "Check for updates…" and "Quit openctrl" |
| The bar | Opens in front of your apps with Option + Space (macOS) or Alt + Space (Windows) | You type or speak there, and see what openctrl does |
| The settings | Its own window with eight pages | See [Settings, one by one](settings.md) |

On a Mac there is no icon in the Dock.

## What it can do

| What | Example | Needs an AI | More |
|---|---|---|---|
| Open and close apps, open sites | "open calculator", "go to example.com" | No | [Everything you can say](everything-you-can-say.md) |
| Click, type and press keys | "click Save", "type hello", "press enter", "show numbers" | No | [Everything you can say](everything-you-can-say.md) |
| Arrange windows | "side by side", "maximize" | No | [Everything you can say](everything-you-can-say.md) |
| Sound, display and dark mode | "volume 40", "darker", "dark mode" | No | [Everything you can say](everything-you-can-say.md) |
| Take screenshots | "take a screenshot" | No | [Everything you can say](everything-you-can-say.md) |
| Take a picture, mark it and hide things in it. Comes with 0.4.0 | "take a picture", "put a red arrow on Save" | No | [Pictures](pictures.md) |
| Record the screen or your voice, and cut it. Comes with 0.4.0 | "record this window with my voice" | No | [Videos](videos.md) |
| Tasks with several steps, also across apps | "Reply to the last mail that Thursday works" | Yes | [Everything you can say](everything-you-can-say.md) |
| Answer questions about what is on the screen | "What does this error mean?" | Yes | [Everything you can say](everything-you-can-say.md) |
| Make a presentation and change it | "Make a presentation with eight slides about water" | Yes | [Presentations](presentations.md) |
| Write small programs and pages, draw, wait for something, chat until something is agreed | "Write a small page with a timer" | Yes | [Whole jobs](whole-jobs.md) |
| Do a task again that worked twice for the same words | The same sentence as before | No | [Saved tasks](saved-tasks.md) |
| Type what you say into any text field | Hold a key and speak | No | [Speaking](speaking.md) |
| Let a coding agent work your apps | You ask in the agent, not in openctrl | The agent is the AI | [MCP](mcp.md) |

The wordings without an AI are English. In Indian languages a few of them work, too. If no AI is set and a command needs one, the
bar says "This needs an AI" and has the button "Choose an AI".

Speech becomes text on your own computer. English, Spanish, Italian and Portuguese come with the app. Other languages need one
download. A speech service on the internet, Sarvam, is a choice in the settings and never the first one.

## What it cannot do yet

- **It waits for its name only if you want that.** "Hey openctrl" opens the bar once you switch on "Listen for its name" under
  "Speech". Until then you open it with keys or with the icon. It has not been tried with many voices yet.
- **It does not notice by itself which language you speak,** as long as speech is recognized on your computer. You choose one in
  the settings. Only the speech service Sarvam has the choice "Whatever you speak".
- **It does not speak.** Answers are shown as text.
- **It does not work windows that run as administrator on Windows.** Windows keeps other apps out of them.
- **It cannot call back a key press that is already on its way** when another window jumps to the front at that moment. openctrl
  checks before every single key and click, but not after it was sent.
- **Drawing is limited.** It cannot see well what is on the sheet already.
- **Of a drawing, a video timeline or a game it has only the picture.** What is inside has no names that openctrl could read.
- **Hiding openctrl while you share your screen works on Windows only.**
- **An AI cannot take your pictures or record for you.** The editor, the library and recordings are for you alone. Not even a coding
  agent gets them. It can only ask for a screenshot of an app.

**Hardly tried yet.** Conversations, writing software, long waits, drawings and video editing are built and tested with made-up
apps. Few or none of them were tried with a real AI on a real screen before 0.3.0. The same is true for OpenCode, and for most
services that need a key. Watch openctrl when you use them. Pictures and videos are new in 0.4.0, and so far they were tried
[with little that is real](videos.md).

**Not measured yet.** 0.3.0 came out without the full benchmark, so nobody knows yet how often it does the right thing and how
long that takes. What was measured, with all failures, is in [Benchmark of 0.3.0](../benchmarks/0.3.0.md). Anyone can run it, see
[the benchmark](../benchmarks/README.md).

## Where it stays out

openctrl types and presses nothing in these places, whoever asks, and most of them it does not even open or read. You can add more
under Safety in the settings, but you cannot take one of these away:

- password managers and apps that show sign-in codes,
- wallets, banks, investing, payment and crypto, as apps and as sites,
- the windows in which the system asks for a password or a permission.

Mail, messaging apps and terminals are open to you like any other app. In version 0.1.0 the encrypted ones ask once, and terminals
are closed. All rules and the exact limits are in [Safety](safety.md).

## Before you begin: three things to know

1. **It can make mistakes.** Start with things that you can undo. Pressing Esc twice or saying "stop" stops it, and "wait" holds it.
2. **It does what you say without asking again,** also if it heard you wrong. What you did not ask for is left out. If you want a
   question before it pays, deletes or sends something, switch that on in the settings, on the page "Safety". In version 0.1.0 it
   is on at first.
3. **What it sees goes to the AI that you chose.** Keys, tokens, ID and card numbers that openctrl recognizes are masked first.
   See [Privacy](privacy.md).

## Two ways to use it

```
 You ask in openctrl                       You ask in your coding agent
        |                                           |
        |  thinks with the AI that you chose        |  the agent thinks
        |                                           |  and calls openctrl through MCP
        +---------------------+---------------------+
                              v
                  the safety rules of openctrl
                              v
                          your apps
```

| | You ask in openctrl | You ask in your coding agent |
|---|---|---|
| What thinks | Claude Code, Codex, Antigravity or OpenCode on your computer, an API key, or a model on your computer | The agent that you use already |
| Where to set it up | Settings, "Your AI" | Settings, "MCP". It is off at first |
| Who judges every click | openctrl | openctrl. It cannot judge what the agent does with its own tools |
| Read more | [Choosing your AI](choosing-your-ai.md) | [MCP](mcp.md) |

You can use both. The switch for MCP changes nothing about your own AI.

## Words that these pages use

| Word | What it means here |
|---|---|
| Bar | The small window where you type or speak, and where openctrl shows what it does |
| AI | A model that reads text and pictures and decides the next steps |
| Service | A company or a program that runs AI models, such as Anthropic, or Ollama on your own computer |
| Coding agent, or agent | A program that works with an AI by itself: Claude Code, Codex, Antigravity, OpenCode |
| API key | A long secret text from a service. Whoever has it can use the service, and you pay for that |
| Model | One of several AIs that a service offers |
| Effort | How long the AI thinks before it answers |
| Step | One thing that openctrl does, such as one click |
| Task | Everything between your sentence and the end of the work |
| Saved task | The steps of a task that worked, kept so that it can run again without an AI |
| MCP | An open standard with which an agent uses the tools of another program. openctrl is such a program for it |
| Permission | A switch in the system that lets an app do something, such as seeing the screen |
| Key store | The place where the system keeps passwords: Keychain on a Mac, Credential Manager on Windows |

## Which page to read next

| You want to | Read |
|---|---|
| install, update or remove openctrl, or check a download | [Install and update](install-and-update.md) |
| get through the first start and try something | [First five minutes](first-five-minutes.md) |
| talk to it, dictate, or choose a language | [Speaking](speaking.md) |
| know which sentences work, with and without an AI | [Everything you can say](everything-you-can-say.md) |
| connect an AI, or know what it costs | [Choosing your AI](choosing-your-ai.md) |
| connect Claude Code, Codex or another app with MCP | [MCP](mcp.md) |
| let it make a presentation | [Presentations](presentations.md) |
| let it write, draw, wait or chat | [Whole jobs](whole-jobs.md) |
| look at what it remembers | [Saved tasks](saved-tasks.md) |
| know what it asks, refuses and never touches | [Safety](safety.md) |
| know what leaves your computer | [Privacy](privacy.md) |
| repair something | [When something does not work](troubleshooting.md) |
| know what a switch does | [Settings, one by one](settings.md) |

**For coding agents and for looking things up**

| You need | Read |
|---|---|
| the tools of the MCP server, with parameters and answers | [Tools](../reference/tools.md) |
| every step that a list of steps can hold | [Steps](../reference/steps.md) |
| how keys are written, and which kinds of controls there are | [Keys and controls](../reference/keys-and-controls.md) |
| every key of the settings file | [The settings file](../reference/settings-file.md) |
| every sentence that works without an AI | [Commands](../reference/commands.md) |
| what a message means and what to do | [Messages](../reference/messages.md) |
| the options of the program | [Command line](../reference/command-line.md) |

**For whoever changes the code**

| You want to | Read |
|---|---|
| know the parts and the way from a word to a click | [How it works](../developers/how-it-works.md) |
| know how a step is judged, or add a rule | [The safety rules](../developers/safety-rules.md) |
| know where the time goes | [Speed](../developers/speed.md) |
| build it and run the tests | [Building and testing](../developers/building-and-testing.md) |
| add a system, an AI or an agent | [Extending](../developers/extending.md) |
| know how a version is built, signed and loaded | [Release and update](../developers/release-and-update.md) |

## When something is wrong

Look at [When something does not work](troubleshooting.md) first. Everybody can report a fault at
<https://github.com/marketcalls/openctrl/issues>. Leave out names, addresses, keys and anything else that is private, because
everybody can read what stands there.
