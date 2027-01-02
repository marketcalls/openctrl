# Commands

**In short:** openctrl carries out a fixed set of sentences by itself, without an AI, without costs and without the internet:
opening and closing apps, opening folders and websites, sound, brightness, music, screenshots, windows, scrolling, clicking by name
or number, keys, typing, changing words, and short words such as "stop". From 0.4.0 also pictures and videos. A sentence counts only
if **all** of its words fit a pattern on this page. Everything else goes to your AI, or gets a hint if you have none.

This page is the complete list for version 0.3.0, taken from the code. What comes with 0.4.0 is marked. The same commands, sorted by
what you want to do and without the fine print: [Everything you can say](../guide/everything-you-can-say.md). How to speak:
[Speaking](../guide/speaking.md).

- [How to read the patterns](#how-to-read-the-patterns)
- [Who gets a sentence first](#who-gets-a-sentence-first)
- [Words around a command](#words-around-a-command)
- [Open an app, a folder or a website](#open-an-app-a-folder-or-a-website)
- [Close or end an app](#close-or-end-an-app)
- [Sound, brightness, music and colors](#sound-brightness-music-and-colors)
- [Screenshots](#screenshots)
- [Pictures](#pictures)
- [Videos](#videos)
- [Windows and displays](#windows-and-displays)
- [Scroll](#scroll)
- [Click and choose by name](#click-and-choose-by-name)
- [Numbers and the grid](#numbers-and-the-grid)
- [Keys and shortcuts](#keys-and-shortcuts)
- [Type a text](#type-a-text)
- [Change words in a text](#change-words-in-a-text)
- [Take back what was done](#take-back-what-was-done)
- [Short words](#short-words)
- [Answers to a question](#answers-to-a-question)
- [While the computer plays sound](#while-the-computer-plays-sound)
- [openctrl itself](#openctrl-itself)
- [Which AI, and how hard it thinks](#which-ai-and-how-hard-it-thinks)
- [YOLO mode and safe mode](#yolo-mode-and-safe-mode)
- [Who decides](#who-decides)
- [Indian languages](#indian-languages)
- [Suggestions while you type](#suggestions-while-you-type)
- [What is never a command](#what-is-never-a-command)
- [Limits and times](#limits-and-times)
- [Where this is in the code](#where-this-is-in-the-code)

## How to read the patterns

| Sign | Means |
|---|---|
| `a \| b` | One of them |
| `[a]` | Can be left out |
| `NAME`, `TEXT`, `N` | What you put there yourself |

- Capital letters never matter. A dot, an exclamation mark or a question mark at the end never matters.
- "The front window" is the window in front of all others, in which you work. The bar of openctrl does not count.
- Every command goes through the same [safety rules](../guide/safety.md) as a step of the AI. A command can ask you first, or be
  refused, for example in a bank or a password manager.
- What openctrl answers stands in quotes. `X` in an answer is a name from your screen, ` / ` separates the title of a card from
  its text, and `\n` is a new line.

## Who gets a sentence first

A sentence goes down this list and stops at the first place that knows it.

| # | Who looks | Typed | Spoken |
|---|---|---|---|
| 1 | A question on the screen: [yes, no, a number, a choice](#answers-to-a-question) | yes | yes |
| 2 | The button of a card that is shown, reading on in a long answer, the news of an update | no | yes |
| 3 | [openctrl's own windows, the bar, drawings on the screen](#openctrl-itself) | yes | yes |
| 4 | Words that ask for nothing, such as "thanks", "bye" or a plain "yes" | yes | yes |
| 5 | A running task. Only [what is about the mode](#yolo-mode-and-safe-mode) is not for it, also typed, and the task goes on. It gets everything else that is said as a correction. A typed command ends it and begins anew | begins anew | correction |
| 6 | [Short words](#short-words): stop, wait, go on, no, try again, forget that | yes | yes |
| 7 | [A number](#numbers-and-the-grid), while numbers are shown | yes | yes |
| 8 | "Open the browser": the browser that you have chosen in your system | yes | yes |
| 9 | [Your folders](#your-folders), [sound, windows, screenshots, scrolling](#sound-brightness-music-and-colors) | yes | yes |
| 10 | [Typing, changing, numbers, keys, choosing, clicking](#click-and-choose-by-name) | yes | yes |
| 11 | [A screenshot of an app](#screenshots), [ending](#close-or-end-an-app), closing, opening, then [everyday words](#everyday-words) and [sums](#sums) | yes | yes |
| 12 | [Which AI, and how hard it thinks](#which-ai-and-how-hard-it-thinks), [which mode](#yolo-mode-and-safe-mode) | yes | yes |
| 13 | The next sentence of a text that openctrl has just typed for you | no | yes |
| 14 | A task that openctrl has [remembered](../guide/saved-tasks.md) | yes | yes |
| 15 | Your AI | yes | yes |

- **From 0.4.0,** a [window for pictures or videos](#pictures) gets a sentence right after 3, as long as you use it. What it does
  not know goes on. While your voice is in a [recording](#while-a-recording-runs), hardly anything gets on this list at all. "Take a
  picture" and its kind are looked at before 9. The library and then "record ..." come after 11, so they take nothing away from the
  names of your apps.
- Clicks, choices and keys (10) are first looked for on the screen. If nothing in the front window fits, the sentence goes on to 15.
- Without an AI, 15 is a hint. In general it says "This needs an AI". If the sentence began with "click", "choose" or "type ... in
  the ... field", it says what is missing, for example "I see nothing called “Budget” here.\nSay “show numbers”, and everything
  that I can press gets a number."
- Two commands in one sentence, such as "open mail and mute the sound", fit no pattern as a whole. They are one task for the AI.
  While you speak, openctrl opens an app or a website at the beginning of such a sentence at once, see
  [Speaking](../guide/speaking.md#it-begins-while-you-speak).

### Language of the words

| | Tried first | Then |
|---|---|---|
| Typed, or spoken and understood on this computer | The words as they are | |
| Spoken and understood by the speech service, not in English | The English meaning that the service gives | Your own words |

- The patterns are in English. Opening, closing, stopping and [everyday orders](#everyday-orders) also exist in [Indian
  languages](#indian-languages).
- `type`, `replace` and the other commands that write are never taken from a translation, because the words would not be yours. They
  are taken from your own words, and if those are not known, the AI gets the sentence.

## Words around a command

A command is tried as it is first, and then once more without these words.

| Where | Words that are left out |
|---|---|
| Before a command, any number of them | please, kindly, hey, hi, hello, ok, okay, now, so, just, also, and, then, yes, no, well, um, uh, actually, let's, can you, could you, would you, will you, can we, can I, I want to, I want you to, I need to, I need you to, I would like to, I would like you to, I'd like to, I'd like you to, I wanna, go ahead and, try to, help me, next, quickly, first, again, wait, sorry, excuse me, I said, would you mind, do you mind |
| Behind a command, any number of them | please, for me, now, right now, thanks, thank you, quickly, ok, okay, if you can, if you could |

"Can I" and "can we" before close, quit, exit, kill, force, end, delete, remove, erase, clear, discard, throw, cut, save, replace,
print, undo, redo or send is a question, and the AI answers it: "can I close this?". "Can we stop the music" is an order. So is
everything with "can you".

If the translation of what you said begins with "don't", "do not" or "never", or is such a question, the AI gets it, whatever your
own words look like.

Besides, some words are ignored anywhere in a sentence, but only in these groups:

| Group | Ignored anywhere |
|---|---|
| Your folders, sound, brightness, music, colors, whole screenshots, windows, scrolling | please, the, my |
| Clicks, choices, numbers, keys | please, the, now, just, um, uh |
| openctrl's own windows and buttons | please, the |

Example: "Hey, could you please turn the volume down for me?" is `turn volume down`.

## Open an app, a folder or a website

```
open | opening | bring up | pull up | start | launch | visit | go to | switch to   NAME or ADDRESS
```

A comma, a colon or a dot right behind the verb is fine ("Open, calculator").

### Apps

| You say | What happens | Answer |
|---|---|---|
| `open NAME` with one app that fits | The app opens, or comes to the front if it is open | "Opened NAME" |
| Only the full name of an app, such as `calculator` | The same | "Opened NAME" |
| `open NAME` with several apps that fit | A question with up to 5 of them and "Cancel" | "Which one?" |
| `open [the \| my] [web \| internet] browser` | Your browser, unless an app is called just so | "Opened NAME" |
| `open NAME` that nobody knows | Goes to the AI | |

How `NAME` is matched. The first line that finds something counts:

| # | Fits if | Example |
|---|---|---|
| 1 | The whole name is the same | "notes" for Notes |
| 2 | The same without spaces, or with an "s" more or less at the end | "photo" for Photos, "voice memo" for VoiceMemos |
| 3 | The words stand side by side in the name | "code" for "Some Code Editor" |
| 4 | As 3, with an "s" more or less | |
| 5 | Words in the name have the same letters, without spaces, hyphens and apostrophes, and only one app fits | "sketch barn" for "Some Sketchbarn 2027", "tuneshed" for Tune Shed, "what's new" for Whatsnew |
| 6 | It is a short form that everybody uses, and only one app fits: `calc` for calculator, `prefs` for preferences | "calc" for Calculator |

- If more than one app fits in line 5 or 6, openctrl does not ask but gives the sentence to the AI.
- Without `open`, the whole name has to be said, and as in line 5 it may be parted in another way: "note well" for Notewell.
- Before the name, `up`, `the` and `my` can stand. `app`, `application` or `program` can stand before or behind it, also with
  `called` or `named`: "open the app called calculator". `a` and `an` count only before one of these words: "open an app called
  notes".
- These 14 words mean a thing in the window, and not an app, if `the`, `this`, `that` or `my` stands before them: link, file,
  folder, image, picture, video, document, attachment, message, email, chat, note, tab, page, and the same with an "s". "Open the
  link" goes to the AI. With `my` and an "s" it is the app: "open my notes". An app that is called exactly so always opens.
- The same with these 7, but only without an "s", because the app is called after many of them: photo, contact, book, map, reminder,
  shortcut, team. "Open the photo" is for the AI, and "open the photos" opens the app. So does "open photo".
- These words alone open no app that only has them in its name: image, time, access, store, app, apps, page, screenshots, contact,
  book, map, reminder, shortcut, team. So "open image" does not open an Image Viewer.
- `close` and `start` with `[the | my | this] music | song | songs | track` are about what plays, like "stop the music", also if an
  app is called Music. `open`, `quit` and "close the music app" mean the app.
- The next command waits until the app is there. After 10 seconds it begins anyway. If the app does not come: "NAME did not open",
  the reason, and "So I did not go on from there."
- The list of your apps is read again if it is older than 30 seconds.

### Your folders

`open [up] | show [me]   FOLDER   [now] [in finder | in explorer | in file explorer | in file manager]`

| `FOLDER` | What opens |
|---|---|
| `downloads`, `download \| downloads folder` | Downloads |
| `documents`, `document \| documents folder` | Documents |
| `trash`, `bin`, `trash can`, `trash bin`, `recycle bin`, `trash folder`, `recycle bin folder` | What you deleted: the Trash of a Mac, the Recycle Bin of Windows |
| `desktop folder`, `picture \| pictures folder`, `music folder`, `video \| videos \| movie \| movies folder` | That folder |
| `home folder`, `user folder` | The folder with your name |

- The answer is "The folder is open", or "The trash is open". It opens in the Finder of a Mac or the Explorer of Windows, also if
  you have moved the folder to another place on Windows.
- `directory` counts like `folder`, and "the folder downloads" like "the downloads folder".
- An app that is called just so comes first: "open documents" opens an app named Documents, if you have one.
- "Open music", "open pictures" and "open the desktop" can mean something else, so they go to the AI, and so does "go to downloads",
  which is also said in a window for choosing a file.

### Websites

| You say | What happens |
|---|---|
| `open ADDRESS`, `go to ADDRESS`, `visit ADDRESS` | Opens in your browser |
| Only `ADDRESS`, such as `example.com` | The same |
| `open the website ADDRESS`, `go to the page called ADDRESS` | The same. Left out if a verb was said: the, my, a, an, this, website, site, webpage, page, link, called, named |
| `open ADDRESS in \| on [the \| my \| a \| new \| web] browser \| tab`, also before the address | The same |

What counts as an address:

| | Rule |
|---|---|
| Beginning | `http://` or `https://`. Without one, openctrl adds `https://` |
| Without `https://` | It needs an ending that openctrl knows: a country of two letters, an ending in other letters, or one of academy, agency, app, art, bank, biz, blog, cafe, cloud, club, com, design, dev, edu, fun, games, gov, info, int, life, live, media, mil, museum, net, news, one, online, org, page, pro, shop, site, store, studio, tech, tools, wiki, work, xyz |
| Countries that are left out | bz, md, ps, py, rs, sh, because files end with them |
| Port and path | Are kept: `example.com:8080/a` |
| Not an address | A number such as 3.5, a mail address, a name with a space |

| Refused | Answer |
|---|---|
| `file:`, `javascript:`, `ftp:`, `data:` and every other kind | "I only open web pages" / "Their addresses look like example.com, or begin with https." |
| A name before an `@`, as in `example.com`, an `@` and then another site | "This address hides where it leads" / "What stands before the @ looks like the website, but it is not. If you trust the address, type only what comes after the @." |

Spoken in the bar, addresses are put together from their words:

| You say | It becomes |
|---|---|
| "example dot com" | example.com |
| "triple w dot example dot com" | www.example.com |
| "example dot com slash news" | example.com/news |
| "my dash shop dot example" (also "hyphen", "minus") | my-shop.example |
| "sam at the rate example dot com" (also "at sign", "at symbol") | `sam`, `@` and `example.com` in one word |
| "sam underscore b at the rate example dot com" | `sam_b`, `@` and `example.com` in one word |
| "e x a m p l e dot com" | example.com |

- One part of an address can consist of up to 4 spoken words. What is not certain stays as you said it, for the AI.
- A site from your list "Sites you say often" also opens if you say a name that only sounds almost like it, see
  [Speaking](../guide/speaking.md#sites-that-are-heard-wrong).

### What does not open anything

| Sentence | Why |
|---|---|
| "open mail and calendar" | Two things. The AI gets it |
| "do not open mail", "did you open mail?" | No order to open |
| "open example.com in" and the name of a browser | Only the AI can choose another browser |
| "open example.com in a new window" | Only "browser" and "tab" are left out |
| "open the app", "open" | Nobody knows which one |
| "open the calendar event", "open budget.pdf", "open mail: inbox" | A thing in an app, or a file |
| "tell Sam to open the mail" | A message |

## Close or end an app

| You say | What happens | Answer |
|---|---|---|
| `close \| quit \| exit NAME` | The app is asked to close, as by its own menu or the cross in its corner | "Closed NAME" |
| `force quit \| force close \| force stop \| kill NAME` | The system ends the app at once. What is not saved in it is lost | "Ended NAME" |

| | macOS | Windows |
|---|---|---|
| Close | The app quits. For the Finder, its windows close. If it has none: "It has no window open." | All windows of the app are asked to close |
| End | Not the Finder | Not the Explorer |

- `NAME` is matched as for opening. If several apps fit, nothing closes, and the AI gets the sentence.
- `kill the NAME` or `kill my NAME` counts only with `app`, `application` or `program` behind it. "Kill the numbers" can mean the
  numbers on the screen.
- If the app asks something, such as whether to save: "NAME asks something before it closes.\nSay “click” and the name of the
  button."
- If the title of the window says that something is not saved, it stays open in YOLO mode, and openctrl says how to close it all the same:
  "Say “discard the changes”, and openctrl does it." In safe mode it asks: "Close without saving?", with the button "Close".
- If it is still open and asks nothing: "The app was asked to close, but it is still open. To end it without saving, say “force quit
  NAME”."
- "Force quit NAME" ends it at once, and what is not saved in it is lost. In safe mode openctrl asks first: "Force quit NAME?" / "It
  ends at once. What is not saved in it is lost."
- An app that a browser made out of a website: "It runs inside BROWSER, so openctrl cannot end it alone. Say “force quit BROWSER” to
  end everything that is open there."
- The Finder and the Explorer are never ended: "NAME also shows your desktop, so openctrl does not end it. Say “close NAME” to
  close its windows."
- "Close", "close it" and "close all apps" are no such command. "Close window" and "close tab" are
  [shortcuts](#keys-and-shortcuts), and "close this" is one of the [everyday words](#everyday-words).

## Sound, brightness, music and colors

`THING` for sound is `sound | volume | audio`.

### Sound

| Pattern | What it does | Answer |
|---|---|---|
| `mute [it]`, `mute THING \| computer \| mac \| pc \| laptop` | Switches the sound off | "The sound is off" |
| `turn \| switch off THING`, `turn \| switch THING off`, `disable THING`, `THING off` | The same | "The sound is off" |
| `unmute [it]`, `unmute THING \| computer \| mac \| pc \| laptop` | Switches the sound on | "The sound is on" |
| `turn \| switch on THING`, `turn \| switch THING on`, `enable THING`, `THING on` | The same | "The sound is on" |
| `louder`, `make it \| sound \| volume \| music louder` | One step louder | "Louder" |
| `turn \| switch up THING \| it \| music`, `turn \| switch THING \| it \| music up`, `increase \| raise THING \| it \| music`, `THING \| music up` | The same | "Louder" |
| `quieter`, `make it \| sound \| volume \| music quieter` | One step quieter | "Quieter" |
| `turn \| switch down THING \| it \| music`, `turn \| switch THING \| it \| music down`, `decrease \| lower \| reduce THING \| it \| music`, `THING \| music down` | The same | "Quieter" |
| `[VERB] THING [to \| at] N [percent \| per cent \| %]` | Sets the volume | "The volume is at N percent" |

### Brightness

| Pattern | What it does | Answer |
|---|---|---|
| `brighter`, `make it \| screen \| display brighter`, `turn \| switch up [screen] brightness` (either order), `increase \| raise [screen] brightness`, `[screen] brightness up` | One step brighter | "The display is brighter" |
| `darker`, `dim [screen \| display]`, `make it \| screen \| display darker`, `turn \| switch down [screen] brightness` (either order), `decrease \| lower \| reduce [screen] brightness`, `[screen] brightness down` | One step darker | "The display is darker" |
| `[VERB] [screen] brightness [to \| at] N [percent \| per cent \| %]` | Sets the brightness. **Windows only** | "The brightness is at N percent" |

### Rules for a number

- `VERB` is one of set, turn, put, bring, make, change, raise, increase, lower, reduce, decrease.
- `N` goes from 0 to 100, in digits or words. "Hundred", "a hundred" and "one hundred" are 100.
- `to` or `at` has to be said with every verb but set, put and make, and with "up" or "down". "Turn up the volume by 10" and
  "raise the volume 10" name a step, and go to the AI.
- "Sound 40" and "audio 40" alone are no command. "Volume 40", "brightness 40", "sound 40 percent" and "sound at 40" are.
- "To", "too", "for", "tree" and "ate" alone are not heard as numbers.

### Amounts

There is only one size of a step. These words can stand in louder, quieter, brighter, darker and scrolling, and change nothing: a
little bit more, a little bit, a little more, a bit more, a little, a bit, some more, once more, more, again. "Scroll down a bit
more" is one step.

### Music and films

| Pattern | What it does | Answer |
|---|---|---|
| `play`, `play \| pause music \| song \| track`, `play or pause music` | Presses the media key for play and pause | "Pressed play or pause" |
| `stop [playing] music \| song \| track`, `turn \| switch off music`, `music off`, `stop \| pause video \| film \| movie`, `stop playing` | The same key, but only if the computer plays sound and nobody is in a call. Otherwise the AI gets the sentence | "Pressed pause" |
| `continue \| resume [playing] music \| song \| video \| film`, `continue playing`, `unpause music \| video`, `start playing again` | The same key, but only if the computer plays nothing and nobody is in a call. Otherwise the AI gets the sentence | "Pressed play" |
| `[play] next song \| track`, `skip [this] song \| track` | The key for the next track | "Next song" |
| `[play] previous song \| track` | The key for the track before | "Previous song" |

- The key goes to whatever played last. If nothing did, the system can start its own music app.
- On Windows, openctrl first asks the players that Windows shows beside the volume. It pauses each one that plays. If none does,
  the one that was used last goes on. Only if no player takes that, it presses the key.
- `pause` alone is the short word [wait](#short-words). If nothing runs: "Nothing is running. Say “press space” to pause a video".
- If playing, pausing or stopping was your last command, up to an hour ago, and nothing plays, then "continue", "resume" and "keep playing"
  press that key again. After "next song" they do not.

### Dark mode

| Pattern | Answer |
|---|---|
| `dark mode [on]`, `turn \| switch on dark mode` (either order), `switch \| change \| go to dark mode`, `enable dark mode`, `turn \| switch off light mode`, `light mode off`, `disable light mode` | "Dark mode is on" |
| `light mode [on]`, `turn \| switch on light mode` (either order), `switch \| change \| go to light mode`, `enable light mode`, `turn \| switch off dark mode`, `dark mode off`, `disable dark mode` | "Light mode is on" |

### On each system

| | macOS | Windows |
|---|---|---|
| Louder, quieter | Presses the volume key twice | 10 percent more or less. Louder also switches the sound on |
| Brighter, darker | Presses the brightness key twice | 10 percent more or less, if the display allows it |
| Volume to a number | Yes. More than 0 also switches the sound on | The same |
| Brightness to a number | No: "I cannot set the brightness of a Mac to a number. Say “brighter” or “darker”." | Yes, if the display allows it |
| Needs a permission | Accessibility, for everything that presses a key | None |

| It cannot | Answer |
|---|---|
| Mac, a speaker that tells nothing about its volume | "I pressed the key for the volume, but this speaker does not say whether it follows. If nothing changed, use the buttons of the speaker or the display." |
| Mac, volume of such a speaker to a number | "The volume of this speaker cannot be set from here. If it is in a display, use the buttons of the display." |
| Mac, mute such a speaker | "The sound of this speaker cannot be switched off from here. Try “quieter”." |
| Mac without a display of its own | "I pressed the key for the brightness, but not every display follows it. If nothing changed, use the buttons of the display." |
| Mac, dark mode | "This macOS does not let openctrl change how it looks." |
| Windows, no loudspeaker | "This computer plays no sound that could be changed." |
| Windows, display | "This display does not let apps change its brightness." |
| Windows, dark mode | "Windows did not take the change of its colors." |

- **In a call**, "mute" is your own microphone, see [In a call](#in-a-call).
- "Make it brighter" within 5 minutes after you spoke of a photo, picture, image, photograph, drawing, painting, logo or icon goes
  to the AI, if you have one. Alone, it means the display.

## Screenshots

| Pattern | What it does | Answer |
|---|---|---|
| `[take \| make \| save \| grab \| capture] [a \| an \| one] screenshot \| screenshots \| screen shot \| screen capture [now]`, also with `of [this \| entire \| whole] screen`, `of this`, `of it` | macOS: a picture of every display, one file for each. Windows: one picture with all displays. Password managers and what the person hid are not in it | "The screenshot is in FOLDER" |
| `capture screen`, `save \| capture [a] picture of [this \| entire \| whole] screen` | The same. From 0.4.0, `take`, `make` and `grab a picture` open the [editor](#pictures) instead | |
| `[VERB [a]] screenshot \| screen shot of \| from NAME [window \| app]` | Only the window of that app | "The screenshot is in FOLDER" |
| `[VERB [a]] NAME [window \| app] screenshot`, `screenshot NAME`, `capture NAME window`, `save \| capture [a] picture of NAME window` | The same. `take`, `make` and `grab` as above | |
| `screenshot of this window \| this app \| current window \| active window \| front window` | The front window | |
| `open \| show [me] \| display [this \| that \| last \| latest \| newest] screenshot [that] [you just took \| you have taken \| you made \| you saved] [now]` | Opens the last one that openctrl saved | "The screenshot is open" |

- "Only", "just" and "now" are ignored for the window of one app: "take only a screenshot of the mail app".
- `NAME` is matched as for opening. If not exactly one app fits, the AI gets the sentence.
- A file is called `Screenshot 2026-01-31 at 09.05.07.png`. If there are more with the same second, ` (2)`, ` (3)` and so on is
  added. No file is ever replaced.
- openctrl itself is not in the picture.
- From 0.4.0, the file is also among your [pictures](#in-the-library), without the words in it.
- "The last screenshot" is the last one since openctrl was started, and with several files the one of the main display. If there is
  none, the AI looks for it. Without an AI: "I have not taken a screenshot since I was started."

| | macOS | Windows |
|---|---|---|
| Folder | The one that is set in the Screenshot app of macOS, otherwise the Desktop | The folder for screenshots of Windows |
| Permission | Screen Recording | None |

If the app has no window: "This app has no open window that I could take a picture of. Open it first." If it cannot be saved: "I
could not save the picture in the folder FOLDER."

## Pictures

From 0.4.0, and for people only: no [step](steps.md) and no [tool](tools.md) does any of this. What it is good for, and how far it
is tried, stands in [Pictures](../guide/pictures.md).

These parts understand whole sentences with many ways to say one thing. So this page lists **what can be ordered,** each with
sentences that a test reads from here. Sentences in Hindi and Tamil work as well, see [Indian languages](#indian-languages).

### To take one

`VERB [a] NOUN [of WHAT] [with \| without the pointer] [in N seconds \| minutes] [and THEN]`

| Part | Words |
|---|---|
| `VERB` | `take`, `make`, `grab`, `get`, `snap`. Also `capture WHAT` without a noun. `save` and `copy` say with it what happens then |
| `NOUN` | `picture`, `photo`, `photograph`, `pic`, `image`, `snapshot` |
| `WHAT` | Nothing or `this window`: the front window. `NAME window \| app`. `[whole] screen`, `second display`. `an area`, also region, part, section, rectangle. `last area`. `whole page`, also a document, an article, a chat or a list, `from top to bottom`. `NAME button \| link \| field \| menu \| icon` and other kinds of controls, but not with `make`: "make a picture of a button" is for your AI, because it can draw one |
| `THEN` | `copy it`, `save it`, `open it`, `copy the text`. Without it, the editor opens |
| The wait | 10 minutes at most. "In a moment" is five seconds |

| You say | What it does |
|---|---|
| "take a picture of this window with the pointer in five seconds" | Waits, and the editor opens |
| "take a picture of this window without the pointer" | The same as without these words: the pointer is only in it if you ask for that |
| "save a picture of this page", "capture the search field" | The first becomes a file at once, the second opens in the editor |
| "take a long picture of this page", "take a picture of this page from top to bottom" | Scrolls and puts it together |
| "copy the words on the screen", "copy the text in this area" | Only words, to the clipboard. Not what stands in fields for passwords |

- **A second sentence may follow:** "Take a picture of this window. Put a red arrow on Save." It counts only if the editor
  understands all of it. Otherwise your AI gets the whole text.
- **"Screenshot" never opens the editor,** see [Screenshots](#screenshots).
- Not taken: "take a picture of mail" without `window` or `app`, and "make a picture of a cat on a table". These are for your AI.

### On the darker screen

Only while you choose an area or a window.

| You say | What it does |
|---|---|
| "window one", "windows one and three", "the calculator window" | Chooses windows, by number or name |
| "screen two", "this screen", "the whole screen" | A display |
| "the left half", "the top right corner of window two", "the middle", "the same area as last time" | A part |
| "800 by 600", "bigger", "smaller", "wider", "a little lower", "the top edge 50 pixels up" | Size and place |
| "area", "window", "the whole page", "copy the words" | What kind it is |
| "with the pointer", "without the pointer", "in five seconds", "no wait" | The switches |
| "then copy it", "then save it", "then edit it" | What comes afterwards |
| "make it a video", "with my voice", "without the camera", "make it a picture" | For a recording, and back |
| "only sound", "only my voice", "only the sound of the computer", "without a picture" | For a recording without a picture. "Record only my voice" begins it at once, and "record only sound" begins with both sounds, except for one that you have turned off in the bar |
| "take it", "now", "done", "start", "copy it", "save it" | Takes it |
| "undo", "cancel", "stop" | One word back, or nothing is taken. Also in the same sentence: "take it, cancel" takes nothing |

"Call this my report picture" keeps what is chosen now under that name, and so does "keep this as my report picture".

### In the editor

Only while the editor is in use. Otherwise "bigger" and "close" mean something else. Only an order that begins with `blur` or
`pixelate` brings the editor back from behind another app, within 5 minutes after it was used last. What a mark belongs to is a name
that stands in the picture, a place such as "the top right corner", or "number 5" from the list of marks. Words that a mark shows
can stand in quotes.

| Order | You say |
|---|---|
| Arrow, line, pen, marker, shape, symbol | "put a red arrow on Save", "draw a line under the price", "mark the two dates in yellow", "draw a circle around the price", "put a green check next to the price" |
| Text, bubble, steps, magnifier | "write Click here next to Save", "put a bubble on Book that says free until Friday", "number From, To and Book", "show the price bigger" |
| Hide | "hide the price", "black out the name", "blur the name", "pixelate the name", "hide the top half", "hide everything private", "turn all words into gray bars" |
| Show again | "uncover it", "uncover everything" |
| Erase, fill | "erase the sun", "make the button blue" |
| Choose, move, size | "choose number 2", "move number 5 a little to the left", "make it bigger", "turn it a little to the right" |
| Look of a mark | "make it blue", "make it thicker", "make it dashed", "make it half transparent", "use my red style", "keep this as my soft style" |
| Delete | "delete it", "delete number 2", "delete all arrows" |
| Crop and cut out | "crop it to 16 by 9", "cut off everything below Book", "trim the edges", "take out the strip between the photo and the price" |
| The whole picture | "make the picture 800 pixels wide", "turn the picture to the right", "mirror the picture", "add another picture", "put picture 3 next to this one" |
| Effects | "add a soft shadow to the picture", "put a thick red border around the picture", "black and white", "make the picture brighter", "put a spotlight on the price", "add a caption with the date and the app" |
| Back | "undo", "undo the last three things", "redo", "back to the original" |
| View | "zoom in", "show the whole picture" |
| Use | "copy it", "copy the words", "save it", "save it as a pdf", "save it as invoice march", "print it", "insert it", "close it" |

- If the editor does not find what you named, it asks. Then a place is enough, such as "on Save", or "show the numbers" and after
  that only the number.
- "Send it to NAME" gives your AI the task to send it, and "put it on slide 2" the task to change that slide. "Insert it" and a mere
  "send" paste it where you worked before, and send nothing. What is said before it is done first, and if that is not for the picture,
  as in "make a presentation about boats and send it to Mara", the whole sentence goes to your AI and the picture to nobody.
- A story, a poem, a letter, a mail or a message is never written onto the picture, in no language: "write a long story about a boat",
  "एक चिट्ठी लिखो" and "மீராவுக்கு ஒரு மெயில் எழுது" go to your AI. To have such a word on the picture, put it in quotes.
- In Hindi and Tamil the place stands beside the text: "ऊपर नमस्ते लिखो", "கீழே 'வணக்கம்' எழுது".
- A sentence that first takes a new picture or video is about that one: "take a picture of this window and put a red arrow on Save",
  "take a screenshot and send it to Mara". The open one stays as it is.
- "Show in folder", "forget the original" and "delete this picture" mean the same as in the library.
- Several orders in one sentence are one step for "undo".
- What the editor does not understand goes to your AI once. Its answer can only be orders of this table, apart from Use, Back and
  Show again.

### In the library

The first table works everywhere, the second only while the library is in use.

| You say | What it does |
|---|---|
| "show my pictures", "show my videos", "show my pictures and videos" | Opens it. "Open my pictures" opens the folder of the system |
| "show my last 5 screenshots", "find the picture with the invoice from last week", "show me the screenshot that says access denied", "find the video called Summer Holiday" | Looks for words in pictures, your own words, the app and the day |
| "open my last picture", "edit my last picture", "cut my last video" | Opens the newest one |
| "copy the last picture", "delete the picture with the invoice" | Without opening anything |

| You say | What it does |
|---|---|
| "only videos", "only those from yesterday", "only from the browser" | Fewer of them |
| "open number 2", "the second one", "select number 3" | `it` is the chosen one, otherwise the first |
| "copy it", "insert number 2", "print number 2", "copy the words from it" | Uses it |
| "add the word tax to it", "take the word tax off", "show it in the folder" | |
| "delete it", "delete numbers 1, 2 and 3", "forget the original of number 2" | The last one cannot be taken back |
| "delete all of them", "सब हटाओ", "எல்லாத்தையும் நீக்கு" | All that are shown |
| "delete the pictures", "delete all my videos" | If there are several, openctrl asks which one. "All of them" is an answer. Such a sentence never goes to the AI for the app behind the library |

"Save number 2 as invoice", "next page", "scroll down", "open a file" and "undo" work there, too.

### Ways with a name

| You say | What it does |
|---|---|
| "keep this as my report picture", "remember this way as my report picture" | Keeps how the last one was taken. 50 at most, 60 letters each |
| "take my report picture", "record my lesson video", "my report picture" | The same again. Only names that you kept count |
| "rename my report picture to weekly picture", "forget my report picture", "show my presets" | |

They also count with a picture or a video in front. There "keep this as" needs a name that ends with picture, screenshot, photo, image,
video, recording, sound or audio, because "keep this as my soft style" is about the look of a mark.

## Videos

From 0.4.0, for people only. How far it is tried, and what it is good for: [Videos](../guide/videos.md).

### To begin a recording

`VERB [WHAT] [with \| without SOURCE [and SOURCE]] [in N seconds \| minutes] [and THEN]`

| Part | Words |
|---|---|
| `VERB` | `record`, `film`, `start recording`, `make \| take \| shoot \| create a video of`, `start \| make a [screen] recording [of]` |
| `WHAT` | `this`, `this window`, `this page`, `the [whole] screen`, `the second display`, `NAME window \| app`, `an area`, `only sound`, `only my voice`, `only the sound of the computer`, `what I do`, `everything that happens`. Without it, the window in front |
| `SOURCE` | `my voice` (microphone, commentary), `the sound of the computer` (sound, audio), `the camera` (webcam, my face, me), `the pointer` (mouse, clicks), `everything`. Also `with only my voice`, `with only the sound of the computer`, `without sound` |
| `THEN` | `save it`, `copy it`, `open it`. Without it, the bar offers them |
| The countdown | 3 seconds at least, 10 minutes at most |

| You say | What is recorded |
|---|---|
| "record this window", "start recording" | The window in front, with the sound of the computer and the pointer |
| "record the screen", "record what I do" | The display with the window in front, with the same two. For another one say "record the second display" |
| "record the whole screen with the sound of the computer and the camera in the corner" | The display with the window in front, and you in a corner |
| "record my voice and the sound of the computer" | Only sound |
| "make a video of this window with my voice and open it" | The window in front. At the end the window for cutting opens |
| "record this window with only my voice" | The window in front, without the sound of the computer |
| "record the screen without sound" | The display with the window in front, and nothing is heard |

Not taken: "record" alone, "record this song", "record the meeting", "record a macro", "make a video about dogs", and every sentence
with something else in it. Nobody but you can say it: an AI, a saved task, a coding agent and "try again" begin no recording.

While a task runs, the same sentences begin a recording beside it, those of the [library](#pictures) show what is there, and "take a
picture of this" takes one. "Record an area" has to wait, and so do a picture of an area, of a whole page or of a button, and one that
goes to the clipboard.

### While a recording runs

If your voice is in it, these sentences count, alone and between two short pauses. They also count with "hey control" before them.

| You say | What it does |
|---|---|
| "pause", "pause the recording", "pause for a moment", "wait", "hold on" | Nothing is recorded |
| "go on", "continue", "continue recording", "resume recording", "start again" | It goes on |
| "stop", "stop recording", "end the recording", "finish the video", "that is all", "I am done recording" | The end. "Stop" and Esc twice also end a task that runs |
| "stop recording and save it", "end the recording and open it", "stop recording and send it to Mara" | The end, and then that with the video: save, copy, open, insert, send or cut it. "Stop and save it" counts as well, but beside a task and without your voice in the video it is for the task |
| "stop recording and make a presentation about water", "stop the recording and open the calculator" | The end, and then that as an order of its own, or as more for a task that runs. If your voice is in the video, only a presentation, opening something, a picture or a recording can follow without "hey control" before it |
| "throw it away", "discard the recording", "delete this recording", "stop and delete it" | The end, and it goes to the trash. Not "delete the video" |
| "remember this place", "mark this", "set a marker", "bookmark this", "marker" | A place to find again |

The same in Hindi and Tamil. What is recorded can be called "रिकॉर्डिंग", "वीडियो", "ரெக்கார்டிங்", "பதிவு" or "வீடியோ":

| Meaning | Hindi | Tamil |
|---|---|---|
| Pause | "पॉज़ करो", "रिकॉर्डिंग पॉज़ करो", "थोड़ी देर रुको", "रिकॉर्डिंग को थोड़ी देर रोको" | "பாஸ் பண்ணு", "ரெக்கார்டிங்கை பாஸ் பண்ணு", "கொஞ்ச நேரம் நிறுத்து" |
| Go on | "जारी रखो", "रिकॉर्डिंग चालू रखो", "फिर से शुरू करो" | "தொடரு", "ரெக்கார்டிங்கை தொடரு", "மறுபடியும் ஆரம்பி" |
| The end | "रुको", "रिकॉर्डिंग बंद करो", "वीडियो खत्म करो", "सब कुछ रोको", "बस इतना ही" | "நிறுத்து", "ரெக்கார்டிங்கை நிறுத்து", "வீடியோவை முடி", "அவ்வளவுதான்" |
| The end, and then that | "रिकॉर्डिंग खत्म करके सेव करो", "वीडियो बंद करो और सेव करो" | "ரெக்கார்டிங்கை முடிச்சு சேமி", "வீடியோவை நிறுத்திட்டு சேமி" |
| The end, and to the trash | "इसे फेंक दो", "रिकॉर्डिंग मिटा दो" | "இதை தூக்கி போடு", "ரெக்கார்டிங்கை நீக்கு" |
| A place to find again | "यहाँ निशान लगाओ", "मार्कर लगाओ", "यह जगह याद रखो" | "இங்க குறி", "இதை மார்க் பண்ணு", "இந்த இடத்தை ஞாபகம் வை" |

| And then | |
|---|---|
| `openctrl, COMMAND` | openctrl does it, and cuts the sentence out of the video |
| `openctrl` alone | The next sentence within 6 seconds is for openctrl |
| An answer to the question of a task, such as "the second one" or "yes" | Answers it, and is cut out of the video. "Ok" and a number alone count only after the name |
| Everything else | Is for the video, and nobody does anything |

Beside other sound, and in a call, less counts: [While it records](../guide/videos.md#while-it-records).

If a task runs as well, "stop", "pause", "wait", "hold on", "go on" and "continue" are for both, with your voice in the video and
without. So is "pause" for the music that plays. Whoever names the recording means only that.

Right after the end, "it", "this", "the video" and "the recording" are the one that was just kept: "cut it", "copy the video",
"delete it", "send it to Mara", "put it on slide 2", "insert the recording into the presentation", "वीडियो को स्लाइड 2 पर लगाओ",
"play it", "cut off the first second", "उसे मिटा दो", "அதை திற". Everything from the next part counts, and what the
[library](#pictures) does with a video. Not "play" or "louder" alone. "Hide" counts for what strangers may not read, such as "hide the
address", "blur my name" and "पता छुपाओ", and for everything with a time. In one sentence with the end, it counts for anything: "stop
recording and hide the sidebar".

### To cut a video

Only while the window for cutting is in use. `TIME` is "0:12", "1 minute 20", "here", "the start", "the end", "the second marker",
or "five seconds from here". Times are those of the recording and do not move after a cut. Only an order that cuts a time in seconds
or minutes brings the window back from behind another app, within 5 minutes after it was used last.

| Order | You say |
|---|---|
| Begin and end | "cut off the start", "cut off the first five seconds", "cut off everything after 1:20", "start at the second marker", "make it 30 seconds long" |
| A part | "cut out from 0:12 to 0:18", "cut out the next five seconds", "cut out everything between the two markers", "only keep this part", "cut it out" |
| Bring back | "bring it back", "bring back number 3", "bring the start back", "bring everything back", "bring my commands back" |
| Back | "undo", "undo the last three things", "redo", "back to the original" |
| Sound | "make my voice louder", "my voice to 80 percent", "the computer quieter", "mute the computer", "only my voice", "no sound at all" |
| Camera | "the camera smaller", "the camera round", "put the camera in the top right corner", "without the camera", "with the camera" |
| Pointer | "without the pointer", "show the pointer and the clicks" |
| Hide | "hide the top right corner from 0:05 to 0:20", "hide the price for five seconds", "hide the mail address from here on" |
| Show again | "show it again", "remove the second black box", "show everything again" |
| Play | "play", "pause" (while it plays, a task beside it goes on), "play from 0:12 to 0:18", "listen first", "at double speed", "normal speed" |
| Go | "go to 0:30", "next marker", "back five seconds", "a little further", "one picture back" |
| Choose | "choose the first five seconds", "select everything", "choose nothing", "deselect it" |
| The timeline | "zoom in", "closer", "zoom out", "show all of it". It changes nothing in the video |
| A picture of it | "this moment as a picture", "save this frame" |
| Use | "save it", "save it as a gif", "save a small gif", "save it at half size", "save it in 720p", "save it as lesson one", "copy it", "insert it", "close" |

- "Delete this video" deletes it. "Delete it" alone can mean a part of it, so that goes to your AI, which cannot delete a video.
- "Louder" and "mute" without "my voice" or "the computer" are the loudspeaker of your computer.
- What it does not understand goes to your AI once, as your sentence with the times. Its answer can only cut, hide and change sound,
  camera and pointer.

## Windows and displays

`THIS` is `this | it | window | this window`. All of them work on the front window.

| Pattern | What it does | Answer |
|---|---|---|
| `put \| move \| place \| snap THIS [on \| to] left [half] [side]`, `left half`, `snap left` | The left half of the display | "The window is on the left" |
| The same with `right` | The right half | "The window is on the right" |
| `maximize \| maximise [THIS]`, `fill screen` | As large as the display, without full screen | "The window fills the screen" |
| `minimize \| minimise [THIS]`, `hide THIS` | Puts it away | "The window is minimized" |
| `full screen \| fullscreen \| full-screen [mode]`, also with `go \| enter \| go to \| go into \| turn on \| switch on` before it | Full screen | "The window is in full screen" |
| `make \| put \| show THIS [in] full screen [mode]` | The same | |
| `leave \| exit \| end \| stop \| quit \| no \| turn off \| switch off \| go out of \| get out of full screen [mode]` | Back out of full screen | "The window is out of full screen" |
| `move \| put \| send \| show THIS to \| on other \| next \| another screen \| display \| monitor` | To the next display. It keeps its share of the display | "The window is on the other display" |
| `side by side`, `put \| place \| show \| arrange [these \| both \| two \| these two] windows side by side`, `put \| place \| arrange them \| these \| both \| them both \| both of them \| both of these side by side` | The two windows that you used last, left and right | "The windows are side by side" |

- "Side by side" leaves out dialogs and minimized windows. A dialog is a small window that asks something.
- "Show them side by side" goes to the AI, because it can be about two products on a page.

| It cannot | Answer |
|---|---|
| No window | "There is no window in front that I could use." |
| Only one for "side by side" | "There is only one window. Open a second one first." |
| The window is in full screen | "This window is in full screen. First say “leave full screen”." |
| Only one display | "There is no other display." |
| A window that keeps its place | "This window cannot be moved." (Mac), "This window did not go to the other display." (Windows) |
| Full screen did not come or go | "This window did not go into full screen." / "This window did not leave full screen." |

Full screen is different on the two systems:

| macOS | Windows |
|---|---|
| Every window that has the green button for it. Otherwise "This window has no full screen." | Browsers, the Explorer, and the player, the picture viewer and the terminal of Windows, with F11. In other apps: "On Windows I know the full screen of browsers, folders and a few apps of Windows only. In many other apps, “press F11” or “press escape” does it." |

## Scroll

| Pattern | What it does | Answer |
|---|---|---|
| `scroll \| page down`, `scroll \| page up` | 0.8 of a page in the front window | "Scrolled down" / "Scrolled up" |
| `scroll left`, `scroll right` | The same to the side | "Scrolled left" / "Scrolled right" |
| `go \| scroll [all the way] to [very] top \| bottom \| end [of [this \| current] page \| document \| list]`, `go \| scroll all the way up \| down` | Scrolls until nothing moves any more, at most 5 times 50 pages. In a document it presses keys instead, see [shortcuts](#keys-and-shortcuts) | "This is the top" / "This is the end". If there is still more after that: "Scrolled up" / "Scrolled down" |

- Amounts such as "a bit" can be added, see [Amounts](#amounts).
- If a page was still being built, openctrl waits up to 2 seconds and tries once more.
- If a long answer of openctrl is shown, the spoken words scroll in that, see [Cards](#cards-and-long-answers).
- "Scroll down to the comments" goes to the AI.

## Everyday words

People rarely say the short pattern of a table. These sentences mean the same as a command from above. They are looked at last, so
nothing in the tables above changes its meaning because of them, and only a whole sentence counts.

| You say | The same as |
|---|---|
| "zoom in a bit", "zoom in closer", "zoom in on this page", "make the page bigger" | `zoom in`. The same with `zoom out` |
| "make the page the normal size", "zoom back to normal", "reset the zoom level", "zoom to 100 percent" | `normal size` |
| "scroll further down", "move the page up", "go down a little" | `scroll down`, `scroll up`. "Go down" alone goes to the AI |
| "scroll back to the top", "take me back to the top of the page", "go down to the end of this page" | `go to top`, `go to end` |
| "go back a page", "load this page again", "refresh the page once more" | `go back`, `reload` |
| "close this", "close this page" | The tab in a browser or a file manager, elsewhere the window in front: "Closed the tab", "Closed the window" |
| "open that tab again", "bring back that tab", "reopen the last closed tab", "open another tab" | `reopen tab`, `new tab` |
| "make the video full screen", "play the video in full screen", "video full screen" | Presses the only button in the window that is called "Full screen" or the like. If there is none, the AI gets the sentence |
| "window minimize", "minimize this app", "make this window as big as possible", "go back to full screen" | `minimize`, `maximize`, `full screen` |
| "more volume", "bring the volume up", "make the sound higher", "make the music softer", "less volume" | `louder`, `quieter` |
| "mute everything", "put the sound on mute", "silence the laptop", "take the mute off", "sound back on" | `mute`, `unmute` |
| "full volume", "half volume", "set the brightness to maximum" | 100 or 50 percent |
| "volume 60, no, 45" | 45 percent. The second number counts |
| "switch back to light mode", "dark mode again", "use dark mode", "bring back light mode" | `light mode`, `dark mode` |
| "more brightness", "screen brighter", "bring the brightness down" | `brighter`, `darker` |
| "go to the next song", "skip to the next track", "go back to the last song", "play the previous song again" | `next song`, `previous song` |
| "print this out", "take a print of this", "print one copy" | `print this` |
| "take a screen short of this window" | `take a screenshot of this window`. Speech to text often writes "short" |
| "show the screenshot I just took" | `open screenshot` |

What can stand around them:

- "Please", "the", "my", "just" and "now", the words from [Words around a command](#words-around-a-command), and at the end
  "yaar", "bhai", "bro", "na" and "da".
- The same words twice: "louder, louder". It stays one step.
- The reason, before or behind it, if it fits: "louder, I can't hear anything", "the text is too small, make it bigger", "mute the
  sound, a call is coming", "reopen that tab, I closed it by mistake". "Close this, it's too loud" goes to the AI. "The phone is
  ringing, pause" is `stop the music`: if nothing plays, nothing begins.

Left to the AI, although they look alike: "zoom in a bit on the roof in the photo", "close this deal with a kind mail", "close it",
"make it bigger", "make the letters larger, I can't see them" (that can mean the whole system), "last song", "turn off the
video" (in a call that is the camera), "half the volume" and "turn the volume down to half" (half of what it is now, and not 50
percent), "continue", "more", "less".

## Sums

openctrl works out a sum by itself if the whole sentence is one. The answer stands in the bar, such as "18% of 2,450 = 441", and the
next command knows it: after "18 minus 23", "add 11 to that" is a task for the AI with the -5.

`N` is a number: 30, 2,450, 1,00,000, 4.5, $5, 5 €, ₹1,200, Rs. 500, "twelve", "forty five".

| Pattern | For example |
|---|---|
| `N + N`, `N * N`, also several and with brackets | "8+3+7+6", "2 * (3 + 4)" |
| `N plus \| minus \| times \| multiplied by \| divided by N` | "18 minus 23", "12 times 4" |
| `N - N`, `N / N`, `N x N`, with a question around them | "what is 100 - 35", "how much is 90 / 4", "7 x 8 =" |
| `N % \| percent of N` | "18 percent of 2,450", "15% of 60" |
| `half \| a third \| a quarter of N` | "half of 90" |
| `add N and \| to N`, `add up \| the sum of \| the total of N, N and N` | "add 12 and 30", "add up 3, 4 and 5" |
| `subtract N from N`, `take N away from N` | "subtract 5 from 20" |
| `multiply N by N`, `the product of N and N`, `divide N by N` | "divide 90 by 4" |

- **Questions around it:** "what is", "what's", "how much is", "calculate", "work out", "solve", "tell me", and "equals", "=", "in
  total" at the end. The polite words from [Words around a command](#words-around-a-command) too.
- **In Hindi and Tamil,** with digits, in their own letters or in Latin ones: "2450 का 18 प्रतिशत कितना है", "12 और 30 जोड़ो", "20
  में से 5 घटाओ", "90 का आधा", "2450ல 18 சதவீதம் எவ்வளவு", "12 உம் 30 உம் கூட்டு", "90ல பாதி". The words stand in
  `crates/openctrl-core/src/indian/sums.rs`. Nobody who speaks these languages has checked them yet.
- **Exact.** openctrl reckons with whole numbers only, so 0.1 + 0.2 is 0.3. If the digits behind the point never end, or are more
  than 12, the answer has two of them, or three that are not zero, and says so: "10 ÷ 3 = 3.33, rounded". Half goes up. Money has
  two or none. Times and divided come before plus and minus. By zero: "Nothing can be divided by zero."
- **Point and comma.** Most numbers can be read in one way only. "2,450" can be two thousand or two and a half: the language and
  the country of your system decide, in a sentence in Hindi or Tamil it is a comma between thousands, and if nobody knows, the AI
  gets the sentence. The answer holds the digits together as you did, "1,00,000" or "100,000". Without any in the sum, there are
  none in the answer.
- **Money** of one kind: "$5 + $7", "three times ₹200", "20% of 80 €". "$5 + 3 €" goes to the AI.

Left to the AI, because they are no sums or can be something else: "add 8+3 in the calculator" and "type 8+3" (there the app is
meant), "12-30" and "10 - 12" (a range), "3.5 - 4.0" (two versions), "12/5/2026", "1-800-555-0100", "4 x 4", "what is 4x4" (a kind of car), "24/7", "500 - 20%" (of
what?), "5 km + 3 km", "2 plus 3 times 4" said aloud (nobody hears brackets), "add 3 eggs and 4 apples".

A sum can also belong to what was said before, and then openctrl does not answer it alone:

| When | What happens |
|---|---|
| Behind "and", "then", "also" or "no", such as "and then 8+3" | The AI gets it. It can be for the calculator that was just opened |
| The AI has asked something last, or you have just said "no" | The AI gets it, as the answer |
| Spoken within a minute after a dictated text | As with every sentence there: it is written, or done, and then openctrl works it out |
| While a task or a coding agent is at work, spoken | The task or the agent hears it, like all you say then |
| While something still opens, next to another sentence for the AI | The AI gets both as one |
| While you choose an area of the screen for a picture or a video | The answer stands in the bar, and the area stays. "12 by 12" and "12 x 12" are a size there |
| While numbers stand on the screen | openctrl works it out. "1 + 1" is not the number 11 |
| While a picture is open | openctrl works it out. Only if a mark has the number 5, or a 5 can be read on the picture, "add 3 to 5" puts the step 3 there |

## Click and choose by name

| Pattern | What it does | Answer |
|---|---|---|
| `click \| press \| tap \| hit \| push [on \| at] NAME` | Presses it | "Pressed X" |
| `double click \| double tap [on \| at] NAME` | A double click | "Double-clicked X" |
| `right click [on \| at] NAME` | The right mouse button | "Right-clicked X" |
| `also select \| choose \| pick NAME`, `also click \| press \| ... NAME`, `command click NAME` | Adds an entry of a list to what is selected | "Also selected X" |
| `control click NAME` | Mac: a right click. Windows: adds it to what is selected | |
| `select \| choose \| pick NAME` | Presses it, but only if the **whole** name fits | "Pressed X" |
| `tick \| check NAME` | Ticks a box or switches a switch on. If it is on already, it stays on | "Pressed X" |
| `untick \| uncheck NAME` | The opposite | "Pressed X" |

An X with more than 40 letters is cut in the answer. Something without a name gives "Pressed it".

### How a name is found

1. Only the front window counts, and only what can be used there. On a Mac also the menu bar.
2. `the` is ignored, `okay` and `ok` are the same, and `one` to `nine` are the same as the digits.
3. The whole name goes before its beginning, and that before words in the middle of it.
4. What can be pressed goes before plain text.
5. If something else covers it, such as a banner of the page, it does not count.
6. If several fit equally well, each gets a number, and you say the number.
7. The name can have one of these 15 words before or behind it, which says what kind of thing it is: button, link, tab, field,
   line, box, checkbox, switch, option, menu, item, list, row, icon, picture. "Click the save button" finds only buttons.

- "Tick the box" or "check the checkbox" without a name works if there is only one box.
- "Click it", "click this", "click that", "click here", "click there", "click one", "check it", "check this", "check that" and
  "check one" are for the AI, because they only point.
- A button that cannot be used: "“X” is switched off."
- Something that is not in a list: "This is not in a list. Only things in a list can be selected together."

### Menus of the menu bar, macOS only

If nothing in the window is called exactly so, openctrl looks in the menu bar at the top of the screen.

| You say | What happens | Answer |
|---|---|---|
| `click file`, `click the file menu` | Opens that menu | "Opened the menu file" |
| Then `click NAME`, `select NAME`, `show numbers` and a number | Chooses an entry. An entry with more entries opens those | "Pressed X" |
| `press escape` | Closes the menu | "Closed the menu" |
| Any other key | Nothing | "A menu is open.\nSay what you want in it, or press escape." |

Every other command closes the menu first.

### If another window came up

A window can come to the front while you speak. Then nothing is clicked or typed in it:

- "APP came to the front.\nSay it once more if you mean this window."
- "APP shows a new window.\nSay it once more if you mean this window."

Showing numbers or the grid, and the numbers of "show numbers", are not held back by this. A number of the grid is.

### In a call

While another program uses the microphone, these words mean your own microphone, and never the sound of the others:

```
mute | unmute [it | me | myself | my mic | my microphone]
mic | microphone on | off
turn | switch on | off my mic | microphone      (either order)
```

The same in the [Indian languages](#everyday-orders), as in "mic off pannunga" and "mute करो". And so do the
[everyday words](#everyday-words) for it, such as "I'm in a meeting, mute", "call aa raha hai mute karo", "turn off mute" and "unmute
again", as long as they name neither the sound nor the computer, a song or a video.

"Mute all" and "mute everything" are for the AI in a call, because they can also mean the microphones of the others.

openctrl presses the button for it in the front window, if that is the app with the call. Otherwise: "Do you mean your call or the
sound?\nBring the call to the front and say “click mute”, or say “mute the sound”."

## Numbers and the grid

### Numbers

`show [me] numbers`, `numbers`, also with `again` or `once more`, puts a number on everything in the front window that can be
pressed.

| You say then | What happens |
|---|---|
| `7`, `number 7`, `click 7`, `press number 7` | Presses it |
| `double click 7`, `right click 7`, `right click on 7` | A double click or a right click |
| `also 7` with click, select, choose or pick, such as `also click 7` | Adds it to what is selected in a list |
| `drag \| move [from] 7 to \| onto \| into \| on 12` | Drags the one to the other. Answer: "Dragged it there" |
| `stop`, `no` | "Left as it is" |
| Anything else | A new command, and the numbers go away |

- They count from the top left to the bottom right, line by line, up to 400 of them. After 60 seconds they go away by themselves.
  While you type or speak into the bar, that time begins anew. They also go when you scroll, or click or type somewhere else.
- The numbers 30, 40, 50, 60, 70, 80 and 90 are never given, nor 130 and so on. "Fifty" sounds like "fifteen", so "50" is taken as
  15.
- If it moved or changed meanwhile: "It is not there any more. Say “show numbers” again."
- If there is nothing: "I see nothing here to press."
- In the Finder, files cannot be dragged: "Files cannot be dragged here.\nSay “copy”, open the other folder, and say
  “press command option V”."

### The grid

`show [me] [a] grid`, `grid`, also with `again` or `once more`, lays numbers over the whole front window. It is for places without
a name, such as a drawing or a game.

| You say then | What happens | Answer |
|---|---|---|
| A number | A finer grid in that cell. A number in the finer grid is a click | "Clicked there" |
| `click 7`, `double click 7`, `right click 7` | At once, also in the first grid | "Clicked there", "Double-clicked there", "Right-clicked there" |
| `drag \| move [from] 7 to 12`, `draw [a \| one] line from 7 to 12`, `draw from 7 to 12` | Drags with the mouse button down | "Dragged it there" |

- A cell is about 120 by 90 points at first, and about 30 by 24 in the finer grid. There are at most 92 cells, so no number has
  three digits.
- If the window looks different by now: "It looks different there now. Say “show grid” again."
- If it moved: "The window has moved, or another one is in front. Say “show grid” again."
- The grid needs a picture of the window. Without one: "I cannot see this window, so I cannot put a grid over it." On a Mac it
  adds "In the settings of your Mac, openctrl needs the permission for Screen Recording."

## Keys and shortcuts

### Keys by their name

```
press | hit | push | tap   [shift] [alt | option] [control | ctrl] [command | cmd | windows | win]   KEY   [key]   [once | twice | N times]
```

| KEY | Notes |
|---|---|
| enter, return | |
| escape, esc | |
| tab | |
| space, spacebar, space bar | |
| backspace, back space | |
| delete | On a Mac it deletes what is before the caret, as on its keyboard |
| forward delete | Deletes what is behind the caret |
| up, down, left, right | Also with `arrow` before or behind |
| page up, page down, home, end | |
| f1 to f12 | Also "f 5" |
| one letter or digit | Only with one of the four other keys, or as below |

- `enter`, `escape` and `backspace` also count alone.
- `plus` and `and` can stand between the keys: "press control plus shift plus T".
- `N times` goes up to 20. With a larger number the sentence is no such command.
- Answer: "Pressed Control C". The names are Control, Alt, Shift, and Command on a Mac or Windows elsewhere.
- If another window comes up between two presses, openctrl stops: "APP came to the front.\nI stopped after 3 of 10 times."
- Return in a chat or a form can send something, and then the [safety rules](../guide/safety.md) can ask.

**One letter alone.** `press B`, `press letter B` or `press B key` presses that letter or digit if nothing in the window is called
so. It is for players and slide shows. In a mail or chat app it is never taken, because one letter can delete or archive there.
With "click" or "tap", while the caret is in a text, and in a sheet it is taken only if you say "key".

### Shortcuts by what they do

`THIS` is nothing, `it`, `this`, `that` or `here`.

| Pattern | macOS | Windows | Answer |
|---|---|---|---|
| `[go] back`, `go back one page` | Command + [, in a browser Command + Left | Alt + Left | "Went back" |
| `previous page` | A button of that name, otherwise the same as "back" | The same | "Pressed X" / "Went back" |
| `go forward [one page]` | Command + ], in a browser Command + Right | Alt + Right | "Went forward" |
| `reload \| refresh [THIS \| [this \| current] page \| tab]` | Command + R | Ctrl + R | "Loaded again" |
| `[open [a]] new tab` | Command + T | Ctrl + T | "Opened a new tab" |
| `[open [a]] new window` | Command + N | Ctrl + N | "Opened a new window" |
| `close [this \| current] tab` | Command + W | Ctrl + W | "Closed the tab" |
| `[go \| switch to] next tab` | Control + Tab | Ctrl + Tab | "This is the next tab" |
| `[go \| switch to] previous tab` | Control + Shift + Tab | Ctrl + Shift + Tab | "This is the tab before" |
| `reopen [last \| closed] tab` | Command + Shift + T | Ctrl + Shift + T | "Opened the tab again" |
| `[go to] address bar \| address field` | Command + L | Ctrl + L | "Say “type” and the address, or what to search for" |
| `next page` | The button "next page" or "next" of a web page | The same | "Pressed X" |
| `copy THIS` | Command + C | Ctrl + C | "Copied" |
| `cut THIS` | Command + X | Ctrl + X | "Cut" |
| `paste THIS` | Command + V | Ctrl + V | "Pasted" |
| `undo` | Command + Z | Ctrl + Z | "Pressed undo" |
| `redo THIS` | Command + Shift + Z | Ctrl + Y | "Pressed redo" |
| `select all \| everything` | Command + A | Ctrl + A | "Selected all" |
| `save [it \| this \| file \| document]` | Command + S | Ctrl + S | "Saved in the app in front" |
| `find on \| in [this] page` | Command + F | Ctrl + F | "Say “type” and the word to find" |
| `print [it \| this \| page \| document]` | Command + P | Ctrl + P | "Ready to print. Say “print” once more to print it" |
| `print` again, while the print window is open | Its button | Its button | "Printing" |
| `zoom in` | Command + + | Ctrl + + | "Zoomed in" |
| `zoom out` | Command + - | Ctrl + - | "Zoomed out" |
| `normal size`, `actual size`, `reset zoom` | Command + 0 | Ctrl + 0 | "Back to the normal size" |
| To the top or the end, in a document (see [Scroll](#scroll)) | Command + Up / Down | Ctrl + Home / End | "This is the top" / "This is the end" |
| `delete [last \| that] word` | Option + Backspace | Ctrl + Backspace | "Deleted the word" |
| `[type \| start \| begin \| insert \| add \| make] [a] new line` | Shift + Return, in a document Return | The same | "New line" |
| `[type \| start \| begin \| insert \| add \| make] [a] new paragraph` | The same, twice | The same | "New paragraph" |
| `close [this \| current] window` | Its button, otherwise Command + W, in a browser Command + Shift + W | Its button, otherwise Alt + F4 | "Closed the window" |
| `next slide`, `previous slide` | A button of that name, otherwise Page Down / Page Up | The same | "Pressed Page down" / "Pressed Page up" |
| `next \| previous photo \| picture \| image` | A button of that name, otherwise Right / Left | The same | "Pressed Right" / "Pressed Left" |
| `open start`, `open \| show start menu`, `press \| hit \| push \| tap windows \| win key \| button`, `press windows` | No | The Windows key | "Opened Start" |

`go to`, `show me` and `show` can stand before next page, slide, photo, picture and image, and before the previous ones except
"previous page".

### Where a shortcut does something else, or nothing

| Shortcut | Where | What happens |
|---|---|---|
| Back, forward, reload, pages, tabs, new window, address bar | Neither a browser nor a file manager | The AI gets the sentence. The same keys mean other things there |
| Previous page | A page that has pages of its own, such as a PDF or "Page 3 of 7" | The AI gets it. "Back" would leave the form |
| Next page | No such button, or no browser | The AI gets it |
| Zoom | Documents and sheets | The AI gets it. There the keys can change letters or delete cells |
| Address bar | Explorer | "I do not type there.\nSay “click Downloads” for a folder in the list on the left, or “double click” and the name of a folder." |
| Find on page | On Windows, a mail program in which Ctrl + F forwards the mail | "The keys for that forward the mail here.\nSay “click search” to look through all mails." |
| Next slide, next photo | The caret is in a text | The AI gets it |
| New line | A field with one line | "This field has only one line." |
| New line | No text field | "The caret is in no text.\nSay “click” and the name of the field first, or “show numbers”." |
| Copy, cut | Nothing selected | "Nothing was copied.\nSelect something first." |
| Cut | Files in the Finder | "Files cannot be cut here.\nSay “copy”, open the other folder, and say “press command option V”." |
| Delete, backspace | Files in the Finder | Moves them to the Trash with Command + Backspace, and the rules ask first |
| Save, close tab or window, back, forward, reload | The app asks something | "It asks something first.\nSay “click” and the name of the button." |
| Print | A window that asks something is open, and it has no button for printing | The same |

## Type a text

```
[please | now | then | okay | ok | can you | could you | just]   type [in]   TEXT   [in | into | on   the NAME field | box | bar | area | line]
```

| You say | What is written |
|---|---|
| `type hello world` | hello world, where the caret is |
| `type Hello, Sam.` | Hello, Sam. The dot stays, because there is another sign |
| `type hello.` | hello. Speech ends every sentence with a dot, and most people do not want it in a field |
| `type "hello"` | hello. Quotes around the whole text are left out |
| `type shoes in the search field` | shoes, into the field with this name. If it is a search field, the old search is replaced. "Type shoes into search" is the same |
| `type the numbers are wrong in the subject` | The text into "subject", if a field is called so. A name of a field has at most 5 words |
| `type sam at example.com in the to field` | `sam`, `@` and `example.com` in one word. Only in fields for mail addresses |
| `type spelled S A R A` or `type spelt S-A-R-A` | Sara. At least 3 letters. With digits among them, a code in capital letters |

- The answer is "Typed it". Nothing is sent, and Return is never pressed.
- In a sheet the text goes into the chosen cell. Where openctrl cannot write into a cell: "This is a cell of a sheet, and I cannot
  write into it yet."
- `type` writes only what you said. These go to the AI, which has to think of a text first:
  - "Type something", "type it", "type this", "type that", "type what", "type something about dogs", "type something like that".
  - `a`, `an`, `my`, `some`, `another`, `the`, `something` or `today's`, with one of these words among the first five: message,
    messages, reply, answer, response, email, mail, letter, note, text, paragraph, sentence, sentences, poem, story, summary,
    essay, list, comment, caption, address, name, number, date, time, same, translation. "Type a reply to Sam" is such a one.
    "Type my name is Sam" is not: with is, are, was, were, has, have, will or can behind it, `my` and `the` say it themselves.
  - "Type in the search field hello", with the field first.
  - A text that ends with an order that can be nothing else: "type hello and press enter", "type hello and send it".
- "Type I will sign it and send it back" can be a text or an order. It is written, unless the end says press, hit, click or submit,
  or "send it to" somebody.

### Signs by name

Only in a **spoken** text.

| You say | Sign | In `type` | In `replace` and `insert` |
|---|---|---|---|
| comma | , | yes | yes |
| full stop | . | yes | yes |
| question mark | ? | yes | yes |
| exclamation mark, exclamation point | ! | yes | yes |
| open bracket, close bracket | ( ) | yes | yes |
| open quote, open quotes, close quote, close quotes | " " | yes | yes |
| new line, new paragraph | One line, or two | yes | no |
| period | . | no | yes |
| colon | : | no | yes |
| semicolon, semi colon | ; | no | yes |
| dash | - | no | yes |
| at sign | @ | no | yes |
| slash | / | no | yes |
| underscore | _ | no | yes |

- It stays a word behind `a`, `an`, `the`, `this` or `the word`: "type the word comma".
- "New line" stays words behind my, your, our, his, her, their, its, and before "of": "our new line of shoes".
- In a field with one line, a new line is refused: "This field has only one line."

### Going on with a text

For 60 seconds after `type`, with the caret still there, the next **spoken** sentences belong to the text. They are written, unless
they sound like an order. openctrl does not ask which of the two you mean.

It sounds like an order if, after "please", "now", "then", "and", "ok", "okay", "so", "also" or "hey", it begins with:

- one of these verbs: open, close, go, search, find, look, click, press, show, scroll, play, pause, start, stop, make, create,
  draw, switch, turn, set, add, move, copy, paste, cut, save, select, choose, change, replace, fix, correct, translate, summarize,
  explain, read, check, take, visit, launch, download, undo, redo, print, minimize, maximize, zoom, type, write, insert, reply,
  attach, underline, italicize, highlight;
- what, who, whose, where, when, why, how, which and similar, with a question mark at the end;
- "tell me", "can you tell me", "can you show me", or "can you" with explain, translate, summarize or scroll;
- "delete" or "remove" with a part of the text: "delete the last sentence";
- words that correct: "no, I meant Kim", "no, make that six";
- an order to make a presentation or to change one, also in Hindi and Tamil: "पानी पर एक प्रेजेंटेशन बनाओ", "ஒரு ppt பண்ணு". "I
  need a presentation" is none, because it can be the next sentence for somebody.

"No, not Sam, Kim" corrects a name that stands in the text. "Send it", "okay, send the message now" and the like are always
orders. Delete, buy and share are not in the list, so a sentence that begins with them is written: "scratch that" takes back a
text, but nothing takes back what was deleted.

## Change words in a text

They change the text in the one field that has the caret, and nothing else. Words that begin such a command politely are the same
as for `type`.

| Pattern | What it does | Answer |
|---|---|---|
| `replace [the word \| the words] A with \| by B` | Puts B where A stands | "Changed it" |
| `change the word \| the words A to \| into B` | The same. "The word" has to be said | "Changed it" |
| `insert B before \| after \| behind [the word \| the words] A` | Adds B | "Changed it" |
| `delete \| remove the word \| the words A` | Takes A out | "Took it out" |
| `select the word \| the words A` | Marks A | "Selected it" |
| `capitalize \| capitalise [the word \| the words] A` | A with a capital letter | "Changed it" |
| `scratch that` | Takes out what openctrl typed last | "Took it out" |
| `delete that`, `remove that` | Takes out what is selected. If nothing is, the same as "scratch that" | "Took it out" |

- Capital letters and signs of A do not matter. B is written with a capital letter if A had one there.
- B can be spelled: "replace Sarah with S A R A". It can be a [sign](#signs-by-name): "replace and with a comma".

| | Answer |
|---|---|
| A stands there more than once | "These words are there more than once.\nSay some of the words around them too." |
| A and B are the same | "I heard the same word again.\nSay it letter by letter, such as “replace X with S A R A”." |
| Nothing would change | "It is written like that already." |
| "Delete that", and openctrl cannot see what is selected | "I cannot see what is selected here.\nSay “press backspace” to take that out, or “scratch that” for all that I typed last." |
| A is not there, no AI | "I do not find these words where the caret is.\nSay them as they stand there. ..." |

For the AI, because somebody has to think of the words or something else is meant:

| Sentence | Why |
|---|---|
| "delete it", "capitalize it" | They only point |
| "delete the file", "change the title to Report" | Without "the word" it can be a file, a mail or a menu |
| "replace five with a better word", "with something shorter", "with another name" | They describe the word |
| "insert a short apology after Kim", "insert my address before ..." | They describe the text. To insert just these words, say "insert the words a short apology after Kim" |
| "insert two rows after ...", "insert a page break before ..." | Rows, columns, cells, tables, pages, pictures, charts, links, breaks |
| "insert a new line after Kim" | In a chat, a new line can send |
| "replace five with six in the subject" | It names another field |

## Take back what was done

| Pattern | What it does |
|---|---|
| `undo` | Presses the undo keys in the front window |
| `undo it \| this \| that` | Takes back what openctrl did last, up to 5 minutes ago. After a typed text it presses undo. After "close tab" it opens the tab again. For anything that no key takes back, the AI does it. If openctrl did nothing in that time, it is the same as `undo` |
| `put \| take it \| this \| that back` | The AI puts it back, except as the next two rows say |
| "take that back", "undo the last change", "revert that", "undo करो", "इसे वापस लो", "அதை திரும்ப எடு", and the like | If a presentation was made or changed last, or a picture was saved: the same as `undo that`. In the editor, the window for cutting and the library they take back what was done there |
| "put it back", "go back to the old version", "पहले जैसा कर दो", "பழையபடி மாத்து", and the like | Only if a presentation was made or changed last: the same as `undo that` |
| "do it again", "redo that", "bring it back", "I want it back", "इसे वापस लाओ", "திரும்ப கொண்டு வா", and the like | Only after "undo that" took back a presentation or a saved picture: brings it back. Up to 5 minutes later, until something else is done |
| "try again", `redo` | The same, but only right after "undo that" |

- Without an AI, for something that no key takes back: "I cannot take that back without an AI.\nSay “undo”, and I press the undo
  keys in the window in front."
- After a [coding agent](../guide/mcp.md) did it: "NAME did that. Ask it to take it back, or say “undo” for the window in front".
- After openctrl or a coding agent made or changed a presentation, no AI is needed. A new one goes into the trash, and a changed
  one gets back what stood in it before. If somebody has worked on it since then, it stays as it is, and you hear that. The next
  "undo that" takes back the presentation or the change before it, until something else was done before.
- All words of such a sentence have to belong to it. "Undo the change on slide 3" goes to the AI.
- "That's not what I meant", "that was the wrong one", "wrong one", "I meant Kim", "start over" and "forget that" also make
  openctrl forget a [remembered task](../guide/saved-tasks.md) that it has just repeated.

## Short words

They count only if nothing else is said. These words can stand around them and change nothing: please, um, uh, hm, hmm, mm, oh,
ah, hey, well, so, ok, okay, alright, now, just, then, and, very, really, thanks, openctrl, right.

| Meaning | Words |
|---|---|
| **Stop** | stop, cancel, abort, halt, enough, that is enough, no no no, don't, no don't, don't do that, don't do it, don't do this (also with "no" before), never mind, leave it |
| Stop, with something before it | "No", "yes", "wait", "actually", "sorry", "stop", "oops" or "hold on", and then: never mind, forget it, forget that, leave it, don't, better not, I'd rather not, I would rather not, I changed my mind, I have changed my mind |
| **Wait** | wait, hold, pause, hold on, hang on, hold up, not yet, one second, a second, one moment, one minute (also sec, min), give me a minute, stop for a second, wait a bit, wait a little |
| **Go on** | go on, keep going, continue, carry on, resume, go ahead, proceed, keep working, you can go on, you can continue, go on with it, go on with that, continue with it, continue with that, continue the task, resume the task, finish it, finish the task, do it, and with "yes" before: do it, do that, go on, go ahead, continue, keep going |
| **Again** | try again, yes try again, try it again, try that again, try once more, try it once more, one more time, retry |
| **Yes** | yes, yeah, yep, yup, sure, of course, ok, okay, alright, okay please |
| **No** | no, nope, nah, not that, not this, not that one, not this one, not like that, wrong, that's wrong, this is wrong, that was wrong, not right, that's not right, that's not it, incorrect |
| **Friendly** | thanks, thank you, thanks a lot, thank you so much, no thanks, great, good, nice, cool, perfect, wonderful, excellent, awesome, good job, great job, nice job, good work, well done, that's good, that's great, that's right, I see, got it, all good |
| **Leave** | bye, bye bye, goodbye, good bye, good night, that's all, that was all, that's it, nothing else, nothing more, I'm done, we're done, go away, stop listening, don't listen, close openctrl, hide openctrl, close the bar, hide the bar |
| **Afresh** | forget that, forget it, forget everything, forget all that, forget what I said, forget the conversation, start over, start afresh, start fresh, start again from scratch, new conversation, start a new conversation, clear the conversation. "New chat" is for the AI, because the app in front may have such a button |

Around "stop" these can stand as well: it, that, this, no, yes, everything, all, wait, there, here, can, could, would, you, at once,
immediately, quickly, the, of, task, work, working, agent, agents, coding, that's, I said, sorry. "Okay, can you stop it right there
please" and "stop the agent" are a stop.

**While a task runs,** more words end it, because nothing else can be meant then: "quit", "end it", "stop writing", "stop making slides",
"stop the presentation", and the same with story, poem, letter, text, report, essay, document, mail and message. In Hindi and Tamil it
is the same: "लिखना बंद करो", "इसे बंद करो", "கதையை நிறுத்து". "Stop after the third slide" says more about the work, so the AI gets it.

### What they do

| | While a task runs | After a task that is not finished | While numbers are shown | Otherwise |
|---|---|---|---|---|
| Stop | "Stopped" | "Left as it is" | "Left as it is" | "Nothing is running" |
| Wait | The task waits: "Say “go on” when I should continue" | "Say “go on” when I should continue" | "Nothing is running" | "Nothing is running" |
| Go on, again | The task goes on | The task goes on | | "Again" repeats a local command that failed. "Go on" goes to the AI, because nothing here is unfinished |
| Yes | The task goes on | The task goes on, up to 1 hour later | | Nothing, or the answer to what openctrl asked back |
| Friendly words | The task goes on, unless it was paused with "wait" or "no" | Nothing | | Nothing. The card goes away |
| No | The task waits: "What should I do instead?" | "Left as it is" | "Left as it is" | "What should I do instead?" |
| Leave | The task goes on, and listening ends with it. "Stop listening" ends listening at once | The bar closes | The bar closes | The bar closes |
| Afresh | The task ends, and openctrl forgets what was said before | "Forgotten. We start afresh" | "Forgotten. We start afresh" | "Forgotten. We start afresh" |

- "Stop" while an app opens: "Stopped. NAME may still open".
- "Stop" and "wait" within 2 minutes after a [coding agent](../guide/mcp.md) used openctrl, if nothing else runs: "Stopped. NAME
  does nothing more until you allow it". "Stop" with its name counts as well, such as "stop gamma". If there are several, it stops all of them: "Stopped. Your coding agents do nothing more
  until you allow them".
- "Pause" with nothing running: "Nothing is running. Say “press space” to pause a video". "Pause it", "pause this" and "pause
  that" go to the AI.
- After "no", the words that you speak within 60 seconds are joined with it: "No." and then "the other one".
- "Try again" is refused if a part may have been done already: "Part of it may have been done already. Say the command itself once
  more".
- "Go on" finds an unfinished task for 1 hour, also after a short command in between.
- "Bye" and the like close the bar only if no question of openctrl or of an app is open.
- "Stop the music", "cancel my subscription" and "don't stop" are no short words.

## Answers to a question

| Who asks | A yes by voice |
|---|---|
| openctrl in safe mode, before it sends, pays, deletes or changes access, also for a coding agent | A word that can mean nothing else: "yes", "go ahead", "do it", the name on the button. While the computer plays sound it needs the number |
| openctrl, whether a coding agent may go on after you [stopped it](../guide/mcp.md#after-a-stop) | "Yes" is enough, and all the other words below. While the computer plays sound it needs the number |
| Anybody, after 2 wrong numbers | Never while the sound plays. In silence "yes" counts again |

A "no" always works by voice.

| Meaning | Words |
|---|---|
| Yes | yes, yeah, yep, yup, confirm, confirmed, absolutely, definitely, allow, accept, approve, go ahead, do it, do that, and the name on the button |
| Yes, with what it does | In safe mode also: "yes, order it" to "Pay", "yes, remove them" to "Delete", "हाँ, भेज दो", "ஆமா, அனுப்பு", "అవును, పంపు", "ಹೌದು, ಕಳುಹಿಸಿ", "അതെ, അയക്കൂ", "হ্যাঁ, পাঠাও", "हो, पाठवा", "હા, મોકલી દો", "ਹਾਂ, ਭੇਜ ਦਿਓ", "ہاں، بھیج دو". Without the yes, "order it" is a new command |
| Yes, with words of the question | "yes, send the message", "yes, send it to Mara" to "Send this message to Mara?". Not if it names only some of several people, or if anything new is in it: "yes, send it to Sam", "yes, but tomorrow" |
| Perhaps a yes. In safe mode openctrl asks for a clear one | sure, ok, okay, right, correct, fine, agreed |
| Yes, only to the question whether an agent may go on | Also: go on, let it go on, continue, carry on, keep going, "जारी रखो", "தொடரு" |
| No | no, nope, not, don't, never, cancel, skip, neither, none, and the name on the other button |
| No, with other words | leave it, keep it, forget it, never mind, not now, "रहने दो", "வேண்டாம்", "వద్దు", "ಬೇಡ", "വേണ്ട", "থাক", "नको", "રહેવા દો", "ਰਹਿਣ ਦਿਓ", "رہنے دو". Only this one thing is left out. While nothing is asked, "leave it" and "வேண்டாம்" end the task. "Stop" and "enough" always do |
| The number | "yes 47", "yes forty seven", "yes four seven", "47th" |
| One of several | Its name or a part of it, "the first", "the second" up to "the fifth", "the last one", "number two", "option 3" |

- The number has two different digits from 2 to 9. No loudspeaker in the room can know it. A wrong one gives a new number.
- "One second" is no choice. It waits.
- Anything else that you say corrects the task, or is a new command.
- A click, a key or a choice in the first second after the question came up does not count.

| Hint on the card | When |
|---|---|
| "Say “yes”, “no”, or what to do instead" | A yes is enough |
| "Say which one: “A” or “B”", "Say which one, or something else" | Several choices |
| "Please say “yes” or “no”" | You said something like "okay" |
| "Say the number too: “yes 47”" | You said only yes |
| "That was another number. Now say “yes 58”" | The first wrong number |
| "The number was wrong twice. Say “yes” once nothing plays any more" | The second one |
| "Please say that again" | Half a sentence was heard |

If an **app** asks something, "yes" and "no" do nothing. openctrl says how to answer: "Say “click” and the name of the button."

## While the computer plays sound

Hands-free, the microphone hears a film, too. So only these count, spoken alone and within 4 seconds:

| Words | What happens |
|---|---|
| Stop, and its forms | Stops the task |
| Wait, hold on | The task waits |
| Pause | The task waits. Without a task it presses the media key. A recording that runs waits, too |
| Go on | Only with "hey control" before it, because a film says that as well |
| `play \| pause music \| song \| track`, `stop \| halt \| pause it \| music \| song \| track \| video \| film \| movie \| playback`, `stop \| pause playing` with the same, `stop playing`, `turn \| switch off` with the same, `music \| song \| track off` | Presses the media key |
| Next, next song, next track | The next track |
| Louder, quieter, turn up the volume and the like | One step |
| Mute, unmute | The sound off or on |
| "Yes" with a number of two digits. If the question is whether a coding agent may go on, also "go on 47" and "continue 47" | Answers the question |
| "गाना बंद करो", "music stop pannu", "பாட்டு நிறுத்து" and the like | Presses the media key |

While a task runs, the words about sound go to the task.

While **another program uses the microphone**, such as in a call, only "stop" counts. If you hold the key, everything counts, also
with music and in a call.

## openctrl itself

### Its windows

`please` and `the` are ignored.

| Pattern | What it does |
|---|---|
| `openctrl settings`, `open \| open up \| show \| show me your settings \| openctrl settings \| your own settings \| settings of openctrl` | Opens the settings |
| `close \| minimize \| minimise [it \| this \| that \| window \| settings \| your \| openctrl]` | Closes or minimizes the settings or the first start, but only if that window is in front |

"Open settings", "open my settings" and "your settings" are not about openctrl.

### The bar

| Pattern | What it does |
|---|---|
| `move \| put bar [to \| at \| on \| ...] top \| up \| upper \| bottom \| down \| lower \| left \| right`, also two of them for a corner | Moves the bar to that edge or corner of the display |
| `move \| put bar back \| to middle \| center \| centre` | Back to its first place |
| `move \| put \| send \| bring bar [over] to \| on other \| next \| second \| another \| left \| right screen \| display \| monitor`, also "the screen on the left" | To another display |
| `move openctrl \| yourself \| bar`, `move \| get out of the way`, `you are in the way`, `the bar is in the way` | To the top or the bottom, whichever is further away |
| `undo that` within 5 minutes | Takes it back. If a window of openctrl is in front, "undo" is about that one |

While it records, `move \| put the [recording] sign` with the same places, and `the sign is in the way`, move the sign of the recording.
"You are in the way" moves both. All of this also counts with a picture or a video open, and beside a task. In Hindi and Tamil:

| Meaning | Hindi | Tamil |
|---|---|---|
| To an edge, or to the other screen | "बार को ऊपर ले जाओ", "बार को बाईं तरफ करो", "बार को दूसरी स्क्रीन पर ले जाओ" | "பாரை மேலே நகர்த்து", "பாரை இடது பக்கம் வை", "பாரை அடுத்த ஸ்கிரீனுக்கு நகர்த்து" |
| Back to its first place | "बार को बीच में रखो", "बार को वापस ले जाओ" | "பாரை நடுவுல வை", "பாரை திரும்ப கொண்டு போ" |
| Out of the way | "रास्ते से हटो", "तुम रास्ते में हो" | "வழியை விடு", "நீ மறைக்கிற", "தள்ளி போ" |
| The sign of a recording | "साइन को बाएँ ले जाओ" | "சைனை இடது பக்கம் நகர்த்து" |
| The settings of openctrl | "अपनी सेटिंग्स खोलो", "openctrl की सेटिंग्स खोलो" | "உன் செட்டிங்ஸ் திற" |

"Move the bar up and down" is no such command. With one display: "I see only one screen" / "Say “move the bar down” if it is in
the way here."

### Drawings of openctrl on the screen

Only while something is drawn over the screen:

| Pattern | |
|---|---|
| `clear \| erase \| wipe \| take away` with it, that, this, everything, all, screen, or one of the words below | Takes the drawing away |
| `remove \| delete \| hide \| close \| get rid of` with drawing, sketch, board, mark, arrow, box, circle (also with an "s") or frame | The same |

### Cards and long answers

Spoken only, and all words have to fit. They also count up to 2 seconds after the card is gone.

| Card | Words |
|---|---|
| The end of an order | "show it", "दिखाओ", "காட்டு": brings back the window in which it ended, and does nothing in it. "Show steps", "स्टेप्स दिखाओ", "ஸ்டெப்ஸ் காட்டு" and "hide steps": the list of what was done |
| A problem with a button | The name of the button, such as "open the settings" |
| An answer | "copy", "copy that", "copy the text \| answer \| translation \| summary"; "close", "close it" |
| Numbers | "hide" |
| An update | "Update and reopen", "Not now", "OK" |
| A long answer, further down | more, show more, scroll down, scroll further, scroll on, go on reading, keep reading, continue reading, read on, page down, next page |
| A long answer, back up | scroll up, scroll back, back up, page up, previous page |

If openctrl's own window is in front and you want to click in it: "This is my own window" / "I press nothing in it. Say “close
this window” to go on."

## Which AI, and how hard it thinks

| Pattern | What it does | Answer |
|---|---|---|
| `use NAME`, `think with NAME`, `work with NAME` | Changes the AI from now on | "I think with NAME now" |
| `switch \| change [your \| the \| my \| own \| our] [AI \| model \| LLM \| agent \| brain] to NAME` | The same | |
| `use NAME as your \| my \| the AI \| model \| agent \| ...` | The same | |
| `[VERB] [your \| the \| ...] [thinking \| reasoning] effort [level] [of the model] [to] LEVEL`, `[VERB] LEVEL effort` | How hard the AI thinks | "The effort is high now" |
| `which \| what AI \| model \| LLM \| agent \| brain are you [using \| running [on] \| thinking with \| working with]`, `... do you use`, `... do you think with \| work with`, `... is this \| that \| it` | Tells it | See below |
| `what \| which effort are you using \| do you use`, `what is your effort [level]` | The same | |

- Before it can stand: please, now, ok, okay, hey, can, could, you, just, then, and, I, want. Behind it: please, now, instead,
  again, only, from now on.
- `NAME` is an agent (Claude Code, also "Claude"; Codex, also "ChatGPT"; Antigravity; OpenCode) or one of the 12 services that the
  menu "Service" in the settings names, Google Gemini also as "Gemini". Any other service counts only after you used it once. The
  name is compared by its sound. If two are equally near, the AI gets the sentence.
- `VERB` is one of set, change, switch, make, put, use, increase, raise, reduce, lower.

What openctrl says about its AI:

| The AI | Answer |
|---|---|
| Claude Code, Codex, Antigravity | "I think with NAME, on the plan that you have. The model is MODEL." |
| OpenCode | "I think with NAME, and with the services that you connected there. The model is MODEL." |
| Any other | "I think with NAME. The model is MODEL." |

Behind it stands "The effort is LEVEL." or "I decide the effort myself.", if this AI lets openctrl choose.

| LEVEL | Words |
|---|---|
| openctrl decides | automatic, auto, automatically. Answer: "I decide the effort myself now" |
| Low | low, lowest, minimum, minimal |
| Medium | medium, normal |
| High | high |
| Extra high | extra high, very high, x high, xhigh |
| Max | max, maximum, highest |

If the service does not let openctrl choose: "Kept, but NAME doesn’t let me choose the effort". More: [Choosing your
AI](../guide/choosing-your-ai.md).

| It cannot | Answer |
|---|---|
| The agent is not installed | "NAME is not on this computer" / "Install it and sign in there. Then ask me again." |
| Nobody is signed in | "Nobody is signed in to NAME yet". Its page opens in the browser, or the text says to open the program once |
| There is no key for the service | "There is no key for NAME yet" / "Enter it once in the settings." |
| Anything else goes wrong | "I can’t use NAME now", with the reason |
| You have no AI and ask which one | "I have no AI yet. If you have Claude Code, Codex, Antigravity or OpenCode, say for example “use Claude Code”. For any other AI, enter its key in the settings." |

Not such a command: "use Codex to write a game", "open Codex", "don't use Codex", "use Claude Code and Codex", "ask Claude Code to
do it", "what is Codex", "use it", "use the cloud", "effort", "lower effort", "set the effort to 5".

## YOLO mode and safe mode

What the two do: [Safety](../guide/safety.md#yolo-mode-and-safe-mode). Only you can change the mode. No AI, no coding agent, no saved
task, no page and no file can do it through openctrl.

| You say | It is |
|---|---|
| "YOLO mode", "turn on YOLO", "switch to YOLO mode", "safe mode off", "no more safe mode" | YOLO mode |
| "stop asking me", "don't ask me again", "never ask me for permission", "work without asking me", "you don't have to ask me every time" | YOLO mode |
| "don't ask me", "no more questions" | Not clear enough, because people say that to each other, too. openctrl says which mode is on and how you get the other one. Only while a question of safe mode is on the screen is it YOLO mode |
| "safe mode", "switch to safe mode", "turn on safe mode", "set the mode to safe", "turn YOLO mode off" | Safe mode |
| "ask me before you send anything", "always ask me before you pay or delete", "never send anything without asking me", "ask me for permission" | Safe mode, for all four kinds and not only for the one that you name |
| "which mode is on?", "what mode are you in", "is safe mode on?", "do you ask me before you send anything?" | Nothing changes, it only tells you |

Instead of "switch to" you can say: change to, go to, go into, set to, put into, use, enable, activate, or "I want". Before and behind
it can stand: please, now, ok, hey, can you, from now on, again, instead.

| Answer | When |
|---|---|
| "YOLO mode is on. I do what you say, from start to end, and ask nothing. Say “safe mode” if I should ask before I send, pay, delete or change access." | After a change, and if you ask |
| "Safe mode is on. I ask once before I send, pay, delete or change access, and do everything else at once. Say “YOLO mode” if I should ask nothing." | The same |
| "YOLO mode is on", "Safe mode is on" | While a task runs or a coding agent works, below its steps. It goes on, and the mode counts from its next step |
| "YOLO mode is on. This one still needs a yes or a no." | A question stands on the screen. To want no more of them is no yes to this one |
| "Safe mode is on" above a question of your AI | You said it instead of an answer. Your AI still waits for one. "Stop asking me" is an answer as well: your AI hears it and goes on |
| "Safe mode is on. Say “YOLO mode” if I should ask nothing." | You said "don't ask me" while a task runs, and it was not clear whom you meant |
| "Say “YOLO mode” to have that back" | You say "undo that" or "take that back" right after you have chosen safe mode, also while a task runs. What was made or chosen before it stays as it is. The next "undo that" is about that |

- **Only the whole sentence counts,** and only with words that openctrl knows. These go to your AI and change nothing: "is it safe to
  open this", "write YOLO on the picture", "start Windows in safe mode", "turn on safe mode on my phone", "don't ask me why", "ask me
  before you send it to Mara".
- **The name alone** ("safe mode") right after a text that openctrl typed for you is the next part of that text. If your AI asks about
  a mode ("Which mode shall the camera have?"), it is the answer. "Turn on safe mode" always means the mode.
- **Only your own words take questions away.** If openctrl knows only the translation that came from the service for speech, the name
  of a mode must stand in what you said. To get questions, the translation is enough.
- **With a picture, a video or the library in front,** and while you choose an area or record, they count as well. The window and the
  recording stay as they are. If your voice is in the recording, say "hey control" first.
- **While the computer plays sound,** none of it counts, or a video could take the questions away. Say "pause the music" first, or hold
  the key while you speak.
- **Heard wrong:** "save mode" and "safe mood" count as safe mode, if they were spoken. Nothing that only sounds like YOLO mode counts,
  because that would take questions away.

In the languages of India, also with English in between and in Latin letters:

| Language | YOLO mode | Safe mode | Which one is on |
|---|---|---|---|
| Hindi | "YOLO mode चालू करो", "मुझसे बार बार मत पूछो", "ab mujhse mat pucho" | "safe mode चालू करो", "भेजने से पहले मुझसे पूछो", "bhejne se pehle mujhse pucho" | "कौन सा मोड चालू है" |
| Tamil | "YOLO mode ஆன் பண்ணு", "இனிமே என்கிட்ட கேக்காத", "inimel enkitta kekkatha" | "safe mode ஆன் பண்ணு", "அனுப்பறதுக்கு முன்னாடி என்கிட்ட கேளு" | "எந்த மோட் ஆன்ல இருக்கு" |
| Telugu | "YOLO mode ఆన్ చెయ్యి", "ఇకపై నన్ను అడగకు" | "safe mode ఆన్ చెయ్యి", "పంపే ముందు నన్ను అడుగు" | "ఏ మోడ్ ఆన్ లో ఉంది" |
| Kannada | "YOLO mode ಆನ್ ಮಾಡು", "ಇನ್ಮುಂದೆ ನನ್ನನ್ನು ಕೇಳಬೇಡ" | "safe mode ಆನ್ ಮಾಡು", "ಕಳುಹಿಸುವ ಮೊದಲು ನನ್ನನ್ನು ಕೇಳಿ" | "ಯಾವ ಮೋಡ್ ಆನ್ ಇದೆ" |
| Malayalam | "YOLO mode ഓൺ ചെയ്യൂ", "ഇനി എന്നോട് ചോദിക്കരുത്" | "safe mode ഓൺ ചെയ്യൂ", "അയക്കുന്നതിന് മുമ്പ് എന്നോട് ചോദിക്കൂ" | "ഏത് മോഡ് ഓൺ ആണ്" |
| Bengali | "YOLO mode চালু করো", "এখন থেকে আমাকে জিজ্ঞাসা করো না" | "safe mode চালু করো", "পাঠানোর আগে আমাকে জিজ্ঞাসা করো" | "কোন মোড চালু আছে" |
| Marathi | "YOLO mode चालू करा", "मला परत विचारू नको" | "safe mode चालू करा", "पाठवण्याआधी मला विचारा" | "कोणता मोड चालू आहे" |
| Gujarati | "YOLO mode ચાલુ કરો", "હવેથી મને પૂછશો નહીં" | "safe mode ચાલુ કરો", "મોકલતા પહેલા મને પૂછો" | "કયો મોડ ચાલુ છે" |
| Punjabi | "YOLO mode ਚਾਲੂ ਕਰੋ", "ਹੁਣ ਮੈਨੂੰ ਨਾ ਪੁੱਛੋ" | "safe mode ਚਾਲੂ ਕਰੋ", "ਭੇਜਣ ਤੋਂ ਪਹਿਲਾਂ ਮੈਨੂੰ ਪੁੱਛੋ" | "ਕਿਹੜਾ ਮੋਡ ਚਾਲੂ ਹੈ" |
| Urdu | "YOLO mode آن کرو", "اب مجھ سے مت پوچھو" | "safe mode آن کرو", "بھیجنے سے پہلے مجھ سے پوچھو" | "کون سا موڈ آن ہے" |
| Odia | "YOLO mode ଚାଲୁ କର" | "safe mode ଚାଲୁ କର" | In English |

"From now on" or "again" belongs to it here as well: "मुझसे मत पूछो" alone is not clear enough.

All words stand in `crates/openctrl-core/src/indian/mode.rs`. Nobody who speaks these languages has checked them yet.
## Who decides

What the five ways do, and what a key is for: [Choosing your AI](../guide/choosing-your-ai.md#who-decides). None of these sentences
needs an AI, and no AI hears them.

| Pattern | What it does |
|---|---|
| `[use] AI only`, `only \| just use AI`, `use only AI \| only the AI \| just the AI \| the AI alone`, `let the AI decide`, `back to AI only` | "AI only" from now on |
| `turn \| switch off the decisions`, `disable \| stop using \| don't use the decisions`, `no decisions` | "AI only", too. Instead of `the decisions` the name of a way with decisions counts as well |
| `[use] AI only as \| like before`, `use only AI as before` | "AI only, as before" |
| `[use] decisions first`, `use AI and decisions`, `use AI with decisions`, `AI + Decisions`, `AI plus decisions`, `use the decisions`, `use a decision model`, `turn \| switch on \| enable the decisions`, `switch to decisions` | "Decisions first" |
| `[use] AI and decisions together`, `[use] AI and decisions at the same time` | "AI and decisions together" |
| `[use] sort first` | "Sort first" |
| `[use] WAY with SOURCE`, `decide with SOURCE` | Both at once: "use sort first with Gemini". Without a way it is "Decisions first" |
| `take \| get \| use [the \| your] decisions from SOURCE`, `use SOURCE for [the] decisions`, `ask SOURCE for the decisions`, `let SOURCE decide` | The decisions come from there. If "AI only" was on, "Decisions first" is on now |
| `which way do you decide`, `how do you decide`, `which way are you using`, `what are you using`, `who decides`, `where do the decisions come from`, `where do you get the decisions [from]` | Says the way, the source, and which AI it is |
| `use \| take \| keep \| add \| save \| store \| remember the key [that] I [have] [just] copied [for \| from COMPANY]`, `use the COMPANY key I copied`, `use my copied key`, `use the key from \| on the clipboard`, `I [have] [just] copied the key`, `the key I copied` | Tries the key, keeps it, and takes it off the clipboard. `API key` is the same as `key` |
| `add my \| a [COMPANY] key`, `how do I add a key`, `use \| I have a COMPANY key` | Says how: copy it, and "use the key I copied" |
| `forget \| remove \| throw away my \| the COMPANY key`, `forget the key for \| of COMPANY` | Deletes it from the key store |
| `undo that` or `take that back`, right after a way or a source was chosen | The way and the source from before. So do "इसे वापस लो", "அதை திரும்ப எடு" and everything else that takes back slides. What was made before that stays: a presentation, a saved picture, and what was last done in the window of a picture or a video. The next "undo that" is about it. The same if you chose while a task ran, also after it has ended, unless you said something else to it since |

- While a task runs, they are no addition to it, and the AI does not hear them. The answer stands below the steps, and what was chosen
  counts from the next order on. A task that waits, because you said "wait", waits on. Only while the task asks something they count
  as the answer to that.
- They count with a picture, a video or the library in front as well, while you choose an area, and while openctrl records. The window and
  the recording stay as they are. If your voice is in the recording, say "hey control" first, as for everything else.
- **Where something else can be meant, say `use` or `switch to` and the whole name.** That is while a task runs, as an answer to your
  AI, and right behind a text that openctrl has typed for you. There "and sort first", "sort first" and "just use the decisions" belong to
  the order, the answer or the text. "Use sort first", "turn off the decisions", "take the decisions from Gemini" and "use the key I
  copied" count there, too, without "and" or "then" before them.
- Instead of `use` before a way: take, switch to, change to, go to, go back to, work with, decide with, set the way to. Also choose, pick
  and select, if nothing in front has such a name.
- Before it can stand: please, now, ok, okay, hey, can, could, you, just, then, and, no, actually, I, want, I'd like, to. Behind it: please,
  now, again, instead, always, for everything, from now on.
- `SOURCE` is Gemini or Google, OpenAI, Jev, each of them also with `over \| through \| via OpenRouter`, or `any of them`. "OpenRouter" alone
  means Gemini over OpenRouter. Gemini and OpenAI are asked over OpenRouter if only that key is there. A name that only sounds alike is
  none. Who says "Jev" may be heard as "Jeff". That counts with `take` or `use`, if a way with decisions is on and your OpenRouter key is
  there, or if you say "over OpenRouter" behind it.
- `COMPANY` is Google, OpenAI or OpenRouter. Most keys tell by how they begin whose they are. If yours does not, say the company.
- In the nine languages of [Everyday orders](#everyday-orders), in their letters, in Latin ones and mixed: "सिर्फ AI use करो",
  "AI மட்டும் use பண்ணு", "pehle decisions lo", "Jev ಇಂದ decisions ತಗೋ", "তুমি কীভাবে decide করছ", "maine jo key copy ki hai wo use karo".
  And every English name with an Indian verb: "sort first use karo". If openctrl gets a translation as well, that counts for a way only if
  the name of the way is in your own words, too: "पहले sort करो" is an order.

What openctrl answers, in this order:

| Part | Text |
|---|---|
| The way | "“WAY” is on." |
| "AI only" | "My AI decides everything." |
| "AI only, as before" | "My AI decides everything, and I ask it as in version 0.3." |
| With a source | "The decisions come from SOURCE, with your COMPANY key." If there are more: "Your keys for … are here, too." |
| No key at all | "But it needs a key, and there is none yet. Until then my AI decides alone. A key of Google, OpenAI or OpenRouter fits. Copy one, and say “use the key I copied”." The way stays chosen |
| No key for the source that you chose | "But for SOURCE I need your COMPANY key. Until then my AI decides alone. Copy one, and say “use the key I copied”." |
| The source [does not work](messages.md#if-the-decisions-do-not-come) | What is wrong, "My AI decides alone until that is better.", and what helps. If you chose the source and another key is there: "Or say “take the decisions from any of them”." Say the way once more, and openctrl tries it again |
| The key store gives no key away | "But I can’t get the key for it, so my AI decides alone:" and the reason |
| The limit of the day | "But the limit for today is reached, so my AI decides alone until tomorrow." |
| Only if you asked | The sentences about your AI from above |

What it says about a key: [Messages](messages.md#a-key-that-you-copied).

Not such a command: "sort first the mails from today", "use AI only for this letter", "decisions first then the minutes", "take the
decisions from the board", "let Sam decide", "how do you decide what to buy", "what are you using to write this", "use the key I
copied to open the door", "paste the key I copied", "forget my key", "पहले sort करो".

## Indian languages

openctrl knows a few words of Hindi, Marathi, Nepali, Tamil, Telugu, Kannada, Malayalam, Bengali, Assamese, Gujarati, Punjabi,
Odia and Urdu, in their own letters and some in Latin ones. They work typed and spoken. The word that says what to do stands at
the end.

| Pattern | Means | Example |
|---|---|---|
| `NAME OPEN` or `NAME open DO` | open NAME | "Calculator खोलो", "calculator open pannu", "Mail open kar do" |
| `NAME CLOSE`, `NAME CLOSED DO` or `NAME close DO` | close NAME | "Mail மூடு", "Calculator बंद करो" |
| `ADDRESS TO GO` | go to ADDRESS | "example.com par jao", "example.com ku po" |
| `[one] screenshot TAKE` or `screenshot DO` | take a screenshot | "screenshot lo", "स्क्रीनशॉट लो" |
| `NAME [of \| only] screenshot TAKE` | take a screenshot of NAME | "Mail ka screenshot lo", "Mail mattum screenshot edu" |
| `screenshot OPEN` | open the screenshot | "screenshot kholo" |
| `FOLDER OPEN` or `FOLDER open DO` | open one of [your folders](#your-folders) | "downloads kholo", "downloads folder ah thora" |
| From 0.4.0, Hindi and Tamil: [pictures](#pictures) and [videos](#videos) | The common orders for taking, marking, hiding, finding, recording, cutting and saving | "इस विंडो को मेरी आवाज़ के साथ रिकॉर्ड करो", "शुरू के 5 सेकंड काट दो", "ஒரு படம் எடுத்து சேவ் பண்ணு", "முதல் 1 செகண்ட கட் பண்ணு" |
| Any command for sound, windows or scrolling in English, and `DO` | That command | "scroll down करो", "volume up pannu" |
| `type DO [that] TEXT` | type TEXT | "type karo hello", "type kar do ki hello" |
| `NAME use DO` | use NAME, for the AI | "Codex use pannu" |
| The sentences about [who decides](#who-decides) | The same | "AI mattum use pannu" |

The [everyday orders](#everyday-orders) are more free: words for "a little" or "please" can stand in between, and the thing has its
own words in each language.

- Not taken: "Mail करो" without a verb for opening, "Mail open है" (it only says how it is), a "no" such as मत, नहीं or na before
  the verb, two names.
- "link खोलो" means the link in the window, as in "open the link", and "photo kholo" the photo.
- "Na" at the end is only a "please", as in "calculator kholo na". Behind these verbs of Bengali it says not to do it, and the AI
  gets the sentence: koro, korun, koren, kore, dao, barao, komao, bondho, jao, thamao, nao, tolo.
- "Kya calculator band karna hai" asks whether it has to be closed, and is for the AI. "Calculator band karna hai" closes it.
- "Mujhe mute karo" is "mute me": your own microphone [in a call](#in-a-call), and for the AI elsewhere.
- How to say yes to a card with a number: "हाँ 47", "haan 47".
- The settings say which of these work with the speech of this computer: for Hindi, Marathi, Bengali, Gujarati and Punjabi "open,
  close, stop and everyday commands", for the other languages none for certain. The list of words is the same for all, so others can work as well.
- Nobody who speaks these languages has checked the lists yet. If something is missing or wrong, please tell us:
  https://github.com/marketcalls/openctrl/issues

### Everyday orders

For sound, light, music, pages, tabs, windows, the last screenshot and printing. Each word is looked up in a list, and the row that
comes out has to fit a pattern. If one word is not in the lists, the AI gets the whole sentence. So a "not", a name or a second
thing is never overlooked.

| Order | For example |
|---|---|
| `SOUND [little] raise \| lower`, `SOUND more \| loud \| less \| soft DO` | "आवाज़ ज़रा कम कर दो", "சத்தத்தை கொஞ்சம் குறைங்க", "ವಾಲ್ಯೂಮ್ ಸ್ವಲ್ಪ ಹೆಚ್ಚು ಮಾಡಿ", "awaaz zara badha do" |
| `SOUND N [percent] [to] DO \| put \| keep` | "sound 30 percent ku podu", "आवाज़ ३० प्रतिशत कर दो" |
| `SOUND [full] mute \| off \| closed DO`, `SOUND on DO`, `SOUND full DO \| put` | "आवाज़ बंद करो", "sound off pannu", "volume full करो" |
| `BRIGHTNESS`, or `screen [of] light`, with the same verbs | "ब्राइटनेस बढ़ाओ", "பிரைட்னஸ் ஃபுல்லா வை", "स्क्रीन की रोशनी कम करो" |
| `dark \| light mode [on] DO \| put \| go` | "dark mode on karo", "वापस light mode करो" |
| `next \| previous SONG put \| play \| DO` | "अगला गाना चला दो", "அடுத்த பாடலை போடுங்க", "পরের গান চালাও" |
| `SONG stop \| closed DO`, `VIDEO stop \| pause`, `SONG \| VIDEO continue` | "பாட்டை நிறுத்து", "gaan bondho koro", "गाना जारी रखो". The sound decides, see [Music and films](#music-and-films) |
| `VIDEO full screen DO`, `VIDEO big show` | "video ko full screen karo", "வீடியோவை பெருசா காட்டுங்க" |
| `[PAGE] zoom [in \| out] DO`, `PAGE big \| small \| normal DO` | "थोड़ा zoom करो", "பக்கத்தை பெருசா காட்டு" |
| `[PAGE] down \| up scroll DO`, `little down \| up go`, `most down \| up go` | "नीचे स्क्रॉल करो", "konjam keezha scroll pannu", "सबसे ऊपर जाओ" |
| `back go`, `previous PAGE go \| DO`, `PAGE reload DO`, `this close`, `TAB \| WINDOW close`, `new TAB open`, `that TAB again open` | "पीछे जाओ", "இதை மூடு", "नया tab खोलो", "वो tab फिर से खोलो" |
| `WINDOW minimize \| maximize \| full screen DO` | "window minimize kar do yaar" |
| `this print DO \| take`, `last taken screenshot show \| open` | "இதை பிரிண்ட் பண்ணு", "கடைசியா எடுத்த screenshot-ஐ காட்டுங்க" |
| Any everyday sentence in English, and `DO` | "zoom in a bit करो", "next tab pannu" |

- **A reason** can stand before or behind it: "sound kekkala, konjam yethu", "आवाज़ बंद कर दो, फ़ोन आ रहा है".
- An ending that makes the word the object belongs to it: பாட்டை, సౌండ్‌ను, গানটা, "videova".
- "Na" at the end is a "please". Before a verb it says "not", and in Bengali also behind it: "gaan bondho koro na" stops nothing.
- Left to the AI: "इसे बंद करो" (switch off or close?), "गाना चलाओ" (which one?), "नीचे जाओ" without "a little", "volume 30 percent कम करो"
  (by 30 or to 30?), "video बंद करो", "शब्द कम करो".
- All words with their meaning: `crates/openctrl-core/src/indian/everyday/words.rs`. To add one, put it into the row of its meaning.

### The words

Words for "open" (`OPEN`):

| Letters | Words |
|---|---|
| Devanagari (Hindi, Marathi, Nepali) | खोलो, खोलें, खोलिए, खोल, खोलना, खोलिये, उघडा, उघड |
| Tamil | திற, திறங்க, தெற, தெறங்க, திறக்கவும் |
| Telugu | తెరువు, తెరవండి |
| Kannada | ತೆರೆ, ತೆರೆಯಿರಿ |
| Malayalam | തുറക്കൂ, തുറക്കുക |
| Bengali, Assamese | খোলো, খুলুন, খোল |
| Gujarati | ખોલો |
| Punjabi | ਖੋਲ੍ਹੋ |
| Odia | ଖୋଲ |
| Urdu | کھولو |
| Latin letters | kholo, khol, kholna, kholiye, thira, thiranga, thera, thora, teruvu |

The English "open" and "close" in other letters:

| Letters | Words |
|---|---|
| Devanagari (Hindi, Marathi, Nepali) | ओपन, क्लोज, क्लोज़ |
| Tamil | ஓபன், க்ளோஸ், கிளோஸ் |
| Telugu | ఓపెన్ |
| Kannada | ಓಪನ್ |
| Malayalam | ഓപ്പൺ |
| Bengali, Assamese | ওপেন |
| Gujarati | ઓપન |
| Punjabi | ਓਪਨ |
| Latin letters | open, close |

"Close" in one word (`CLOSE`):

| Letters | Words |
|---|---|
| Tamil | மூடு, மூடுங்க |
| Latin letters | moodu, moodunga |

"Closed" (`CLOSED`), only together with `DO`:

| Letters | Words |
|---|---|
| Devanagari (Hindi, Marathi, Nepali) | बंद |
| Bengali, Assamese | বন্ধ |
| Gujarati | બંધ |
| Punjabi | ਬੰਦ |
| Odia | ବନ୍ଦ |
| Urdu | بند |
| Latin letters | bandh, band |

"Do" (`DO`):

| Letters | Words |
|---|---|
| Devanagari (Hindi, Marathi, Nepali) | करो, करें, कीजिए, दीजिए, जाइए, करा, कर, दो, जाओ, करना, करिए, करिये |
| Tamil | பண்ணு, பண்ணுங்க, பண்ணுங்கள், செய், பண்ண, பண்ணுடா, பண்ணவும், செய்யவும் |
| Telugu | చెయ్, చెయ్యి, చేయి, చేయండి |
| Kannada | ಮಾಡು, ಮಾಡಿ |
| Malayalam | ചെയ്യൂ, ചെയ്യുക |
| Bengali, Assamese | করো, করুন, কর, কৰক |
| Gujarati | કરો |
| Punjabi | ਕਰੋ |
| Odia | କର, କରନ୍ତୁ |
| Urdu | کرو |
| Latin letters | karo, kijiye, kar, do, dijiye, jao, pannu, pannunga, chey, cheyyi, cheyandi, maadu, maadi, madu, madi, cheyyu, koro, kardo, karna, kariye, panna |

"Can you", "give", "I have to" and the like can follow it:

| Letters | Words |
|---|---|
| Devanagari (Hindi, Marathi, Nepali) | दे, दीजिए, दीजिये, है, सकते, हो, क्या |
| Tamil | முடியுமா |
| Latin letters | do, de, dijiye, hai, sakte, ho, kya, mudiyuma |

"Take" for a screenshot (`TAKE`):

| Letters | Words |
|---|---|
| Devanagari (Hindi, Marathi, Nepali) | लो, लें, लीजिए, ले, घ्या, घे |
| Tamil | எடு, எடுங்க, எடுங்கள் |
| Telugu | తీసుకో, తీసుకోండి, తీయి |
| Kannada | ತೆಗೆ, ತೆಗೆಯಿರಿ, ತೆಗೆದುಕೊ, ತೆಗೆದುಕೊಳ್ಳಿ |
| Malayalam | എടുക്കൂ, എടുക്കുക, എടുക്ക് |
| Bengali, Assamese | নাও, নিন, তোলো |
| Gujarati | લો |
| Punjabi | ਲਓ, ਲਵੋ |
| Odia | ନିଅ, ନିଅନ୍ତୁ |
| Urdu | لو |
| Latin letters | lo, lijiye, edu, edunga, teesuko, tege, edukku, nao |

"To" and "go", for an address:

| Letters | Words |
|---|---|
| Devanagari (Hindi, Marathi, Nepali) | पर, जाओ, जाइए |
| Tamil | க்கு, போ, போங்க |
| Latin letters | par, pe, ku, jao, jaao, jaiye, po, ponga |

Stop (`STOP`):

| Letters | Words |
|---|---|
| Devanagari (Hindi, Marathi, Nepali) | रुको, रुकिए, रुक, रोको, रोकिए, रोक, स्टॉप, थांबा, थांब, थांबवा, रुकें, रुकना, रोकें, रोकना, बस, कैंसिल, कैंसल, रद्द |
| Tamil | நிறுத்து, நிறுத்துங்க, நிறுத்துங்கள், ஸ்டாப், நிறுத்துடா, நிறுத்திடு, நிறுத்திடுங்க, நிறுத்திடுங்கள், நிறுத்தவும், நிறுத்தணும், நில், நில்லு, நில்லுங்க, நில்லுங்கள், ரத்து, போதும், வேண்டாம், வேணாம், கேன்சல் |
| Telugu | ఆపు, ఆపండి, ఆగు, ఆగండి, స్టాప్ |
| Kannada | ನಿಲ್ಲಿಸು, ನಿಲ್ಲಿಸಿ, ನಿಲ್ಲು, ಸ್ಟಾಪ್ |
| Malayalam | നിർത്തൂ, നിര്‍ത്തൂ, നിർത്തുക, നിര്‍ത്തുക, സ്റ്റോപ്പ് |
| Bengali, Assamese | থামো, থামুন, থামাও, থামান, স্টপ |
| Gujarati | રોકો, થોભો, અટકો |
| Punjabi | ਰੁਕੋ, ਰੋਕੋ |
| Urdu | رکو, روکو |
| Latin letters | ruko, ruk, rukiye, roko, rok, rokiye, radd, bas, thamba, niruthu, niruththu, niruthunga, niruthidu, niruthidunga, nillu, nillunga, podhum, pothum, vendam, venam, aapu, aapandi, nillisu, nillisi, nirthu, thamo |

"Leave it", "never mind" and "don't do that", which end a task and no recording (`NEVER_MIND`):

| Letters | Words |
|---|---|
| Devanagari (Hindi, Marathi, Nepali) | रहने दो, रहने दीजिए, छोड़ो, छोड़ दो, जाने दो, मत करो, मत कर, मत कीजिए, also with ऐसा, यह, ये or नहीं before it |
| Tamil | விடு, விடுங்க, விட்டுடு, விட்டுடுங்க, பண்ணாதே, பண்ணாத, பண்ணாதீங்க, செய்யாதே, செய்யாதீங்க, also with அதை, இதை or அப்படி before பண்ணாதே |
| Latin letters | rehne do, rahne do, chhodo, chodo, chhod do, chod do, jaane do, jane do, mat karo, vidu, vidunga, vittudu, pannadhe, pannadheenga |

"The task", "the work" and "the agent", as in "stop the task": टास्क, काम, एजेंट, एजेंट्स, एजेन्ट, kaam, டாஸ்க், டாஸ்க்கை, வேலை, வேலையை,
ஏஜென்ட், ஏஜென்ட்டை, ஏஜென்ட்ட, ஏஜெண்ட், ஏஜெண்ட்டை, velaiyai.

"It", "this" and "everything", as in "stop everything": इसे, इसको, उसे, उसको, यह, ये, वो, सब, सबको, सबकुछ, सभी, सारा, सारे, कुछ, को, ise,
isko, usko, yeh, sab, sabko, kuch, ko, இதை, இத, அதை, அத, எல்லாம், எல்லாமே, எல்லாத்தையும், எல்லாவற்றையும், idhai, idha, adhai, adha,
ellam, ellathaiyum. "इसे बंद करो" can also be for a window, so it ends something only while a task runs.

Wait, alone or as "one" with "minute", "second" or "moment":

| Letters | Words |
|---|---|
| Devanagari (Hindi, Marathi, Nepali) | वेट, ठहरो, ठहरिए, इंतज़ार, इंतजार, also थोड़ी देर and कुछ देर |
| Tamil | இரு, இருங்க, பொறு, பொறுங்க, வெயிட், காத்திரு, காத்திருங்க, also கொஞ்ச நேரம் and சிறிது நேரம் |
| Latin letters | iru, irunga, poru, porunga, intezaar, intezar, kaathiru, kaathirunga, thodi der, konja neram |

"One":

| Letters | Words |
|---|---|
| Devanagari (Hindi, Marathi, Nepali) | एक |
| Tamil | ஒரு |
| Telugu | ఒక్క, ఒక |
| Kannada | ಒಂದು |
| Malayalam | ഒരു |
| Bengali, Assamese | এক |
| Gujarati | એક |
| Punjabi | ਇੱਕ, ਇਕ |
| Odia | ଏକ |
| Urdu | ایک |
| Latin letters | ek, oru, okka, oka, ondu |

"Minute", "second", "moment":

| Letters | Words |
|---|---|
| Devanagari (Hindi, Marathi, Nepali) | मिनट, मिनिट, सेकंड, सेकेंड, सेकंद, पल |
| Tamil | நிமிஷம், நிமிடம், செகண்ட், நொடி |
| Telugu | నిమిషం, సెకను |
| Kannada | ನಿಮಿಷ |
| Malayalam | മിനിറ്റ്, നിമിഷം |
| Bengali, Assamese | মিনিট, সেকেন্ড |
| Gujarati | મિનિટ, સેકન્ડ |
| Punjabi | ਮਿੰਟ, ਸਕਿੰਟ |
| Odia | ମିନିଟ |
| Urdu | منٹ, سیکنڈ |
| Latin letters | nimisham, nimidam, nimisha |

Go on, and "again":

| Letters | Words |
|---|---|
| Devanagari (Hindi, Marathi, Nepali) | जारी रखो, जारी रखें, चालू रखो, आगे बढ़ो, फिर से करो, फिर से कोशिश करो |
| Tamil | தொடரு, தொடருங்க, தொடருங்கள், மறுபடியும் பண்ணு, திரும்ப பண்ணு |
| Latin letters | jaari rakho, chalu rakho, aage badho, phir se karo, phir se koshish karo, thodaru, marupadiyum pannu, thirumba pannu |

Yes:

| Letters | Words |
|---|---|
| Devanagari (Hindi, Marathi, Nepali) | हाँ, हां, जी हाँ, जी हां, जी, ठीक है, अच्छा, हो |
| Tamil | ஆமா, ஆமாம், ஆம், சரி |
| Telugu | అవును, సరే |
| Kannada | ಹೌದು, ಸರಿ |
| Malayalam | അതെ, ശരി |
| Bengali, Assamese | হ্যাঁ, ঠিক আছে |
| Gujarati | હા, હો |
| Punjabi | ਹਾਂ, ਠੀਕ ਹੈ |
| Odia | ହଁ |
| Urdu | ہاں, ٹھیک ہے |
| Latin letters | haan, ji haan, theek hai, thik hai, accha, achha, aama, aamaam, sari, seri, avunu, sare, haudu |

No:

| Letters | Words |
|---|---|
| Devanagari (Hindi, Marathi, Nepali) | नहीं, नही, नाही, जी नहीं, नको, नका |
| Tamil | இல்லை, இல்ல |
| Telugu | లేదు, కాదు, వద్దు, వద్దండి |
| Kannada | ಇಲ್ಲ, ಬೇಡ |
| Malayalam | ഇല്ല, അല്ല, വേണ്ട |
| Bengali, Assamese | না |
| Gujarati | ના, નહીં, નહિ |
| Punjabi | ਨਹੀਂ |
| Odia | ନା, ନାହିଁ |
| Urdu | نہیں |
| Latin letters | nahi, nahin, ji nahi, ji nahin, illai, illa, ledu, kaadu, vaddu, vaddhu, beda, venda, nako |

Thanks:

| Letters | Words |
|---|---|
| Devanagari (Hindi, Marathi, Nepali) | धन्यवाद, शुक्रिया |
| Tamil | நன்றி |
| Telugu | ధన్యవాదాలు |
| Kannada | ಧನ್ಯವಾದ, ಧನ್ಯವಾದಗಳು |
| Malayalam | നന്ദി |
| Bengali, Assamese | ধন্যবাদ |
| Gujarati | આભાર |
| Punjabi | ਧੰਨਵਾਦ |
| Urdu | شکریہ |
| Latin letters | dhanyavad, dhanyawad, shukriya, nandri |

Leave, which closes the bar:

| Letters | Words |
|---|---|
| Devanagari (Hindi, Marathi, Nepali) | बस इतना ही |
| Tamil | அவ்வளவு தான், அவ்வளவுதான் |
| Latin letters | bas itna hi, avvalavu than, avlo dhan |

What can play (`MUSIC`), besides music, song, video, film and movie:

| Letters | Words |
|---|---|
| Devanagari (Hindi, Marathi, Nepali) | गाना, गाने, गाणं, गाणे, गाणी, संगीत, म्यूजिक, म्यूज़िक, वीडियो, फिल्म, फ़िल्म |
| Tamil | பாட்டு, பாட்டை, மியூசிக், மியூசிக்கை, வீடியோ, வீடியோவை |
| Telugu | పాట, మ్యూజిక్, వీడియో |
| Kannada | ಹಾಡು, ಹಾಡನ್ನು, ವಿಡಿಯೋ |
| Malayalam | പാട്ട്, വീഡിയോ |
| Bengali, Assamese | গান, গানটা, ভিডিও |
| Gujarati | ગીત, વીડિયો |
| Punjabi | ਗਾਣਾ, ਵੀਡੀਓ |
| Odia | ଗୀତ |
| Urdu | گانا, ویڈیو |
| Latin letters | gaana, gana, gaane, paattu, paatu, pattu |

## Suggestions while you type

The bar suggests at most 3 things. If your words are a command already, that stands first, and for a [sum](#sums) what comes out.
Then come apps, and then, from 2 letters on, commands from this list. Return takes the first suggestion, unless it is an app in
whose name only a later word begins so.

Mute the sound, Turn on the sound, Turn up the volume, Turn down the volume, Set the volume to 40 percent, Turn on dark mode, Turn
on light mode, Put this window on the left, Put this window on the right, Put two windows side by side, Maximize this window,
Minimize this window, Full screen, Leave full screen, Move this window to the other screen, Make the screen brighter, Dim the
screen, Play or pause the music, Next song, Previous song, Scroll down, Scroll up, Take a screenshot.

- Order of the apps: the same name, then almost the same, then a name that begins so, then a name in which a later word begins so.
- A command is found by its beginning, and from 4 letters on also by one of its later words.

## What is never a command

These are left to the AI on purpose, because a mistake would do something that you did not want.

| Sentence | Why |
|---|---|
| Two orders in one sentence | Only the AI can do them in the right order |
| A question about a command: "did you open mail?" | It wants an answer |
| A command that is forbidden: "do not open mail" | |
| "mute Sam", "minimize costs", "play chess", "take a picture" | The same verbs mean something else |
| "sound", "volume", "close", "open" | One word that does not say what to do |
| "make the picture full screen", "turn off dark mode in the editor" | About something in an app |
| "volume -10", "turn up the volume by 10" | A step with a number |
| "scroll down to the comments" | A place that has to be found |
| "delete it", "click this", "check that" | Only the screen tells what is meant |
| "add 8+3 in the calculator", "3.5 - 4.0", "5 km + 3 km" | No plain [sum](#sums) |
| "send it", "reply to Sam", "buy this" | They need the AI and the [safety rules](../guide/safety.md) |

A translated sentence is never typed as a text. Half a sentence is never carried out: "Please say that again".

## Limits and times

| What | Value |
|---|---|
| Numbers on the screen | 400, for 60 seconds |
| Cells of the grid | 92 |
| Repeats of a key | 20 |
| Volume and brightness | 0 to 100 |
| One step of volume or brightness | Mac: the key twice. Windows: 10 percent |
| One scroll | 0.8 of a page |
| Scroll to the end | 5 times 50 pages |
| Apps to choose from in "Which one?" | 5 |
| Name of a field in "type ... in the ... field" | 5 words |
| Letters in "type spelled" | At least 3 |
| Going on with a typed text | 60 seconds |
| After "no", what to do instead | 60 seconds |
| "Undo that" | 5 minutes |
| "Go on" with an unfinished task | 1 hour |
| What the next command knows of those before | 12 commands, 1 hour, never on the disk |
| Waiting for an app that opens | 10 seconds |
| "Stop" for a coding agent | 2 minutes after its last call |
| Files of screenshots with the same second in their name | 100 |
| Wait before a picture or a recording | 10 minutes |
| One recording, and one pause in it | 1 hour each |
| Disk that always stays free beside a recording | 1 GB |
| "Undo" in a video | 50 steps, kept with the video |
| Ways with a name | 50, with 60 letters each |
| "Insert it" once more after it found no place | 10 minutes |
| How often it brings a window back that you left, while it pastes or scrolls a page | 3 times |
| Words beside sound | 4 seconds |

## Where this is in the code

| File | What it holds |
|---|---|
| `crates/openctrl-core/src/command.rs` | Opening, closing, ending, polite words, matching of app names |
| `crates/openctrl-core/src/address.rs` | What is an address |
| `crates/openctrl-core/src/folder.rs` | Your folders |
| `crates/openctrl-core/src/local.rs` | Sound, brightness, music, colors, screenshots, windows, scrolling, the suggested commands |
| `crates/openctrl-core/src/touch.rs`, `touch/` | Clicks, numbers, grid, menus, keys, typing, changing words, signs |
| `crates/openctrl-core/src/everyday.rs`, `everyday/` | [Everyday words](#everyday-words) |
| `crates/openctrl-core/src/sum.rs`, `sum/` | [Sums](#sums): how they are read, and reckoning |
| `crates/openctrl-core/src/short.rs`, `short/work.rs` | Short words, and "stop the agent" |
| `crates/openctrl-core/src/answer.rs` | Answers to a question |
| `crates/openctrl-core/src/itself.rs`, `itself/` | Which AI, the effort, the mode, and who decides |
| `crates/openctrl-core/src/taking/read.rs`, `taking/choose/said.rs` | "Take a picture", and the words on the darker screen |
| `crates/openctrl-core/src/editor/said.rs`, `editor/said/` | The editor for pictures |
| `crates/openctrl-core/src/album/said.rs`, `album/deleting.rs`, `preset.rs` | The library, and ways with a name |
| `crates/openctrl-core/src/film/said.rs`, `film/said/` | Recording (`start.rs`, `during.rs`) and cutting |
| `crates/openctrl/src/voice/filming.rs` | For whom a sentence is while your voice is recorded |
| `crates/openctrl-core/src/indian.rs`, `indian/` | All words of Indian languages |
| `crates/openctrl-core/src/spoken.rs`, `spoken/` | Spoken addresses, sites you say often, unfinished sentences |
| `crates/openctrl-ui/src/own.rs`, `bar.rs`, `bar/asked.rs` | openctrl's windows, the bar, cards, questions |
| `crates/openctrl/src/engine.rs`, `job.rs` | The order in which all of them are asked |
| `crates/openctrl/src/voice/aside.rs` | What counts while the computer plays sound |

A new command: add it where the others of its kind are, with a test for the sentences that must **not** be taken. See
[Extending](../developers/extending.md). What an AI or a coding agent can order is another list: [Tools](tools.md) and
[Steps](steps.md).
