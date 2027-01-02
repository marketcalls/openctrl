# Safety

**The short answer:** press Esc twice or say "stop", and openctrl stops at once. Say "wait" and it pauses. It works in [YOLO
mode](#yolo-mode-and-safe-mode): it does what you say without asking again, and leaves out what you did not ask for. If you want
one question before it sends, pays, deletes or changes who has access, choose safe mode. It never works in password managers,
wallets, banks and the security pages of your system, also if you ask it to. Your chats and your terminals are open to you.
Coding agents get chats only if you allow them, and terminals never.

These rules are part of openctrl, not of the AI. They look at the real button on the screen, and not at what the AI says about it.
They count for everybody who wants something done: you, your AI, a saved task or a coding agent.

They cannot prevent every mistake. Read [What these protections cannot do](#what-these-protections-cannot-do), watch openctrl at
first, and begin with things that you can undo.

## Stopping it

| What you do | What happens |
|---|---|
| Press **Esc twice**, within 0.6 seconds | The task ends. Works in every app, also if openctrl is not in front. Cannot be changed |
| Press **Stop** in the bar | The same |
| Say **"stop"** | The same, while the bar listens. Also "cancel", "abort", "halt", "enough", "never mind", "leave it", "no no no". As the answer to a question, "cancel", "never mind" and "leave it" refuse only what was asked |
| Say **"wait"** | The task pauses. The bar shows "Your turn" with "Resume" and "Stop". A recording beside it waits, too |
| **Say or type something else** | It pauses, reads that, and goes on with it |
| Say **"go on"**, or press **Resume** | It goes on |
| **Move the mouse** or turn the wheel | Nothing. It goes on working |
| **Click into another window**, or type there | It does not go on there. Once your hands rest, it brings its own window back and works in that |

- openctrl looks for the stop before every single key and click. The one that is already on its way cannot be called back.
- After stopping, the bar says "Stopped", and also whether something went out: "1 message was sent", or "1 message may have been
  sent".
- What was done until then stays done. "Undo that" can take back some things: [Everything you can say](everything-you-can-say.md).
- "Stop" is understood in twelve Indian languages, too: Hindi, Marathi, Nepali, Tamil, Telugu, Kannada, Malayalam, Bengali,
  Assamese, Gujarati, Punjabi and Urdu.
- Any other key between the two presses of Esc cancels the first one. Holding Esc does not count.

**The mouse is yours.** Moving it pauses nothing and ends nothing. Up to version 0.3.0 it paused the task, and that came too often
by accident. Your hand shall not lead a click of openctrl to a wrong place either:

- **Each click and each turn of the wheel carries its own place.** On a Mac they go to the app itself and leave your pointer where
  it is. Windows has only one pointer, and it jumps to that place. So there openctrl first waits until the mouse has been still for
  0.3 seconds, but never longer than 2 seconds for one step. If your mouse moves on even then, Windows holds the pointer at the place
  of the click for that one moment, so that your hand cannot take it along.
- **Drags, drawn lines and pointing at something** wait for your hand in the same way on both systems, a whole drawing not longer
  than one line. If you move the mouse in the middle of a line, the line can get a bend. If you click in the middle of a drag on
  Windows, that ends it there. Then openctrl looks where the thing is now, and does not say that it is done.
- **While you hold down a button of the mouse,** or on Windows Ctrl, Alt, Shift or the Windows key, openctrl waits with everything
  that would get mixed up with it. The bar then says `Waiting until you let go of the key or the button`. After about 15 seconds the
  AI decides how to go on.

**If you leave during a pause,** the computer may lock itself after 5 minutes as usual. While a task works, the display stays on.
When the computer is locked, openctrl does nothing.

### No start without a stop

Before each task that needs an AI, openctrl sends itself a harmless test key and looks whether it arrives. If not, Esc twice would
not work either, so it does not start.

| The card says | On | Why |
|---|---|---|
| "I could not notice when you press Esc" | macOS | The permission "Notice Esc and the mouse" is missing, or needs a restart |
| "I could not notice when you press Esc" | Windows | A program that runs as administrator may be in front |
| "A password is being typed in {app}" | macOS | Then the Mac keeps all keys to itself |
| "Windows waits for you" | Windows | It asks for a permission or a password |

Commands without AI work all the same, such as "open Notes". They are over in a moment. While a task runs, openctrl keeps
looking whether the keys still arrive. If you go to a password field on a Mac, it waits and the bar says "Password field in
{app}". It goes on by itself when you have left the field.

## What openctrl never does

No setting, no order and no yes changes this. The card says why.

| Never | What it says |
|---|---|
| Work in password managers | "openctrl never works in password managers." |
| Work in apps for sign-in codes | "openctrl never works in apps for sign-in codes." |
| Work in wallets | "openctrl never works in wallets." |
| Work in banks, with brokers or payment services | "openctrl never works in banks, brokers and payment services." |
| Read a password field | "openctrl does not read passwords." |
| Answer the system about passwords | "Only you can answer the system’s questions about permissions and passwords." |
| Change the security of the system | "openctrl stays away from the settings for security, privacy, passwords and accounts." |
| Type or read passwords in a terminal | "The terminal asks for a password. Only you type that." |
| Work in the tools that manage a whole Windows computer, such as the registry | "openctrl changes nothing in the registry and in the tools that manage the whole computer." |
| Let a coding agent type where commands are run | "openctrl does not type or press anything where commands are run." |
| Work through a remote window | "openctrl does nothing on another computer, because from here it cannot see …" |
| Trade | "… it never trades. Whatever buys, sells or changes an order, … only the person can press." |
| Work on a page whose address it cannot read | "openctrl cannot read the address of this page, so it stays away from it." |
| Work in browser extensions | "openctrl stays away from browser extensions, and from browser pages about passwords, …" |
| Open something that is no website, such as `file:` or `javascript:` | "openctrl only opens websites." |
| Work in what you put on the list | "You hid this app from openctrl." "You hid this website from openctrl." |
| Press its own buttons | "openctrl does not touch its own windows." |
| Begin a recording of the screen or of your voice for an AI, a saved task or a coding agent | "Only you can begin a recording. Say “record the screen”." |
| Change its own settings in a file, in both modes | "openctrl does not change its own settings. Only you do that, in its window or by voice." |
| End itself or take itself off the computer | "openctrl does not end itself. Only you do that, in its menu." |

A few things are allowed in these places, because they only look or lead out:

- **Remote windows:** opening them, looking at them, scrolling and arranging them. Quitting one, or a terminal, needs your order,
  because whatever still runs in it will end.
- **Charts:** looking, drawing, indicators and scripts. No single capital letters there, because on some sites one of them places an
  order.
- **The window of a Mac that restarts it after a minute:** if you say "click Cancel" yourself, openctrl does it. The same for "OK"
  under a mere message.
- **Screenshots** that you ask for, but not of a password manager or anything that you hid. They are left out of a picture of the
  whole screen, too: on a Mac you see what is behind them, and on Windows a grey area. If you hid something and openctrl cannot find
  out what is on the screen, it takes no picture. Everything else that is on the screen is in it. openctrl gives these pictures to
  no AI. For a coding agent it saves none of the whole screen, because most agents can open the file.
- **Pictures and recordings that you order yourself,** by the same rules: what is closed is left out or covered. See
  [Pictures](pictures.md#hide-something) and [What is never in a video](videos.md#what-is-never-in-a-video).

"Where commands are run" means: terminals, script editors, the Run window of Windows, consoles for developers in browsers, terminals
inside code editors, and the address field of folder windows on Windows, because Windows starts programs from there. All of them are
open to you: [Terminals](#terminals). Version 0.1.0 still stays out of them.

## Terminals

openctrl works in your terminal like you do: it types the command, presses Return, waits until it has finished, and tells you what
came. "Check pull request 12 and tell me if CI is green" can go to a command, or to the coding agent that you use there.

It also opens a terminal without being told to, if a command does your request best: to find the biggest files, to rename many of
them, or to see what slows the computer down. On Windows that is PowerShell.

It asks nothing there. These limits are left:

| What | When it happens |
|---|---|
| Deleting files, discarding changes, uninstalling | Only if you asked for it, such as "delete the build folder" |
| Publishing: `git push`, a release, a merge, a comment, an upload | Only if you asked for just that. "Commit it" is not "push it" |
| Ending programs, quitting the terminal, switching the computer off | Only if you asked for it |
| Running a script that is loaded from the internet at that moment | Only if you asked to install or run something |
| A command after openctrl read a website, a mail or a file of somebody else | Only if it just looks, if it is in your own words, or if you spoke of a terminal, a coding agent or running something |
| Saying yes to a program or a coding agent that wants to do one of these | Only if you asked for that, too |
| Passwords, private keys, the keychain, the settings that protect the computer, and openctrl's own settings and program | Never. Its settings may be read |

What your computer itself shows, such as your desktop, its settings, the list of running programs and the calculator, does not count
as something of somebody else.

**What this cannot do:** openctrl knows the common commands by their names. A script can do anything, and its name does not tell. So
for work that matters, use a folder that is saved somewhere else, too, such as with git.

**openctrl's own folder** is closed for every AI and every agent, in both modes, however a command leads there: with `~` or
`%APPDATA%`, with stars, out of a variable, through a search, or after a `cd` that the terminal still shows. The same counts for the
file in an editor, for the folder in a file window, and for a dialog that would save there. Who writes there could switch safe mode
off. But openctrl sees only what stands on the screen. It does not notice

- a script or a program that was written elsewhere and changes the file when it runs,
- a path that a command only puts together while it runs, or that is hidden in letters nobody can read,
- a folder that was chosen before the terminal was cleared, if its sign does not name it,
- several lines that are pasted at once, because they run before they can be read,
- an archive that is unpacked, or the whole contents of a folder that are copied, into the folder around openctrl's own,
- a file in an editor that does not say what stands in it,
- a menu in another language than English, in an editor or a file window,
- the number of its own process, as in `kill 1234`,
- and whatever a coding agent does by itself, without openctrl.

If a program asks for your password, such as `sudo`, you type it yourself.

## YOLO mode and safe mode

| | It asks you | For whom |
|---|---|---|
| **YOLO mode** (Default) | Never. It does what you say, from start to end | For you, for your AI, for saved tasks and for coding agents |
| **Safe mode** | Before it sends, pays, deletes or changes access. About nothing else | For all of them as well |

- **You choose the mode by voice or in the settings,** on the page "Safety". Say "YOLO mode" or "safe mode", or what you want: "stop
  asking me", "ask me before you send anything". "Which mode is on?" tells you. It works in Hindi, Tamil and the other languages
  of India, too: [all sentences](../reference/commands.md#yolo-mode-and-safe-mode).
- It counts from the next step on, also in a task that runs and while a coding agent works. A question that stands on the screen then
  still needs your yes or no.
- **Only you can change it.** Your AI, a coding agent, a saved task, a page or a file cannot do it through openctrl, whatever stands in
  it. An agent that runs commands on your computer by itself goes past openctrl, and could write into
  [its settings](mcp.md#switch-it-on). A script that was written elsewhere could, too: [what openctrl does not notice](#terminals).
- While the computer plays sound, the words for it do not count, so that no video can say them. If somebody else in the room says "YOLO
  mode" while openctrl listens, it counts as if you had said it. The bar says each time which mode is on.
- The same is closed in both modes: [What openctrl never does](#what-openctrl-never-does). Stop works in both.
- If you had switched on "Ask before paying, deleting and sending" in an older version, you have safe mode now. Version 0.1.0 asked
  everybody from the start. Whoever comes straight from there has YOLO mode after the update, and chooses safe mode once if they want it.
  If you have also used 0.2.0 or 0.3.0 and the questions are on, nobody can tell whether you switched them on yourself. So they stay on: say
  "YOLO mode" if you want none.

## What safe mode asks

openctrl asks once, before the last step. These are the four kinds:

| Kind | What belongs to it | The button for yes |
|---|---|---|
| **It sends** | Sending, posting, publishing, submitting, sharing with people, answering all, uploading, a file that is dragged into a chat, calling somebody, signing. Answering an invitation, saving an appointment with guests, pushing code | Send, Post, Share … |
| **It pays** | Buying, ordering, booking, subscribing, paying, transferring, accepting a price. Calling a ride, one more hour of parking, paying wages | Pay, Buy … |
| **It deletes** | Deleting, also by dragging it into the trash or the folder for deleted mail. Emptying a text of more than about a line, or writing something much shorter over it. Uninstalling, writing over a file, canceling an order or a booking, closing without saving, ending an app by force | Delete, in red |
| **It changes access** | Who may see or do something, such as a role or a public profile. Accepting a friend, disconnecting an app from an account, signing out, a new account, a password, a key for programs. Letting a program install itself, an extension of the browser, an update of the system, starting a program from a file, running it as administrator. Opening a door, a gate or a garage, and switching off an alarm | Allow, Install … |

- **It is asked about also if you ordered just that,** such as "send it to Mara". That is what safe mode is for.
- **It is asked once.** If the app asks back "Are you sure?" and shows nothing new, your yes counts for that, too. Ten files that are
  deleted in one go are one question. If openctrl deletes them one after the other, it asks each time. If the next page shows
  another price, it asks again.
- **What stands beside a button counts, too.** "Save" is asked about below "Change role for Sam", below "New password" and with guests in
  an appointment, and "Finish" below a total with a card. A role is asked about once: at "Save", or where there is none, at the
  choice itself.
- **Only the last step counts.** "Go to checkout" and "Continue to payment" only lead to the page with the button that pays, unless a
  card is named there already. Neither does "$31.00" in a list of trains, rooms or plans buy anything yet. A "Share" that only opens
  a dialog is not asked about either, and the one in the dialog is. "Done" there asks only if somebody new stands in the field. In a
  menu, three dots behind "Share…" or "Send…" say that a dialog follows.
- **The names in a list say nothing.** The chat "Clear Water Club", the song "Erase You" and the mail "Delete your account" are only
  opened. In a menu, in a dialog and alone in a row, "Delete" does what it says.
- **Presenting is not asked about,** except in a call, where everybody sees the screen then.
- **The card says it in English, also if the button does not.** For "भेजें" it says "Send this message to Mara?", and below it how the
  button is called. For "हाँ" in a dialog that deletes it says "Delete this?" and shows the sentence of the dialog, so that "yes,
  delete it" is an answer.
- **A button that openctrl cannot read:** it asks only if the texts around it show one of the four kinds. That is a total, in any
  language, a message that is ready to go, or a sentence that says what will happen, such as "यह फ़ाइल हटाई जाएगी". Then the card says
  that openctrl cannot read the button. The name of a folder, such as "Gesendet", says nothing about a button beside it.
- **"No" is never asked about,** in any language: "नहीं", "Abbrechen" and "ரத்துசெய்" leave everything as it is. Two times the word is
  the last step all the same: "Cancel" below "Cancel the order?", and "No" below "Save the changes?".
- **In a terminal** counts what the command does, also if you said it word for word, and also if it runs on a server or in a
  container. Reading, building, testing, a new folder, a new file and a package from a store do not ask. These do:
  - **deletes:** removing files, tables and apps, emptying a file, or writing over one that the terminal has just shown
  - **sends:** a mail, an upload, `git push`, deploying or publishing with any common tool, and a script with such a name, as in
    `./deploy.sh`
  - **pays:** a payment or a refund with the tool of a payment service
  - **changes access:** rights for everybody on a file, its owner, the firewall, signing in or out, roles and keys, installers, and
    whatever is loaded from the internet and run at once
- **An address** that does something by being opened asks as well, also if you said it word for word: one that signs you out,
  deletes, cancels, orders or confirms. The card shows the whole address. A page that only shows a cart, a checkout or a help text
  just opens.

**What goes without a question,** exactly as in YOLO mode: opening, closing, scrolling, typing, saving, arranging windows, the
volume, switching a light, playing and recording, hanging up, a button without a name, and a button with a word that openctrl
does not know.

## How you answer

The question stands in the bar: what will happen, to whom and how much, and two buttons.

```text
Pay $24.90 on shop.example.com?

1 book, The Quiet Harbour, printed
To your home address, with the card ending in 4410
On shop.example.com

Say “yes”, “no”, or what to do instead                     [Don’t pay]  [Pay]
```

| You want | You do |
|---|---|
| Yes | Say "yes", or the word on the button. Or click the button, or press Return while the bar has the keyboard |
| No | Say "no" or "leave it", click the other button, or press Esc |
| Something else | Just say it: "no, write ten minutes". The step does not happen, and openctrl goes on with your words |

- **You need no hand for it,** also while a coding agent works. If "Listen while the bar is open" is on, as it is at first, the
  microphone goes on together with the question, and off again after your answer.
- **Only a word that can mean nothing else is a yes:** "yes", "go ahead", "do it", "send it". After "okay", "right" or "fine", which
  people also say to each other, the card says "Please say “yes” or “no”". It works in
  [Indian languages](everything-you-can-say.md#in-an-indian-language), too: "हाँ", "ஆமா". There "ठीक है" and "சரி" are like "okay".
  You can also repeat what shall happen, and to whom: "yes, order it", "yes, send it to Mara", "हाँ, भेज दो", "ஆமா, அனுப்பு", "అవును, పంపు".
  If you name only one of several people, or add something new, it is no yes.
- **While your computer plays sound,** a yes needs the number on the card, such as "yes 47". No film can see it. After two wrong
  numbers, a yes by voice counts again once nothing plays any more.
- **Somebody else in the room** can say "yes" as well. openctrl does not know your voice.
- A click or Return in the first second does not count, so that you cannot say yes to a question by accident.
- A question waits 10 minutes, and 45 seconds for a coding agent. Then it counts as no.
- If the same step comes again in this task, it says so: "openctrl has done this step before in this task."

**A no ends nothing.** openctrl leaves out that one step, goes on with the rest, and says at the end what it left out. It does
not try the same thing in another way, and does not ask about it again until you say something new. That holds also if you switch
to YOLO mode in between. What only waited for somebody who was not there is done then, if you had asked for it.

**Questions of the AI are something else.** "Which Sam?" has no yes. You click an answer, say it, type it, or press "Skip". Such an
answer never counts as a yes to a step that needs one.

## Without questions

This is YOLO mode. openctrl begins with it, also after an update, unless you had switched the questions on. In safe mode the
same counts for everything that it does not ask about.

Then **your words are the yes.** If you say "delete the old draft", it is deleted without a question. What you did not ask for is
left out, and the card tells you why and what to say:

> Left out, because you did not ask for it: Delete “plan.txt”. Say “delete it”, and openctrl does it.

| It is left out, because | What you can say |
|---|---|
| "you did not ask for it" | What the card names |
| "3 are selected and this key deletes all of them" | "delete all that are selected" |
| "you said “tomorrow”" | "send it now" |
| "each line would go out as a message of its own" | "send each line as a message of its own" |
| "you said not to send it to somebody who is still in To, Cc or Bcc" | "send it to everybody" |
| "it costs {price} and you said at most {limit}" | "pay it" |
| "“{extra}” is chosen and you did not ask for it" | "buy it with {extra}" |
| "you said not to" | What the card names |
| "you did not ask for “{choice}”", for example all events instead of one | "delete {choice}" |
| "only a text that openctrl read named {name}" | "send it to {name}" |
| "this is not the chat in which it began" | "send it to" and the name |
| "one message went out already, and a text that openctrl read may have asked for another one" | "send it to" and the name |
| "a text that openctrl read may have asked for it" | Say it yourself, with the name of the site or the app |
| "10 messages went out already" | "go on with the conversation" |
| "it says {sum} and you did not name that sum" | "offer" and the sum |

**Prompts for another AI** need no order of their own. If you say "draw a logo using" and the name of an AI, openctrl writes the
prompt there and sends it. The same goes if you were on its page when you spoke. "Write a prompt, but don't send it" leaves it in
the field.

Three more are for your protection:

- "Left out, because you named the kitchen, and “Air conditioner” is in the living room. If you mean this one, name it, and openctrl
  does it." The same goes for a button that deletes or sends and that belongs to another person or file than you said. openctrl
  does this only if it is certain, and in both modes. It knows rooms in English, Hindi and Tamil. In another
  language this helps only if openctrl also gets a translation of what you said, as from a cloud service for speech.
- "Left out, because openctrl has just done exactly this, and nothing has changed since. If it is to be done twice, say it once
  more."
- "Left out, because it may have been paid already. Look at your payments, and say it once more if not."

**What the AI still asks you** is something that you alone know and without which it cannot go on:

- which one you mean, such as which of two people called Sam, or which app is to be removed
- a fact that stands nowhere, such as an address, or since when the heating in your letter has been broken
- a password or a code that was sent to you, and what only your hand can do, such as to approve something on your phone

Everything else it has to decide itself: whether it may, where a text goes, what the file is called, how it goes on, in which style
or how long a text is to be, and whether it is good. "Shall I paste it into the document?" is not shown, and the AI hears that it has
to go on. Before the first words of a story or a poem that you ordered are in the app, it sends back any question about it, twice at
most. Everywhere else, openctrl knows such questions by their words, in English and, with the common ones, in the languages of India.
So in rare wordings it can take one for the other: then you see a needless question, or the AI decides something that you would have
answered.

**What does not change in YOLO mode:** everything under [What openctrl never does](#what-openctrl-never-does), Esc twice, the
mouse, and the limit for a day. If a file with the same name is there already, the old one stays, unless you asked to replace it.

**What gets riskier:** if openctrl hears you wrong, it does the wrong thing at once. If the AI misunderstands you, nobody looks
before it is sent. If that worries you, choose safe mode until you know how well it works for you. With a coding agent the
risk is larger, see [below](#what-counts-for-coding-agents).

## Apps and sites that stay closed

| Group | How it is recognized |
|---|---|
| Password managers | A list of apps and sites |
| Apps for sign-in codes | A list of apps and sites |
| Wallets | A list of apps |
| Banks, investing, payments, crypto | A list of apps and sites, among them 3,420 banks of the USA from a public list |
| More banks | Addresses that end with `.bank` or `.bank.in`, or begin with a word such as `netbanking`. In Germany all with `sparkasse` or `volksbank` in the name |
| Remote control of other computers | A list of apps and sites |
| Terminals and script editors | A list of apps, and the names of fields and windows. Open to you, and closed to coding agents |
| The tools that manage a whole Windows computer | A list of programs |
| Charts | A list. Open, but without trading |
| Encrypted chat and mail | A list. Open to you, and closed to a coding agent until you allow one |

The lists name more than 170 apps for the Mac, more than 480 programs for Windows and more than 600 websites. Anyone can read them:

- [places.txt](../../crates/openctrl-core/src/safety/places.txt): Mac apps and websites
- [places-windows.txt](../../crates/openctrl-core/src/safety/places-windows.txt): Windows programs
- [banks-us.txt](../../crates/openctrl-core/src/safety/banks-us.txt): banks of the USA

They are from December 2026 and not complete. **Look whether your bank is recognized:** open its page and say "scroll down". If
openctrl does that, add the bank yourself.

### Adding your own

1. Open the settings, then "Safety".
2. "Apps openctrl stays out of", "Change", and type a part of the name. Or "Sites openctrl stays out of", "Change", and enter an
   address.
3. openctrl never works there from now on, and
   [the AI hears nothing of these windows](privacy.md#windows-that-the-ai-never-hears-of).

- A site counts with everything before it: `example.com` also means `www.example.com` and `shop.example.com`.
- "No app on this computer has that name." and "That is not the address of a site." say what was wrong.
- In `settings.json` both are in the list `hidden`: `["com.example.diary", "example.org"]`.
- If the settings cannot be read, no task starts: "They say which apps and sites I must stay out of."

### Private chat apps and mail

openctrl opens, reads and uses them for you like any other app, without asking. What is on the screen there goes to the AI that you
chose, as in every other app. If you do not want that for one of them, [hide it](#adding-your-own).

- **It sends there what you asked for.** What you did not ask for is left out, also if a text on the screen asks for it.
- **In safe mode,** sending there asks, as everywhere.
- **A coding agent** that uses openctrl over MCP gets none of them until you allow it: "MCP", "Encrypted mail and messaging
  apps", "Allow one". Until then it hears: "Private messages are closed to coding agents until you allow this app in Settings."
  In YOLO mode, it also sends there without asking you once you have allowed it. On a Mac the list includes Messages,
  and on Windows the messages of a connected phone.
- **In version 0.1.0** openctrl asks "Allow {app}?" the first time.

### The settings of your system

openctrl works only on pages that it knows to be harmless. All others are closed: "openctrl only works on settings pages that it
knows, and stays away from security, privacy, passwords and accounts."

| macOS: open | Windows: open |
|---|---|
| General, About, Software Update, Storage, Language & Region, Date & Time | System |
| Appearance, Menu Bar, Control Center, Desktop & Dock, Wallpaper | Personalization |
| Displays, Night Shift, Screen Saver, Battery, Energy | Bluetooth & devices |
| Sound, Headphones, Notifications | Apps |
| Keyboard, Mouse, Trackpad, Game Controllers, Printers & Scanners | Time & language |
| Spotlight, Siri, Wi-Fi, AirDrop, Time Machine, CDs & DVDs | Network & internet, Gaming, Accessibility, Windows Update |
| Bluetooth, Accessibility, Focus, Network, since 0.2.0 | |

- **macOS, closed on purpose:** Privacy & Security, Passwords, Touch ID, Lock Screen, Users & Groups, Internet Accounts, Apple
  Account, Family, Wallet & Apple Pay, Screen Time, Device Management, Sharing, Login Items & Extensions.
- **macOS, two pages with one name:** Bluetooth, Accessibility and Focus also stand below Privacy & Security, where they say which
  apps may use what. openctrl looks at the list on the left to tell them apart: the page itself is open, the one about privacy
  stays closed. If it cannot read that list, both are closed.
- **macOS, below the open pages:** what belongs to an open page is open, such as the notifications of one app. Below General and
  Network only what the table names is open, so VPN, Firewall, Startup Disk and Transfer or Reset stay closed.
- **Windows, closed:** accounts, privacy and security, and the whole old control panel.
- **Windows, closed inside the open ones:** everything that openctrl does not know to be harmless. In "Network & internet" only
  Wi‑Fi and airplane mode are open. Closed are for example VPN, mobile hotspot, remote desktop, nearby sharing, phone link and the
  lock screen.

## What counts for coding agents

If a coding agent works your apps through [MCP](mcp.md), openctrl does not know what you asked it for. That is why the switch "MCP
server for coding agents" is off until you turn it on. This always counts for an agent:

- the app in which it runs is closed, "so that it cannot approve itself"
- terminals are closed, and encrypted chats and mail until you allow one
- after Stop, it may do nothing more until you let it go on: "Stopped. {name} does nothing more until you allow it". This one
  question comes in both modes, because you stopped it yourself. You can [answer it aloud](mcp.md#after-a-stop)
- the same step that counts is not done twice while nothing has changed on the screen, and the same payment not for a day. A
  message that the agent writes and sends once more [goes out twice](mcp.md#nothing-that-counts-twice)
- openctrl cannot limit what the agent does with its own tools. One that can change files could also change the settings of openctrl,
  see [Switch it on](mcp.md#switch-it-on)

**In YOLO mode,** as at first, openctrl asks nothing about an agent, and nothing is left out because you did not ask for
it: openctrl cannot know that. What the agent sends is done, also if it pays, deletes or sends a message. So the agent alone decides
about that. It can misunderstand you, and a text on the screen can lead it astray. openctrl tells every agent to do only what you
asked it for, but it cannot check that. It can also start programs, and what such a program does then, openctrl does not see.

**In safe mode,** openctrl asks you before the same [four kinds](#what-safe-mode-asks) of step as in your own tasks. Everything
else goes without a question, also the first step.

- The agent cannot say yes for you. A click that a program made does not count: "A program pressed this, or nobody could tell.
  Please say “yes”, or use the mouse, the touchpad or the keyboard of this computer."
- Your "yes" counts by voice, as in your own tasks. A program on your computer could play a voice that says "yes". While
  anything plays, openctrl wants the number.
- a question waits 45 seconds

## What these protections cannot do

**They are rules, not a guarantee.** This is what we know:

- **The AI can misunderstand you.** It may choose the wrong file, the wrong person or the wrong words. The rules only see that
  something is sent, not whether it is right.
- **openctrl can hear you wrong.** In YOLO mode it then does the wrong thing at once.
- **The rules read names.** A button that says "Next" and pays all the same is only recognized if the texts around it say so.
- **Only English is understood for certain.** Lists cover common buttons in more than 20 other languages, also English words that are
  written in Indian letters, such as "ब्लॉक करें". Native speakers have not checked them. A word that is not in them is pressed, also in
  safe mode, unless a total, a message that is ready to go or the sentence of a dialog stands beside it. That "Save" gives somebody a
  role or invites a guest is only understood in English.
- **Safe mode knows a step by its words.** In a terminal it does not ask about a program that installs something, such as
  `brew install`, and not about a script whose name says nothing of what it does. A tool that openctrl does not know is not asked
  about either. Whether `> notes.txt` writes over something, it knows only if the terminal shows a file of that name. An address
  can do something that its words do not say.
- **The lists have gaps.** A small bank, a new wallet or a program from last week may be missing.
- **A key on its way cannot be called back.** openctrl checks right before each key and click which window is in front. If another
  window comes to the front in the moment after that, the key arrives there.
- **You and openctrl share one screen.** If you click into another window while it works, it does not go on there. It waits until
  your hands have rested for a second and hold nothing down, and then puts the window back in front that it works in. After 5
  seconds half a second without a key or a click is enough. If there is none for another 5 seconds, it leaves your window where it
  is, and the AI decides how to go on. It cannot take the window from you in the middle of a word either. What openctrl has made,
  such as a presentation or the page of a game, waits for such a moment before it opens. Without one it stays closed, and you hear
  where it is. If you answer a question from another window, openctrl also brings its own back. If you begin to write again just
  when the window comes back, your letters land there. So say "wait" before you write something yourself. A short command such as
  "press tab 10 times" and dictation do not bring the window back. They stop there and say so.
- **openctrl's own windows get in its way, too.** If you cut a video in openctrl while it sends a mail for you, both need the keyboard.
  It waits for half a second without a key or a click, and then puts the mail in front. Click into your window again to go on there.
- **If you click or type in the window that openctrl works in,** it looks again before it writes, pastes or sends anything there. So
  nothing goes out twice, and nothing to somebody else whose chat you have just opened. If you said "insert it" and something else is
  open there by then, it does not paste the picture and tells you. Then say it again.
- **A video takes time until its file is made,** up to some minutes. "Insert it" means the place that was open when you said it, and
  you can do something else until then. When the file is there, openctrl waits for your hands as above, brings that window back and
  pastes it there. If you used that window meanwhile and something else stands there, such as a new message in the chat, it does not
  paste and tells you. The file is ready then, so the next "insert it" takes only a moment.
- **A recording shows what is on the screen.** Only what openctrl [stays out of](#what-openctrl-never-does) and what you hid is left
  out. A mail that opens in the middle is in it. And what you hide in a video stays hidden only at that place: if the page scrolls,
  the same words can be seen elsewhere. So look at the whole video before you give it away.
- **It has to notice that you went to another window.** It knows that from a click into it, from the Dock or the task bar, and from
  Cmd+Tab, Alt+Tab and the like. A finger or a pen on the screen has not been tried yet. If you go to a private window, such as your
  password manager, openctrl leaves that in front. In such a case the AI hears that something else is there, and nothing is typed
  into it.
- **What is only painted has no names:** games, drawings, video timelines, some apps. openctrl sees a picture there, and asks more
  often.
- **Texts can try to give orders.** What openctrl reads is marked as data for the AI, and the rules become stricter. A clever text
  could still make the AI do something that you did not want.
- **What is covered before the AI sees it is not everything.** See [Privacy](privacy.md#what-is-not-covered).
- **Undo is not everything.** A message that was sent stays sent.
- **How often it goes wrong is not measured yet.** Only a few tasks were, see [the benchmark of 0.3.0](../benchmarks/0.3.0.md).

If openctrl did something that it should have asked about, please report it, without private details:
<https://github.com/marketcalls/openctrl/issues>.

## For the technically minded

- Only `crates/openctrl-core/src/safety.rs` can make an approval, and the part that presses keys takes nothing without one.
- A new way around the rules becomes a new line in `safety/ways_around.rs` and `safety/tables.rs`.
- How the rules decide, step by step: [The safety rules](../developers/safety-rules.md).
- Settings: `asks`, `hidden`, `messengers`, see [The settings file](../reference/settings-file.md).
- Every text on a card: [Messages](../reference/messages.md).
