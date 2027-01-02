<p align="center">
  <img src="assets/logo/openctrl.svg" width="112" alt="openctrl logo: a pointer that moves in quick steps">
</p>

<h1 align="center">openctrl</h1>

<p align="center">
  <strong>Say what you want done, and your computer does it.</strong><br>
  openctrl clicks and types for you, in the apps you already use.<br>
  Free and open source, for Mac and Windows. Linux is planned.
</p>

<p align="center">
  <a href="https://github.com/marketcalls/openctrl/releases/latest"><strong>Download</strong></a>
  &nbsp;·&nbsp; <a href="docs/guide/start-here.md">Start here</a>
  &nbsp;·&nbsp; <a href="docs/guide/everything-you-can-say.md">Everything you can say</a>
  &nbsp;·&nbsp; <a href="docs/README.md">Documentation</a>
  &nbsp;·&nbsp; <a href="docs/CHANGELOG.md">What is new</a>
</p>

<p align="center">
  <a href="https://github.com/marketcalls/openctrl/tree/stats"><img src="https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Fmarketcalls%2Fopenctrl%2Fstats%2Fbadges%2Fdownloads.json" alt="Downloads"></a>
  <a href="https://github.com/marketcalls/openctrl/tree/stats"><img src="https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Fmarketcalls%2Fopenctrl%2Fstats%2Fbadges%2Fdownloads-month.json" alt="Downloads in the last 30 days"></a>
</p>

> **This is an early version.** 0.3.0 works, but nobody has measured yet how often it gets things right. Watch it at first, and
> start with things that you can undo. On Windows, some things that work on the Mac
> [still need a repair](docs/audit/windows/README.md).

## What it can do

- **Work your apps:** open them, click, type, fill in forms, move files and arrange windows
- **Listen to you:** just talk. Your voice becomes text on your own computer, unless you choose a cloud service
- **Come when you call:** switch on its name in the settings, and say "Hey openctrl". You need no key and no mouse
- **Start early:** it opens the app that you name while you are still speaking. It presses and sends nothing before you finish
- **Do simple things at once:** "open calculator", "dark mode" or "18 percent of 2,450" need no AI and cost nothing
- **Answer questions** about what is on your screen, and draw on the screen to show you what it means
- **Write messages,** or chat with somebody until something is agreed, if you ask for exactly that
- **Make presentations:** "make a presentation with eight slides about water". [New after 0.3.0](docs/guide/presentations.md)
- **Build small programs and games,** and open them for you
- **Tell you what is said in a video,** if you ask. It never listens to a call
- **Remember what worked:** say the same thing a third time, and it often needs no AI any more

The longer jobs are new, and few people have tried them. [What to expect](docs/guide/whole-jobs.md)

## Five things to try

1. **"Open calculator"**
2. **"Side by side"** puts two windows next to each other
3. **"Show numbers"** gives every button a number. Say the number, and openctrl clicks it
4. **"What does this page say about the price?"**
5. **"Make a folder called Test on the desktop"**

The first three need no AI. To begin, press **Option + Space** on a Mac or **Alt + Space** on Windows. Then talk or type.

## How to stop it

- **Stop:** press **Esc twice**, or say **"stop"**
- **Pause:** say **"wait"**, and **"go on"** when it may continue. Moving the mouse changes nothing. If you
  click into another window, openctrl does not go on there. It brings its own back once your hands rest
- **Take it back:** say **"undo that"**. A message that was sent stays sent

openctrl does what you say without asking again, and leaves out what you did not ask for. Would you like a question before it pays,
deletes or sends? Switch that on in the settings, under Safety. [More about safety](docs/guide/safety.md)

## Install

[Download the newest version](https://github.com/marketcalls/openctrl/releases/latest), then:

| | You need | Do this |
|---|---|---|
| **Mac** | Apple Silicon, macOS 14 or later | Open the file that ends in `.dmg`, and pull openctrl into Applications |
| **Windows** | Windows 10 or 11, 64 bit | Open the file that ends in `setup.exe`. If Windows says that it protected your PC, choose **More info**, then **Run anyway**. It does not know openctrl yet |

The first start helps you with the rest. [Help with installing](docs/guide/install-and-update.md) ·
[When something does not work](docs/guide/troubleshooting.md)

## Choose your AI

- **One that you already have:** Claude Code, Codex, Antigravity or OpenCode. You need no key
- **Any service with your own key:** openctrl knows about 90 of them by name
- **A model on your own computer:** then nothing goes out to an AI
- **None at all:** the simple commands work without one

Your AI can decide everything alone, and that is the standard. With a key from Google, OpenAI or OpenRouter, a small and quick model
can help it to pick buttons, so that clicks begin sooner. [Who decides](docs/guide/choosing-your-ai.md#who-decides)

It also works the other way round. Your coding agent can use openctrl to work the apps on your screen, through
[MCP](docs/guide/mcp.md). openctrl then does what the agent sends, without asking you, unless you choose
[safe mode](docs/guide/safety.md#yolo-mode-and-safe-mode).
[Help with choosing](docs/guide/choosing-your-ai.md)

## Your privacy

What is on your screen goes only to the AI that you chose, and only while a task needs it. Passwords, keys and card numbers that
openctrl recognizes are covered first. It cannot recognize everything that is private. There is no account, and openctrl reports
nothing about you. We only see how often each file was downloaded. [All the details](docs/guide/privacy.md)

## What comes next

1. **Coming with 0.4.0:** take, mark and find [pictures](docs/guide/pictures.md), and record and cut [videos](docs/guide/videos.md), by
   voice and with the mouse
2. A full [benchmark](docs/benchmarks/README.md) that anyone can run, and repairs of what it shows.
   [What was measured so far](docs/benchmarks/0.3.0.md) is little
3. Linux
4. Spoken replies, and more languages for the commands without AI
5. Skills, files, the calendar and the browser

[All features and their stages](docs/design/feature-coverage.md)

## For developers

openctrl is written in Rust, with a native interface. Read [how it works](docs/developers/how-it-works.md) and
[building and testing](docs/developers/building-and-testing.md). Coding agents begin with [AGENTS.md](AGENTS.md).

Something is wrong, or missing? [Tell us](https://github.com/marketcalls/openctrl/issues).

## Who makes it

openctrl is part of the **Openflare Technologies Ecosystem**, created by **Rajandran R** and developed and maintained by
**Openflare Technologies**. Website: [openflare.in](https://openflare.in)

## License

[Apache License 2.0](LICENSE)
