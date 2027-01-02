# When something does not work

Find what you see in the table, and try what stands there from the top down. Three things help most often:

1. **Read the card.** openctrl says what is missing, and often has a button for it. Every text is in
   [Messages](../reference/messages.md), with what to do.
2. **Look at the permissions** (Mac): Settings, General, "Permissions", "Show".
3. **Quit openctrl and open it again.** "Quit openctrl" is in the menu of its icon: in the menu bar on a Mac, next to the clock on
   Windows. Nothing you have set is lost.

To stop openctrl at any moment, press **Esc twice**. What was done stays done.

| What you see | Go to |
|---|---|
| Nothing happens when you press the shortcut | [No reaction to the shortcut](#no-reaction-to-the-shortcut) |
| You speak, and nothing happens | [It does not hear you](#it-does-not-hear-you) |
| It writes other words than you said | [It hears wrong words](#it-hears-wrong-words) |
| It works in the wrong place | [It works in the wrong window](#it-works-in-the-wrong-window) |
| It thinks for long, or says something about your AI | [The AI does not answer](#the-ai-does-not-answer) |
| It says that a permission is missing | [A permission is missing](#a-permission-is-missing) |
| It stops because of money or time | [A limit was reached](#a-limit-was-reached) |
| Claude Code, Codex, Antigravity or OpenCode is "not signed in" or "not on this computer" | [Your own agent does not work](#your-own-agent-does-not-work) |
| A coding agent cannot reach openctrl | [A coding agent cannot reach openctrl](#a-coding-agent-cannot-reach-openctrl) |
| An update fails | [An update fails](#an-update-fails) |
| Windows warns or refuses the installer | [Windows warns](#windows-warns) |
| It asks before everything | [It asks too often](#it-asks-too-often) |
| It leaves things out, gives up or says "done" too early | [It does too little](#it-does-too-little) |
| Something was done that you did not want | [It did something wrong](#it-did-something-wrong) |

## No reaction to the shortcut

The shortcut is Option + Space on a Mac and Alt + Space on Windows, unless you chose another one.

| Try | Why |
|---|---|
| 1. Look for the icon of openctrl in the menu bar, or next to the clock on Windows. Windows may hide it behind the small arrow | Without the icon, openctrl does not run. Open it. For the next time, switch on Settings, General, "Open at login" |
| 2. Click the icon, "Open openctrl" | If the bar opens now, only the keys are the problem |
| 3. Settings, General, "Open the bar": choose other keys | Another app may have these. At its start openctrl then says `Option + Space is taken` and has the button `Choose different keys` |
| 4. Look at the other display | The bar opens where the mouse pointer is |
| 5. Quit openctrl and open it again | |

The shortcuts that you can choose:

| macOS | Windows |
|---|---|
| Option + Space (at first) | Alt + Space (at first) |
| Control + Option + Space | Ctrl + Alt + Space |
| Shift + Option + Space | Alt + Shift + Space |
| Shift + Command + Space | Ctrl + Shift + Space |

If it says `openctrl is not installed yet`, you opened it inside the downloaded file. Drag it to Applications and open it there. If
it says `An older openctrl is still running`, quit that one first.

## It does not hear you

First see whether typing works. If it does, only speech is the problem, and the page Speech of the settings shows most reasons.

| What you see | What to do |
|---|---|
| `I can’t hear you` and `openctrl may not use the microphone yet.` | Click `Open the settings`, then "Allow" beside "Use the microphone". Mac: Privacy & Security, Microphone. Windows: Privacy & security, Microphone, also for desktop apps |
| `No microphone is connected.` | Connect one. If you had chosen a certain one, choose "Like the system" in Settings, Speech, "Microphone" |
| `Another app keeps the microphone for itself.` | Close that app. Windows lets one app take a microphone alone |
| `Nothing but silence comes from the microphone. Is it muted?` | Look at the switch of the headset or keyboard, then at "Microphone" in the settings |
| `Your computer plays sound, so I only hear words like “pause”, “quieter” and “next”` | Pause the sound, or hold the keys while you speak. Otherwise a film could give commands |
| `Another app uses the microphone, so I don’t listen.` | You are in a call. Hold the keys while you speak |
| `I can’t understand speech yet` | Your language needs a model that has to be loaded once, or Sarvam needs its key. Settings, Speech |
| `Until it works again, this computer understands you by itself.` | Sarvam does not work. The sentence before says why, such as a key that it does not take any more. You can go on speaking. See [Speaking](speaking.md#if-sarvam-does-not-work) |
| `I don’t listen here` | The caret is in a password field, or in an app that openctrl stays out of |
| `Your words have nowhere to go` | You held the key for dictation, and there is no text field with the caret. Click into one. To give a command, hold the shortcut instead |
| Nothing at all, without a word | See below |

If nothing at all happens:

1. **Is "Listen while the bar is open" on?** It is in Settings, Speech. With it, the bar says `I’m listening. What should I do?`.
2. **It stops listening by itself** after a minute without words, after you type, and when you close the bar. Click the microphone
   in the bar.
3. **Hold the shortcut, speak, and let go.** On a Mac this needs the permission "Notice Esc and the mouse". On Windows it does not
   work while a window that runs as administrator is in front.
4. **Wait for `Speak now`** or for the moving bars before you speak.
5. **"Start when you let go" is off?** Then your words wait in the bar until you press Return.

**"Hey openctrl" does nothing?**

1. **Is "Listen for its name" on?** It is in Settings, Speech, and off at first. Without it, openctrl hears nothing while its bar is
   closed, unless you hold a key.
2. **Does another app record?** In a call, openctrl does not listen for its name.
3. **Is a Bluetooth headset your only microphone?** Then openctrl waits for its name only if you choose the headset under
   "Microphone", because music sounds worse meanwhile.
4. **Say it as "open control",** close to the microphone. Noise behind your voice makes it harder.
5. **The bar opens, but nothing happens?** Then openctrl could not tell where your command began. Say it again, without the name.
6. **The bar leaves after a moment?** After its name it listens until 10 seconds pass without a word. Say the name again.

These keys type what you say into a text field. Choose one in Settings, Speech, "Speak into any text field":

| | At first | Others |
|---|---|---|
| macOS | Right Command | Right Option, Right Control |
| Windows | Right Ctrl | Ctrl + Alt + Space, Ctrl + Shift + Space |

## It hears wrong words

| Try | Why |
|---|---|
| 1. Look at the language in Settings, Speech | openctrl does not notice the language by itself. Only with Sarvam it does, for Indian languages and English |
| 2. Move the microphone closer, and choose the right one under "Microphone" | A microphone far away hears the room |
| 3. Say one thing, then pause | A pause starts what you said |
| 4. Add sites to "Sites you say often" | A name that sounds almost like one of them opens that one |
| 5. If you loaded a larger model, compare it with the one that came with openctrl: "Delete what was loaded" brings that one back. If you have not, "Load the larger model" may understand you better | The larger one is used as long as it is there. Only the packed one knows the names of your apps and has a sense for the end of a sentence |
| 6. For Hindi, Tamil and other Indian languages, also mixed with English, choose Sarvam | It needs a key of your own and costs money, and your voice then leaves the computer |

A wrong word is put right by voice: "replace five with six". If a name comes out wrong again and again, spell it: "replace Sara with
S A R A". `scratch that` takes out what you dictated last. More: [Speaking](speaking.md).

If it did not catch the end, nothing is started. Your words stand in the bar with the reason and `Your words are still here.`

## It works in the wrong window

openctrl works in the window that was in front when you called it.

1. **Press Esc twice.** What was done stays done.
2. **Click the right window, then open the bar.** With two windows of one app, name the title: "in the window Budget, …".
3. **Say the app:** "in the calendar, …".
4. **If you click into another window while it works,** it does not go on there. The bar says `Waiting until you are done there`. Once
   your hands rest, openctrl brings its own window back and goes on. If you need the screen for longer, say "wait".
5. **If something comes to the front by itself,** such as a call or a reminder, openctrl notices it, and the AI looks for a way
   around. If there is none, it says `{app} came to the front, so I did not go on.` Close that window, then say "go on". Switch such
   messages off for longer tasks.
6. **If it presses the wrong button,** say "show numbers" and then the number, or the exact words on the button: "click Save as".

One limit cannot be taken away: a key press that is already on its way when another window jumps to the front cannot be called back.

## The AI does not answer

A short trouble only shows a line such as `Your AI service does not answer. I try again in 5 seconds`. If a card comes, go by its
title:

| Card | What to do, in this order |
|---|---|
| `There is no internet connection` | Go online, then `Try again` |
| `Your AI service does not answer` | Open a page in the browser. In a hotel or train, sign in to the network first. A model on your own computer: is its program running? |
| `The key for your AI is missing`, `Your AI service did not accept the key` | Settings, Your AI: enter the key again, all of it |
| `Your AI service lets me ask nothing more` | Your credit or plan is used up. Look at your account with the service, or choose another AI |
| `Your AI service needs a pause` | Wait as long as it says |
| `The AI gave no answer that I can use`, `The reply of the AI broke off` | `Try again`. If it comes often, choose a larger model |
| `Your AI came to no end` | Choose less effort, or another model |
| `Your AI cannot read so much at once` | Say the rest as a new task, or choose a model that reads more. For a model on your own computer, set the "context length" to 32,000 or more |
| `I cannot use the AI that you chose` | The text says why: not signed in, an unknown model, a model that cannot use tools |

- **It is only slow?** More effort takes longer: say "set the effort to low". A larger model takes longer, too. With OpenRouter,
  services in the common format and models on your own computer, openctrl cannot choose the effort.
- **"Try again" goes on** where it stopped. It does not send, pay or delete anything a second time.
- **Without an AI,** short commands still work: "open calculator", "side by side", "click Save".
- **The settings still show the old AI** after you changed it by voice? They do if the page "Your AI" was open. Close and open it.

More: [Choosing your AI](choosing-your-ai.md#if-the-ai-does-not-answer).

## A permission is missing

**Mac.** Settings, General, "Permissions", "Show" lists the three:

| In openctrl | In the system settings, Privacy & Security | Without it |
|---|---|---|
| Control other apps | Accessibility | It cannot read, click or type |
| Notice Esc and the mouse | Input Monitoring | You could not stop it, so no task with an AI begins. Holding a key to speak does not work either |
| See the screen | Screen Recording, or Screen & System Audio Recording | No pictures for the AI, and no screenshots, pictures or videos |

If the switch is on and openctrl still says that something is missing:

1. After "See the screen", openctrl has to open again. Click `Open openctrl again`.
2. Switch it off and on again in the system settings.
3. Take openctrl out of that list with the minus sign, and allow it again. That helps if an older or self-built openctrl is meant
   there.
4. Ask openctrl itself what it may do: [Checking the permissions](../reference/command-line.md#checking-the-permissions-of-a-mac).

**`A password is being typed somewhere`,** although you type none: an app has taken the keyboard for itself and did not give it
back. Leave its password field, or quit that app. Until then your Mac keeps all keys from openctrl, also Esc.

**Windows** needs no permission. But it lets openctrl neither see nor work in a window that runs as administrator, on the lock
screen, and in the question whether an app may make changes. Start that app without administrator rights, or do this step yourself.

## A limit was reached

| Card | Limit | What to do |
|---|---|---|
| `This would cost more than you allowed` | $1 for one task, or your limit for a day, $5 at first | Say "go on": it may cost $1 more at most. Change the day in Settings, Your AI, "Daily limit" |
| `This takes longer than usual` | 30 calls of the AI in one task, 120 with the questions switched off | Look at what was done. If it goes the right way, say "go on" |
| `Your AI service lets me ask nothing more` | The limit of the service or of your plan | See the service, or choose another AI |

openctrl knows a price only for some services. If it knows none, there is no limit for a day, and the settings say so. With your
own agent the plan pays: openctrl knows no price and holds no limit.

## Your own agent does not work

openctrl starts the Claude Code, Codex, Antigravity or OpenCode that is on this computer. It never signs in for you and never reads
the sign-in.

1. **Open the agent itself once** and ask it something. What does not work there does not work here either.
2. **`{name} is not signed in`:** sign in there, then `Try again`.
3. **`{name} is not on this computer`:** install it. openctrl looks in the usual places and in the `PATH`. On Windows it also finds
   folders that were added to the `PATH` while it was running. An agent that is only in the Linux inside Windows (WSL) does not
   count, because openctrl cannot start it there: install it in Windows, too.
4. **`{name} does not switch its own tools off here`:** update the agent. openctrl uses it only without tools of its own.
5. **`This Codex does not know a setting that openctrl needs`:** it is older than 0.163.0. Type `codex update` in a terminal, and then
   `codex --version` to see whether it worked. Up to version 0.3.0, openctrl shows `Codex says: failed to load configuration` instead.
   If it stays, there are probably two of them on your computer, and openctrl takes the first one that it finds:
   [where it looks](choosing-your-ai.md#where-openctrl-looks-for-the-program).
6. **`{name} does not use a plan here`:** the agent is signed in with a key that costs money for every use. Sign in there with your
   plan, or enter your key in openctrl, which then holds your daily limit.
7. **`Your Claude plan has reached its limit for now.`** or the same for ChatGPT: wait, or choose another AI in the meantime.

## A coding agent cannot reach openctrl

This is the other direction: your coding agent uses openctrl through MCP.

1. Is openctrl open?
2. Is "MCP server for coding agents" on? It is in Settings, MCP.
3. Did you click `Don’t allow` or `Don’t go on` before? Switch it off and on again, then it may ask anew. If you want no questions,
   tell your agent to try once more instead.
4. After an update, restart the coding agent: `openctrl was updated and no longer understands this helper.`
5. `openctrl is doing something else for the person right now.` comes while a task runs, while you use the bar and while you
   dictate.

All answers that an agent can get: [Messages](../reference/messages.md#for-coding-agents). How to connect one: [MCP](mcp.md).

## An update fails

The version that you have goes on working. Nothing you have set is lost.

| Text | What to do |
|---|---|
| `openctrl could not load it. Is this computer online? …` | Settings, Updates, "Check now". A company network may block github.com |
| `The download page did not give it. …` | github.com answers with a fault. Try again later |
| `There is not enough room on the disk. …` | Make some room, then "Check now" |
| `openctrl cannot replace itself here, …` | It is not in Applications, or on Windows not where the installer puts it, or you may not write there. Load the new version from the download page and install it yourself |
| `The new version did not start, so version … is back. …` | Please report it. You can also try the installer from the download page |
| `The file is not the one we signed, …` | Do not install it by hand either. Please report it |

An older version can be installed over a newer one, from the [releases](https://github.com/marketcalls/openctrl/releases).

## Windows warns

The installer has no signature that Windows knows. So Windows says that it protected your PC.

1. Load the installer only from <https://github.com/marketcalls/openctrl/releases>.
2. Choose "More info", then "Run anyway".
3. Where Smart App Control is on, Windows may refuse it without this choice. Then openctrl 0.3.0 cannot be installed there. We do
   not advise to switch it off for openctrl, because it protects the whole computer.

How to check that the file is ours: [Install and update](install-and-update.md#check-a-download). The Mac app is signed and
checked by Apple. If a Mac says that it cannot check openctrl, do not open it, and load it again from the page above.

## It asks too often

Then the questions are switched on. Version 0.1.0 begins like that, and an update leaves it as it is. openctrl then asks before it
pays, deletes, or sends something that you did not say word for word, also before a prompt goes to another AI. It also asks about
what it does not understand, such as a button without a name.

**To end all of it:** Settings, Safety, switch off "Ask before paying, deleting and sending". openctrl then does what you said at
once, also if it heard you wrong. What you did not ask for is left out and named. You are not asked about coding agents that use
openctrl over [MCP](mcp.md#does-openctrl-ask-you) either. What they send is done.

If you want to keep the questions, but fewer of them:

| Try | Then |
|---|---|
| 1. Say the exact words and the name: "write to Sam: I am ten minutes late" | A message that you said word for word, to a person you named, goes out without a question |
| 2. Name what is to be deleted or replaced | A step that you asked for by name needs fewer questions |

openctrl understands buttons only in English for certain. In apps in other languages it asks more.

**Does it still ask with the questions switched off?** Then it is one of these:

| What you see | Why | What to do |
|---|---|---|
| "Paste it into the document?", "How would you like to proceed?" | Up to version 0.3.0, such questions of the AI came through, also with the questions off. Now the AI has to decide them itself. In another language than English and those of India, one can still come through | Look whether the switch above really is off. An install that began with 0.1.0 keeps it on. If it is off, please [report it](#send-a-useful-report) with the words of the question |
| "Which Sam?", "What is the order number?", "Please approve it on your phone" | Only you know or can do that, and nothing can go on without it | Say the answer, or that it is done |
| The story that you ordered stands in the bar and not in the document | The AI could not type it, or never did, although it was told to | Say "put it into the document". "Copy that" copies it |

## It does too little

| What you see | Why | What to do |
|---|---|---|
| `Left out, because …` | The questions are off, and you did not ask for this step. Or you named another room, person or file than the one that was there | Say the words that stand there, or name the right one |
| `openctrl never …` | It stays out of banks, password managers and more, whatever you say. In version 0.1.0 also out of terminals | Do that step yourself, then say "go on" |
| `I see nothing called “…” here.` | The word is not on the screen, or the app does not describe its buttons | "show numbers". If nothing has a number: "show grid" |
| `This needs an AI` | It is no short command | Choose an AI, or see [Everything you can say](everything-you-can-say.md) |
| `I got stuck` | Its text says where | Do this step yourself, then say "go on" |
| It says that it is done, and it is not | The AI judged wrongly. It happens more with small models | Say what is missing: "the second one is not done yet" |
| A repeated task still takes the AI | Tasks with "this", "it" or "the two invoices" are never remembered, and others only after they worked twice | See [Saved tasks](saved-tasks.md) |
| A name set in the "Get Info" window of the Finder does not stay | The field shows the new name, but the file keeps the old one until Return is pressed | Say "press return", or rename it in the folder |
| openctrl sees nothing of the file or the terminal in a code editor on Windows | Some editors show their text only to screen readers | Click into the file and say "press shift alt F1". The editor remembers it. In its settings it is called "Accessibility Support". Your editor may use other keys for it |
| A drawing covers what was there | openctrl cannot see well what is on the sheet already | Begin on an empty sheet, or name the free part |
| Others see openctrl while you share the screen | "Hide openctrl while you share your screen" works on Windows only | On a Mac, share one window |
| `Not listened` in an answer about a clip | Hearing an app needs macOS 14.2 or later, or Windows, and never works during a call | |

**Not tried much yet.** Conversations, writing software, long waits, drawing and video editing are built and tested with made-up
apps. Few or none of them were tried with a real AI on a real screen before 0.3.0. What was measured is in the
[benchmark of 0.3.0](../benchmarks/0.3.0.md).

## It did something wrong

1. **Press Esc twice** if it still works.
2. **Say "undo"** for the last change in the window in front. openctrl then presses the undo keys of that app. What was sent, bought
   or ended cannot be called back.
3. Look at the card: it names the last steps, and how many messages were or may have been sent.
4. If it was a [saved task](saved-tasks.md), delete it in Settings, Saved tasks. Otherwise it does the same again.
5. Please report it. Wrong clicks are the faults that matter most.

## Send a useful report

Everybody can report a fault at <https://github.com/marketcalls/openctrl/issues>. **Everybody can also read what stands there.**
openctrl sends no reports by itself and keeps no log file, so only you can say what happened.

**1. Look whether it is known.** Search the issues for a few words of the message.

**2. Try it once more in a harmless place,** such as an empty note, a folder with test files, or the calculator. If it happens there
as well, there is nothing private to leave out.

**3. Write this:**

```text
openctrl version:   0.3.0  (Settings, Updates)
System:             macOS 15.6 on Apple Silicon  /  Windows 11, 64 bit
AI and model:       Claude Code, Sonnet, effort "Automatic"
Spoken or typed:    typed
In front:           a folder in the Finder
What I asked for:   rename report.txt to summary.txt
What I expected:    the file has the new name
What happened:      the card "I got stuck" with the text "I could not find the right place in the window."
Again:              3 of 3 times
Questions:          on
```

**4. Leave this out:**

| Leave out | Write instead |
|---|---|
| Names, addresses, phone numbers, account and card numbers | "a person", "an address" |
| What stands in your mails, chats and files | What kind of text it was |
| Keys and passwords, also parts of them | Nothing. If one went out by mistake, make a new one with the service |
| Names of companies and customers in titles of windows | "a table", "a mail" |
| `settings.json` | It holds no key, but it does hold the apps and sites that you hid |

A picture of the card alone is fine. Look at what is behind and beside it before you add it.

**On a Mac, if a permission or Esc does not work,** add the output of
[the check of the permissions](../reference/command-line.md#checking-the-permissions-of-a-mac). It holds nothing private.

**If the fault is about safety,** such as a click where openctrl should never be, or a message sent without your yes, say so in the
title. There is no private address for reports yet.
