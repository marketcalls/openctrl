# First five minutes

**In short:** choose an AI or skip that, allow three things on a Mac, then press Option + Space (Mac) or Alt + Space (Windows), type
`open calculator`, and press Return. **Esc twice stops openctrl at any moment.**

This page goes through the first start as the windows show it, then through five commands that need no AI, and one that does.
openctrl has to be installed already, see [Install and update](install-and-update.md).

## The first start

The window is called "Welcome to openctrl". In its corner it counts the steps: "1 of 3" on a Mac, "1 of 2" on Windows, which has no
page for permissions. The last page has no number.

### Step 1: "Which AI should openctrl use?"

It says "You can change this at any time." There are two choices:

| Choice | What the window says | Take it if |
|---|---|---|
| "Your own agent" (chosen at first) | "openctrl uses the Claude Code, Codex, Antigravity or OpenCode that you have. You need no API key." | One of these programs is on your computer |
| "API key" | "Any service, or a model on your own computer." | You have a key of an AI service, or run a model yourself |

- "Continue" leads to the page for your choice.
- "Try it without AI first" skips it. Simple commands work without an AI, and you can choose one later in the settings.

An API key is a long password that an AI service gives you for programs. Which AI fits you: [Choosing your AI](choosing-your-ai.md).

### Step 2: connect it

| | "Connect your own agent" | "Connect with your API key" |
|---|---|---|
| Below the title | "It only thinks. What it wants to do goes through the same safety rules as everything else." | "openctrl tells you once a day has cost $5.00, and goes on. You can set a limit in the settings." |
| "Service" | The agent that was found on your computer is chosen already | Choose the company, such as OpenRouter, or "Another service" |
| Then | "Sign-in" says whether you are signed in there. If not, sign in in that program. openctrl looks again every 4 seconds | Paste the key into the field "API key", and click "Connect". It is kept only if the service accepts it |
| "Model" | One is chosen already, and you can change it | The same |

"Continue" appears only when it works. "Back" leads to step 1, where you can still choose "Try it without AI first".

With an own agent, openctrl knows no price and holds no daily limit. Your plan with that company pays. OpenCode is different: it
uses the services that you connected there, and one of them may cost money.

### Step 3, only on a Mac: "Allow openctrl to work"

It says "You can take this back in System Settings at any time." and has three rows. The next one that is missing stands out.

| Row | Why | In System Settings, Privacy & Security |
|---|---|---|
| "Control other apps" | "So it can press buttons and type for you." | Accessibility |
| "Notice Esc and the mouse" | "So you can stop it at any moment, and speak while you hold a key." | Input Monitoring |
| "See the screen" | "So it can find things. openctrl has to be opened again after this one." | Screen Recording, or Screen & System Audio Recording |

1. Click "Allow". The right page of System Settings opens. For the first row, macOS asks a question first, and its button leads
   there.
2. Switch on openctrl in the list.
3. Come back. The row says "Allowed" after about a second.
4. After "See the screen", click "Open openctrl again". The first start then goes on where you were.

When all three are allowed, the button is "Continue". Before that, it is "I’ll do this later". You find the page again under
Settings, General, "Permissions". If everything was allowed before, this step does not appear.

### Last page: "Try your first command"

"These run on your computer, without AI and without cost."

| Row | What "Try it" writes into the bar |
|---|---|
| "Open the calculator" | `open Calculator`, with the name that your system uses for it |
| "Turn on dark mode" | `dark mode` |
| "Put two windows side by side" | `side by side` |

"Try it" closes this window and writes the words into the bar. **Nothing happens until you press Return.** Below stand the two
things to remember: "Open the bar" with its keys, and "Stop at any moment" with `esc esc` and "Or say “stop”. “Wait” pauses."

"Done" ends the first start. "Open settings" ends it and shows the settings.

### If you close the window early

It comes again at the next start of openctrl. If you have chosen an AI or skipped that, it goes on after that step.

## The bar

| | macOS | Windows |
|---|---|---|
| Open it, and close it again | Option + Space (⌥ Space) | Alt + Space |
| Or with the icon | In the menu bar, "Open openctrl" | Next to the clock, "Open openctrl" |
| Settings | Command + comma in the bar, or "Settings…" in that menu | Ctrl + comma in the bar, or "Settings…" in that menu |
| Do what stands there | Return | Enter |
| Close it | Esc | Esc |

If another app has these keys already, the bar says that they are "taken" and has the button "Choose different keys".

The bar opens on the display where the mouse pointer is, and you can drag it to another place. While you type, up to three
suggestions appear below it. One that needs no AI is marked "Instant". Choose with the arrow keys and press Return.

You can also speak. English, Spanish, Italian and Portuguese are understood without a download. Click the microphone in the bar, and
allow it when the system asks. Then the bar says "I’m listening. What should I do?". A pause starts what you said.
Everything about it: [Speaking](speaking.md).

