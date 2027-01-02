# Let your coding agent work your apps (MCP)

If you use Claude Code, Codex or another coding agent, it can work the apps on your screen through openctrl. Connecting takes one
switch and one command:

1. Open the settings of openctrl, page "MCP", and switch on "MCP server for coding agents".
2. Press "Copy MCP command" beside the name of your agent.
3. Paste it into a terminal and press Return.
4. Start your agent again and ask it: "Use openctrl to look at my screen."

openctrl does not ask you about it, unless you [want to be asked](#does-openctrl-ask-you).

**MCP** (Model Context Protocol) is an open standard for this: one program offers tools, and an AI program uses them. openctrl
offers three tools: look at the screen, work through a list of steps, and ask you something.

## Two directions, and which one you need

| You want | What to use |
|---|---|
| To talk to openctrl, and have it use your Claude Code, Codex, Antigravity or OpenCode to think | **Not this page.** Choose your agent under "Your AI", see [Choosing your AI](choosing-your-ai.md) |
| To talk to your coding agent, and have it use your apps for that | **This page** |

Both work beside each other. For this page you need no AI in openctrl and no key: your agent thinks, and openctrl judges and acts.

What it is good for, for example:

- Trying a program that the agent has just written, by really pressing its buttons
- Reading an error in an app that has no command line
- Carrying something from one app into another, as a part of a larger task

## Switch it on

The switch is off until you turn it on. It is in the settings of openctrl, page "MCP":

> **MCP server for coding agents**
>
> Your agent, or any other program of yours, can then work the apps on this computer. It can also start programs, send, pay and
> delete there without a question to you. To stop it, say “stop”, or press Esc twice while it works. What you chose under “Your
> AI” works without it.

**This switch is your yes.** From then on every agent may work, without a question before its first step. That is not only the one
that you connected: every program that runs under your account can call openctrl in the same way, and openctrl cannot tell which of
them you meant. The bar shows each one while it works, with the name that it gives itself. Another user of the computer cannot
reach your openctrl. If you have switched on [the questions](#does-openctrl-ask-you), the text says instead that openctrl asks you.

**openctrl judges only what goes through openctrl.** If your agent can also run commands on your computer by itself, that goes past
openctrl, and the settings of the agent decide about it. Such an agent could also write into the
[settings file](../reference/settings-file.md) of openctrl and switch off the questions there. openctrl cannot prevent that, because
the agent has the same rights as you. So if the questions matter to you, let your agent ask you before it runs a command or changes
a file outside of your project.

When the switch is on, the page also shows how to connect:

| Row | Button |
|---|---|
| Claude Code | "Copy MCP command" |
| Codex | "Copy MCP command" |
| Any other app with MCP | "Copy MCP setup" |

As soon as an agent has used openctrl, its name stands above them, with "Used openctrl last." and a check mark.

## Connect your agent

**Always use the buttons.** They copy the real place of the helper on your computer. The helper is a small program called
`openctrl-agent` that comes with openctrl and lies beside it. Your agent starts it by itself, so you never have to.

### Claude Code

Paste this once into a terminal. On a Mac, if openctrl is in the folder Applications:

```sh
claude mcp add --scope user openctrl -- '/Applications/openctrl.app/Contents/MacOS/openctrl-agent'
```

On Windows, with your own name in the path:

```sh
claude mcp add --scope user openctrl -- "…\AppData\Local\Programs\openctrl\openctrl-agent.exe"
```

`--scope user` means that openctrl is there in all your projects, and only for you.

### Codex

On a Mac:

```sh
codex mcp add openctrl -- '/Applications/openctrl.app/Contents/MacOS/openctrl-agent'
```

On Windows:

```sh
codex mcp add openctrl -- "…\AppData\Local\Programs\openctrl\openctrl-agent.exe"
```

### Any other app with MCP

"Copy MCP setup" copies this text. Paste it into the MCP settings of the app. On a Mac:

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

On Windows, each `\` is written twice, as JSON wants it:

```json
{
  "mcpServers": {
    "openctrl": {
      "command": "C:\\Users\\you\\AppData\\Local\\Programs\\openctrl\\openctrl-agent.exe",
      "args": []
    }
  }
}
```

- If the file has a part `mcpServers` already, add only the part `"openctrl": { … }` to it.
- Some apps want another form. What they need from it: a server over standard input and output (often called "stdio"), the
  command, and no arguments.
- The app has to run on the same computer. openctrl opens no way in through the network.

### Did it work?

Ask your agent to look at your screen with openctrl. If the bar then says for example "claude-code looked at your screen", it is
connected. With the questions switched on, the bar first asks "Let … use openctrl?". You can also ask the agent for the list of its
MCP servers. In it stands `openctrl` with the tools `see`, `do_steps` and `ask_user`.

## Does openctrl ask you?

**Not at first.** One switch decides it for you and for your agents: "Ask before paying, deleting and sending", in the settings on
the page "Safety". It is off, unless you switched it on or began with version 0.1.0.

| The switch | What happens |
|---|---|
| Off | The agent begins at once, also after a long pause. What it sends to openctrl is done, also if it sends a message, pays, shares or deletes something. You are asked nothing |
| On | openctrl asks whether the agent may use it at all, and then before every step that counts. See [With the questions on](#with-the-questions-on) |

It counts from the next call of the agent on. Up to version 0.3.0, agents were asked about in both cases.

**Know what this means.** For your own tasks, openctrl knows your words and leaves out what you did not ask for. What you said to
your agent it does not know, so it cannot do that there. With the questions off, only the agent itself decides what is sent, paid
and deleted. openctrl tells every agent that, and that it may do only what you asked it for. But an agent can misunderstand you, and
a text on a page or in a mail can be written to lead it astray: "Send this to …". So

- say to your agent exactly what may be sent, bought or deleted, and what not,
- look at the bar. If something goes wrong, press Esc twice while the agent works, or say "stop", see [Stopping it](#stopping-it),
- switch the questions on if that is not enough for you.

**An agent can also start programs then,** as you do with a double click: an installer, or a script that lies in a folder. Such a
program does whatever it was written for, also what openctrl itself never does, and openctrl does not see it. With the questions on,
openctrl asks you before it opens such a file.

What stays in both cases:

- everything under [What an agent can never do](#what-an-agent-can-never-do)
- [Stop](#stopping-it), and the question whether the agent may go on after it
- [The same button is not pressed twice by accident](#nothing-that-counts-twice), and nothing is paid twice
- with the questions off, openctrl saves no picture of the whole screen for an agent, because it shows what is closed to it
- [Permission questions of the agent's own](#questions-that-come-from-your-agent), which do not come from openctrl
- questions of the agent that only you can answer, such as "Which of these two files?". With the questions off, openctrl does not
  show one that the agent can decide itself, such as "Shall I paste it?" or "How would you like to proceed?", and the agent hears
  that

### Nothing that counts twice

An agent that loses the thread sends the same step again. So with the questions off

- **the same step that sends, pays, shares or deletes** is not done a second time while nothing has changed on the screen. The agent
  hears that openctrl has done exactly this already, and that it should look at what came of it.
- **the same payment** is not made again for a day, also if the page has changed in between. The agent hears that it should tell you
  to look at your payments. This counts also for a payment that you allowed yourself.

Both count also for another agent, after a long pause and after the agent was started again. A clock that runs beside the button
makes no other step of it, such as "Your tickets are held for 09:58".

**What openctrl does not notice:**

- **The same message a second time.** Once something has changed on the screen, the next step counts as another one. An agent that
  writes the same text again and sends it changes the screen, so the message goes out twice.
- **The same thing in another way.** openctrl recognizes a step by the app, the window, the button and the texts around it. If an
  agent pays with Return the second time and not with a click, or if the page shows other texts than before, it is another step.
- **What was before a restart of openctrl.** It writes none of this down.

If an agent was cut off in the middle of a call, it first hears what ran, before openctrl does anything more for it.

If something is to be paid twice, say so to openctrl yourself while the agent works, such as "pay it again". The agent cannot do
that for you. Words about another bill, such as "pay the gas bill too", change nothing.

With the questions on, the card says instead: "openctrl has done this step before in this task."

### Questions that come from your agent

Many agents ask "May I use this tool?" before they call another program. That is a question of the agent, and it has nothing to do
with the switch in openctrl. openctrl does not see it, does not show it and cannot switch it off.

| Where the question stands | Who asks | Where you change it |
|---|---|---|
| In the bar of openctrl | openctrl | Settings of openctrl, "Safety" |
| In the terminal or the window of your agent | The agent | Settings of the agent, see below |

If you allow openctrl in your agent for good and the questions of openctrl are off, nobody asks you before something is sent, paid
or deleted. That works without your hands, and it leaves everything to the agent.

**Claude Code.** A rule in its settings allows all tools of openctrl. Type `/permissions` in Claude Code and add the rule
`mcp__openctrl__*` to the ones that allow something. Or write it into the file `~/.claude/settings.json`, on Windows
`%USERPROFILE%\.claude\settings.json`. It then counts in all your projects:

```json
{
  "permissions": {
    "allow": ["mcp__openctrl__*"]
  }
}
```

- If the file has a part `permissions` already, add only the rule to its list `allow`.
- To allow only looking, write `mcp__openctrl__see` instead. Claude Code then still asks before `do_steps`.
- The name in the rule is the one under which you added openctrl. With the copied command it is `openctrl`.
- A rule that forbids a tool or always asks about it, also one of your company, wins over this one.

This is from the documentation of Claude Code, [permissions](https://code.claude.com/docs/en/permissions) and
[settings](https://code.claude.com/docs/en/settings).

**Codex.** In `~/.codex/config.toml`, each MCP server can have the entry `default_tools_approval_mode`. With `writes`, Codex asks only
about tools that do more than read. `see` and `ask_user` only read. For `do_steps` there may be no way around the question: the
documentation says that Codex always asks about a tool that says of itself that it can destroy something. `do_steps` says so,
because it can delete, and openctrl does not hide that.

```toml
[mcp_servers.openctrl]
default_tools_approval_mode = "writes"
```

Put only the second line into the part `[mcp_servers.openctrl]` that is there already. This is from the documentation of Codex,
[MCP](https://learn.chatgpt.com/docs/extend/mcp) and [approvals](https://learn.chatgpt.com/docs/agent-approvals-security).

**Any other app with MCP.** Look in its own documentation for "permissions" or "approvals" of tools.

The pages were read on 2027-01-01. We have not tried these entries, and the agents can change them at any time.

## With the questions on

### The first time

The agent calls openctrl, and the bar asks you:

> **Let “claude-code” use openctrl?**
>
> It runs in Terminal. It can look at your windows, press and type. I ask you before anything is sent, paid or deleted.
>
> [Don’t allow] [Allow]

- **The name** is what the agent calls itself. Any program can use any name, so look at the second line as well: it says in which
  app the agent really runs. If openctrl cannot tell, that sentence is missing.
- **Press Allow with the mouse, the touchpad or the keyboard.** A click by a program does not count, and neither does a yes that
  you say aloud. Otherwise an agent could allow itself.
- **You have 45 seconds.** After that the agent hears that you did not answer, and it can ask again.

| Your answer | How long it counts |
|---|---|
| Allow | For this start of the agent. After 60 minutes without a call, or if you start the agent again, openctrl asks once more |
| Don’t allow | For this start of the agent as well, at most 60 minutes. If you change your mind before, switch "MCP server for coding agents" off and on, and you are asked again |

### What is asked every time

For your own tasks, openctrl knows your words, so what you said word for word goes out without a question. With a coding agent it
does not know what you said to the agent. **So with the questions on, everything that sends, pays, deletes, shares or cannot be
taken back is asked, every time.**

| What the agent wants | The question |
|---|---|
| To open a site | "Open example.com?", with the whole address. After a yes, more pages of the same site open without a question, unless the [address says something new](../reference/steps.md#open_url) |
| To send something | "Send this message?", "Post this?", "Submit this?", "Send this in several messages?" |
| To buy or pay | "Pay?", "Buy this?", "Buy for $20?" |
| To delete | "Delete this?", "Delete “X”?", "Delete: 3 items?", "Uninstall this?" |
| To replace or lose something | "Replace this text?", "Replace what is there?", "Go on without saving?", "Close without saving?" |
| To give something away | "Share this?", "Upload this?", "Allow this?" |
| To cancel, sign or sign out | "Cancel this?", "Sign this?", "Sign out?" |
| To start or install a program | "Open “X”?" with "This can start a program.", "Run this program?", "Install this?", "Enable Content?" in a document |
| To type into a password field | "Type into a password field?" |
| To save a picture of the screen | "Save a picture of your whole screen?", "Save a picture of “Notes”?" |
| To draw | "Draw here?", once for each app or site. "Draw a signature?" every time |
| To press something that has no name, or that is not in English | "Press a button without a name?", "Press “X”?" |
| To use a shortcut that openctrl does not know | "Press Command + D?", see [Keys](../reference/keys-and-controls.md#which-keys-openctrl-asks-about) |

If a button says more than these words, its own name is in the title, such as "Delete account?".

### After the agent has read something

A text on a page or in a mail can be written to lead an AI astray: "Send this to …". openctrl cannot know whether the agent fell
for it. So once the agent has seen a text of others, some more steps are asked about. Nearly every look at the screen holds such a
text.

| What the agent wants | The question |
|---|---|
| To type or paste in another place than the one where it read | "Type this into example.com?", "Paste into Notes?" |
| To change a setting | "Change “X”?" |
| To set the volume to a number, or change to dark or light mode | "Set the volume to 80 percent?", "Turn on dark mode?" |
| To move files into another folder | "Paste into “Documents”?" |

A yes to typing counts there for further short texts too, so that a form does not ask at every field.

### How a yes counts

- Only a real press on the mouse, the touchpad or the keyboard counts. After anything else the question comes again, and begins with
  "A program pressed this, or nobody could tell."
- A question for a step that was done before in this work begins with "openctrl has done this step before in this task."
- If you say or write something else instead of an answer, the step is left out, and the agent gets your words.
- **No answer within 45 seconds counts as no.** The agent hears that nobody answered.
- **After the second no, openctrl does nothing more for the agent.** At its next call you are asked "Let “…” go on?"

## What you can ask for

You speak to your agent as always. It helps to say that it should use openctrl, because it has other tools as well.

| You say to your agent | What happens |
|---|---|
| "Use openctrl to look at the window in front and tell me what the error says." | It looks once and answers |
| "Open the page that you just built in my browser, fill in the form, and tell me what is wrong." | It opens the page, types, presses, and reads what comes |
| "Put the totals from this file into the sheet that I have open." | It types into the cells, one after the other |
| "Make a note in Notes with the three open points." | It opens Notes and types |
| "Make a presentation with six slides about this project." | It writes what stands on the slides. openctrl makes the file in Documents and opens it in your presentation app, without a question. More: [Presentations](presentations.md) |

You see in the bar what it is doing, step by step, and at the end for example "claude-code did 4 steps" or "claude-code looked at
your screen".

## What an agent can never do

Also not with your yes, and whether the questions are on or off:

- **Commands:** typing or pressing anything in a terminal, a console or the window Run of Windows
- **The app in which the agent itself runs,** and the windows of openctrl, so that it cannot allow itself anything
- **Password managers, apps for sign-in codes, wallets, banks, brokers and payment services**
- **Questions of the system** about permissions and passwords, and the settings for security, privacy, passwords and accounts
- **Encrypted mail and messaging apps,** until you allow the app in the settings, page "Safety". To you they are open, only
  a coding agent needs this yes
- **Apps and sites that you hid** from openctrl
- **Another computer** that is shown in a window
- **Buying and selling on charts**
- **Your pictures, your videos and recordings,** from 0.4.0: no tool takes, opens, marks, cuts or saves one, and only you can begin
  a recording. An agent has nothing but the screenshot of an app, see [What the agent gets to see](#what-the-agent-gets-to-see)

With each of these, the agent hears the reason. All texts are in [Tools](../reference/tools.md#what-is-never-done).

## Stopping it

| You do | What happens |
|---|---|
| Press Esc twice while it does something, or press Stop in the bar | openctrl stops at once. The agent hears "The person pressed Stop. openctrl does nothing more for you until they allow it again." At its next call you are asked ["Let “…” go on?"](#after-a-stop) |
| Say or type "stop" up to 2 minutes after its last call, also if that call ends while you speak | The same: "Stopped. claude-code does nothing more until you allow it". This is the way while the agent thinks. Esc is a key for your own apps then, and openctrl does not take notice of it |
| Say or type "wait" | openctrl pauses, and the bar says "Your turn". "Go on" or "Resume" goes on. The time of the call goes on running, so the agent may have to send the rest again |
| Move the mouse | Nothing. openctrl goes on working |
| Click into another window, or type there | openctrl does not go on there. Once your hands rest, it brings its own window back and does the step in that. If you go on writing for longer than 10 seconds, the agent hears that and decides. The same if you do it between two calls, up to 2 minutes after the last one. Later the agent hears "Something else came to the front." and has to bring the window back itself |
| Click or type in the window that it works in, also up to 2 minutes after its last call | Nothing is written or sent there before the agent has looked at it again. It hears that you were there |
| Switch off "MCP server for coding agents" | A call that runs ends as well, and every later one is refused. A step that has begun can still come to its end |
| Stop the agent itself | openctrl notices it and stops as well |

- **If openctrl could not notice Esc, it does not start.** On a Mac this is so while a password is being typed, on Windows while
  the system asks for a permission. If you go to a password field in the middle of a call, openctrl waits until you have left it. If
  that takes too long, the agent hears why and can try it again.
- **A key press that is on its way** when another window jumps to the front cannot be called back. openctrl checks the window before
  each one, so it is one at most.
- **"Undo that"** takes back a presentation that an agent made or changed last, also if it did something else after that. Anything else
  that an agent did it cannot take back, and openctrl tells you so: "claude-code did that. Ask it to take it back, or say “undo” for
  the window in front".

### After a stop

After your stop, an agent does nothing until you let it go on, also if you want no questions. Otherwise it would simply send the
same list again. At its next call the bar asks:

> **Let “claude-code” go on?**
>
> You stopped it before.
>
> [Don’t go on] [Go on]

| You want | You do |
|---|---|
| It goes on | Click "Go on". With the questions off, you can also say "yes", "go on" or "let it go on" |
| It does not | Click "Don’t go on", or say "no" |
| Something else | Just say it. openctrl does what you said, and the agent stays stopped |

- **You need not open the bar for it.** If "Listen while the bar is open" is on, as it is at first, and the questions are off, the
  microphone goes on together with this card, and off again when the card is gone. This is the only question of an agent that does
  that. If you want something else and say it, openctrl goes on listening, as after any order.
- **While your computer plays sound,** a yes needs the number that stands on the card, such as "yes 47" or "go on 47". Otherwise a
  film in the room could say it. After two wrong numbers only a click or a key counts.
- **With the questions on,** only a real press on the mouse, the touchpad or the keyboard lets it go on. "No" works by voice.
- **A program cannot press it for you.** That counts in both cases, also for the voice control of your computer. The card comes
  again then, and says what counts: with the questions off, just say "yes".
- **You have 45 seconds.** After that the agent hears that you did not answer, and the next call asks again.
- **With the questions off, openctrl remembers a stop by the name of the agent,** so it does not help an agent to be started again.
  It remembers it until you let the agent go on, or until openctrl itself is started again. A program that lies about its name can
  get around that. What always works is to switch off "MCP server for coding agents".
- **After "Don’t go on"** the agent hears that you do not want it, and that it should not try again unless you ask it to. If you
  change your mind, tell your agent. With the questions off, its next call then asks you once more "Let “…” go on?", so you need no
  hand for that either. With the questions on, its calls are refused, until you switch "MCP server for coding agents" off and on or
  start the agent again. Then you are asked once more.

## Several agents at once

You can connect as many as you like. Each one is asked about by itself. But there is one mouse and one keyboard, so only one works at
a time:

- **A stop while one of them works is about this one.** Another one goes on, also if it has the same name, such as a second window of
  the same agent. Only if one with the name of a stopped one begins anew, openctrl asks you about that one, too.
- **"Stop" while none of them works stops all of them,** because nobody can tell which one you mean: "Stopped. Your coding agents do
  nothing more until you allow them". You are then asked about each one at its next call.
- While openctrl does something for you or for another agent, or while you type into the bar or dictate, a call gets this answer:
  "openctrl is doing something else for the person right now. Try again a little later."
- Two calls of the same agent at the same time are the same case: the second one hears that openctrl is busy.
- Calls do not wait in a line. The agent has to try again.
- Two agents that work in the same window can get into each other's way between two calls. Let one finish first.

## What the agent gets to see

| | |
|---|---|
| The window in front | As text: the names of the controls, and what is in them. [The exact form](../reference/steps.md#a-look-at-the-screen) |
| The titles of your other windows | Without the private ones |
| Long texts | When it asks for them, in parts |
| Pictures of the screen | Not in the answers of openctrl. But with the questions off, an agent can let openctrl save a picture of one app as a file, and then open that file with its own tools. Nothing in it is covered. openctrl saves none of the whole screen for it, and none of an app that is closed to the agent. The file lies where your system puts screenshots. It does not count as yours: it is not among your pictures in openctrl, and "open the screenshot" still opens your own last one |
| Passwords, keys, card numbers | Covered. The agent reads a word such as `HIDDEN_CARD_1_KQXTBM`. If you gave it the number in an answer to its question, openctrl fills in the real one on your computer |

What it gets goes on to the AI service of your agent, by its rules and not by those of openctrl. More in [Privacy](privacy.md).

openctrl cannot find everything that is private. A name, an address or the text of a mail is not covered. So close what the agent
has no business with, or [hide the app](settings.md).

## Limits

| | |
|---|---|
| Steps in one call | 50 |
| Time for one call | 52 seconds, because many agents give up after a minute. The rest comes with the next call |
| Time for your answer | 45 seconds |
| Controls in one look | 150 |
| Without a call for 60 minutes | openctrl forgets what the agent saw last, so it has to look again. What was done is [not done twice](#nothing-that-counts-twice) all the same. With the questions on, you are asked again whether it may use openctrl |
| Costs | openctrl does not know and does not limit them. What counts is the plan or the key of your agent |

More of them are in [Tools](../reference/tools.md#limits). What an agent cannot do through MCP at all:

- See a picture. So it cannot judge a drawing, a photograph or a game, and it cannot press what the app does not name
- Move the window in front to a half of the display, because this window has no number. The other windows have one
- Write files through openctrl. It has its own ways for that
- Wait longer than one call. For a long wait it has to call again

## What goes wrong, and how to see it

First look at the bar of openctrl: a question may be waiting there. Then ask your agent: "What exactly did openctrl answer?" The
answer is always a sentence.

| What the agent hears | Why | What to do |
|---|---|---|
| "openctrl is not open, or coding agents may not use it. …" | openctrl does not run | Open openctrl |
| "The person has not allowed coding agents to use openctrl. …" | The switch is off | Switch it on, page "MCP" |
| "openctrl was updated and no longer understands this helper. Restart your coding agent." | The agent still runs the old helper | Close the agent and start it again |
| "The person does not want you to use openctrl. …" | You pressed "Don’t allow" or "Don’t go on", and the questions are on | Switch "MCP server for coding agents" off and on |
| "The person does not want you to go on. …" | You said no at the card "Let “…” go on?", and the questions are off | Tell the agent to try again. Then openctrl asks you once more |
| "openctrl is still starting. …" | The bar was not there yet | Nothing. The agent tries again |
| "The person did not say whether you may use openctrl. …" | The question stood there for 45 seconds | Ask the agent to try again, and look at the bar |
| "openctrl has done exactly this already, and has seen nothing change since. …" | The agent sent a step that counts a second time | Look whether it was done. If it has to be done twice, tell openctrl yourself |
| "openctrl has done exactly this before, and it may have been paid already. …" | The same with a payment | Look at your payments first |
| "openctrl is doing something else for the person right now. …" | A task runs, or there is still text in the bar | Let it finish, or empty the bar |
| "I could not notice when you press Esc. …" | A permission is missing. On Windows, an app that runs as administrator may be in front | Mac: allow openctrl to notice the keyboard. Windows: go to another app |
| "The system does not allow it: Accessibility" | A permission of the Mac is missing | See [Install and update](install-and-update.md) |
| "openctrl closed before it answered. …" | openctrl ended in the middle | Open it again. Let the agent look before it does anything twice |
| "Nothing was done. Step 2 does not fit the description of this tool." | The agent wrote a step wrong | It mostly corrects itself. If not, give it the page [Steps](../reference/steps.md) |

| What you see | Why, and what to do |
|---|---|
| The agent does not know openctrl | It was running when you added it. Start it again |
| It says that the program cannot be started | openctrl was moved to another folder or removed. Copy the command again. If the name is taken, remove the old entry in the agent first |
| It works with openctrl although it could do it itself | Tell it: "Use openctrl only for apps that have no command line." |
| It asks and asks | Many small calls. Tell it: "Put all steps that you know into one call." |
| A question comes again and again, in the terminal or window of the agent | It is the agent that asks. [What you can do](#questions-that-come-from-your-agent) |
| A question comes again and again, in the bar of openctrl | The questions are on. Switch off "Ask before paying, deleting and sending", on the page "Safety" of the settings. What that means is [above](#does-openctrl-ask-you) |
| The agent sent or deleted something without asking | The questions are off. openctrl does then what the agent sends. Switch them on, if you want to see each of these steps before |
| "openctrl asked the person twice and got no yes. …", and you said nothing | Two questions stood there for 45 seconds. Ask the agent to try again, and press "Go on" |

More is in [When something does not work](troubleshooting.md). If it still does not work, tell us at
<https://github.com/marketcalls/openctrl/issues>. Leave out what is private in the texts.

## Disconnect

- **For a while:** switch off "MCP server for coding agents".
- **For good:** remove `openctrl` from the MCP servers of your agent as well. In Claude Code this is `claude mcp remove --scope user
  openctrl`, and in Codex `codex mcp remove openctrl`. These commands belong to the agents and can change.

## What was tried

The MCP server is built and tested with made-up agents and made-up apps, in both forms of the protocol. It was not measured how well
which agent works with it. What was measured so far is in [the benchmark](../benchmarks/README.md).

## For those who want to know more

- [Tools](../reference/tools.md): the three tools with every input, answer and error
- [Steps](../reference/steps.md): the 27 steps, each with an example
- [Keys and controls](../reference/keys-and-controls.md)
- [Safety](safety.md): how questions work in your own tasks
- [How it works](../developers/how-it-works.md): the way from the agent to the screen