## Five commands to try

They need no AI, no internet and no key. Type them, or say them in English.

### 1. `open calculator`

Opens the calculator. The bar says "Opened Calculator". Other apps open in the same way, and sites, too:
`open example.com`.

### 2. `dark mode`

The whole system becomes dark, and the bar says "Dark mode is on". `light mode` turns it back.

### 3. `side by side`

Open two windows first. The window in front goes to the left half of the screen, and the one behind it to the right half. The bar
says "The windows are side by side". With one window, it says "There is only one window. Open a second one first."

On a Mac, this needs the permission "Control other apps".

### 4. `show numbers`

Every button and field in the window in front gets a number. The bar asks "Which number?". Type or say `7`, and openctrl
clicks it. `right click 7` works, too. "Hide" or Esc takes the numbers away, and they go by themselves after 60 seconds.

On a Mac, this needs the permission "Control other apps".

### 5. `take a screenshot`

Saves a picture of the whole screen, without openctrl, password managers and what you hid. With several displays, a Mac saves
one picture for each, and Windows one picture with all of them. The bar says where it is, such as "The screenshot is in
Desktop". On a Mac that is the folder where macOS saves its own, at first the Desktop. On Windows it is the folder Screenshots.
`open the screenshot` shows it.

On a Mac, this needs the permission "See the screen".

All commands of this kind: [Everything you can say](everything-you-can-say.md), and as a list for programs
[Commands](../reference/commands.md).

## One command with an AI

Open a page with a longer text in your browser. Then open the bar and type:

```
what does this page say about the price?
```

openctrl shows the AI what is in the window and puts the answer into the bar.

Then try something that does a few steps and that you can undo, such as:

```
make a folder called Test on the desktop
```

While it works, the bar shows the step and how many there are, such as "2 of 4". A click on that opens the list. You can go on
speaking or typing: "Say “stop”, or what to change".

At the end, the bar says what was done. If that took more than one step, the list is still there, as "4 of 4". Say "show steps", or
click on it. If you went to another window meanwhile, say "show it", or click on "Show it": the window in which it ended comes back.

**Without an AI,** the bar says "This needs an AI" and has the button "Choose an AI". If you have one of the four agents, you can
also type `use Claude Code`, or the name of yours.

**What an AI sees:** what is on the part of the screen that it works with. Keys, tokens, ID and card numbers that openctrl
recognizes are covered first. See [Privacy](privacy.md).

## How to stop

| What you do | What happens |
|---|---|
| Press **Esc twice** within 0.6 seconds, in any app | It stops. What is done stays done |
| Click "Stop" in the bar | It stops |
| Say or type `stop`, `cancel`, `abort`, `halt` or `enough` | It stops |
| Say or type `wait`, `pause` or `hold on` | It pauses, and the bar says "Your turn". `go on`, `continue` or "Resume" goes on |
| Move the mouse | Nothing. It goes on working |
| Click into another window, or type there | It does not go on there. Once your hands rest, it brings its own window back and works in that |

- openctrl looks for the stop sign before every single click and key.
- **What was sent cannot be called back.** That is true for a message, and also for a key press that is already on its way when
  another window jumps to the front.
- On a Mac, Esc is noticed only with the permission "Notice Esc and the mouse". Without it, no task with an AI and no saved task
  starts, and the bar says "I could not notice when you press Esc". The five commands above still work.
- On Windows, Esc is not noticed while a window that runs as administrator is in front.
- While your computer plays sound, openctrl hears only words such as "stop", "wait" and "quieter", so that a video cannot give it
  commands.

## When it asks

openctrl does what you say without asking again. That is YOLO mode, and it is on at first. If you want one question before something
counts, say "safe mode". "YOLO mode" brings you back. Both also stand in the settings, on the page "Safety".

In safe mode, openctrl asks before it sends, pays, deletes or changes who has access, and about nothing else. The question has
buttons and says what will happen, such as "Send this message to Sam?". Return takes the main button, and Esc means no.

By voice, say "yes" or "no". If your computer plays sound, the bar says "yes 47" or another number. Say it as well, so that a
yes in a film does not count for you. More about it: [Safety](safety.md).

## Where to go next

| You want to | Read |
|---|---|
| Choose or change the AI | [Choosing your AI](choosing-your-ai.md) |
| Speak instead of typing | [Speaking](speaking.md) |
| See everything you can say | [Everything you can say](everything-you-can-say.md) |
| Have a presentation made | [Presentations](presentations.md) |
| Give it a longer job | [Whole jobs](whole-jobs.md) |
| Know what every switch does | [Settings](settings.md) |
| Let your coding agent use openctrl | [MCP](mcp.md) |
| Find out why something does not work | [When something does not work](troubleshooting.md) |
