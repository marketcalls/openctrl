# What to repair on Windows

Date: 2026-12-31, code of 0.2.0. How to work on it, and what "Proved", "Likely" and "To try" mean, is on [the first
page](README.md). Paths begin at `crates/`, only `third-party/` lies beside it. Line numbers are those of tag `v0.2.0`.

## The list

| No. | What goes wrong | How sure | Seen by the owner | Repaired and tried |
|---|---|---|---|---|
| [1](#1-music-starts-again-and-again) | Music starts again and again, because a song counts as a command | Cause proved, effect likely | Yes | [ ] Repaired, to try in the app |
| [2](#2-spoken-words-appear-vanish-and-appear-again) | Spoken words appear, vanish and appear again | Cause proved, effect likely | Yes | [ ] The first kind is repaired with 1, to try in the app |
| [3](#3-a-message-is-not-sent-in-a-chat-app) | A chat app can be searched, but no message goes out | Reproduced in a chat app | Yes | [x] In one chat app, not yet by voice |
| [4](#4-the-menu-of-a-code-editor-does-not-open-a-terminal) | A code editor opens no new terminal | Proved for the names, effect likely | Yes, system not known | [ ] Repaired, to try in the app |
| [5](#5-cells-of-a-spreadsheet-app-can-be-neither-read-nor-filled) | Cells of a spreadsheet app can be neither read nor filled | Both proved |  | [x] In one app, not yet by voice |
| [6](#6-stop-the-music-and-continue-can-do-the-opposite) | "Stop the music" and "continue" can do the opposite | Proved, how often is open |  | [ ] Repaired, to try in the app |
| [7](#7-an-entry-of-a-list-is-only-selected-and-not-opened) | An entry of a list is only selected, and openctrl says it is open | Order proved, effect to try |  | [ ] Repaired, to try in the app |
| [8](#8-steps-are-left-out-after-a-look-at-the-settings) | Steps are left out after a look at the settings or the calculator | Cause proved, effect likely |  | [ ] Repaired, to try in the app |
| [9](#9-harmless-pages-of-the-settings-are-closed) | Harmless pages of the settings are closed | Proved |  | [ ] |
| [10](#10-another-program-with-the-microphone-makes-openctrl-deaf) | Another program that uses the microphone makes openctrl deaf | Proved, whether there is one is open |  | [ ] Repaired, to try in the app |
| [11](#11-shortcuts-with-signs-fail-on-some-keyboards) | Shortcuts with signs fail on keyboards without that sign, such as some for Hindi or Tamil | Proved |  | [ ] Repaired, to try in the app |
| [12](#12-menus-of-apps-made-of-web-pages-can-be-invisible) | Menus of apps made of web pages can be invisible | Both proved |  | [x] On a page of our own in a window of our own, not yet by voice |
| [13](#13-text-and-terminal-inside-a-code-editor-may-be-unreadable) | Text and terminal inside a code editor may be unreadable | Both proved |  | [x] In one editor with its setting for screen readers, not yet by voice |
| [14](#14-a-folder-cannot-be-opened-by-its-path) | A folder cannot be opened by its path | Proved |  | [ ] |
| [15](#15-full-screen-works-only-in-browsers-and-folders) | Full screen works only in browsers and folders | Proved |  | [x] For three apps of Windows, not yet by voice |
| [16](#16-dates-and-times-cannot-be-set-in-fields-made-for-them) | Dates and times cannot be set in fields made for them | Proved |  | [x] On a page of our own, 24-hour clock, not yet by voice |
| [17](#17-large-web-apps-may-be-too-slow) | Large web apps may be called too slow | Both proved |  | [x] On a page of our own, not yet by voice |
| [18](#18-a-coding-agent-inside-wsl-is-not-found) | A coding agent inside WSL is not found | Proved |  | [ ] Said in the settings, and new folders are found, to try in the app |
| [19](#19-smaller-ones) | Smaller ones | To try |  | [ ] |
| [20](#20-a-long-story-is-written-and-then-openctrl-asks-whether-to-paste-it) | A long story is written, and then openctrl asks whether to paste it | Questions proved, which one it was is not known | Yes | [ ] Repaired, to try in the app |
| [21](#21-a-hand-at-the-mouse-stops-the-work) | A hand at the mouse stops the work | Proved | Yes | [ ] Repaired, to try in the app |
| [22](#22-the-bar-cannot-be-pulled-with-the-mouse) | The bar cannot be pulled with the mouse | Cause proved | Yes, in 0.3.0 | [ ] Repaired, to try in the app |

Begin with 1, 2 and 3. Number 2 and 6 may be gone once 1 is repaired, and 7 may be the cause of 3.

## One by one

### 1. Music starts again and again

- **What happens:** openctrl plays a song. The microphone hears it, and the words of the song count as the next command, or as a
  correction of the running task. So the AI starts a song again.
- **Why:** openctrl has to know that the computer itself plays. On the Mac it asks every program whether it plays, on every
  speaker (`openctrl-desktop/src/microphone/mac.rs:73`). On Windows it only measures how loud **the standard speaker** is **at
  that instant** (`openctrl-desktop/src/microphone/windows.rs:58`, `computer_plays`). In a quiet moment, or if the sound goes to
  another speaker or headset, the answer is "nothing plays". Over Bluetooth, the sound also comes later than the measurement.
- **How sure:** the difference is proved. That it is the cause of the owner's loop is likely. In the code there is nothing that
  starts a song again by itself.
- **Try it:** open the bar and play a song. The hint that the computer plays sound has to stay all the time. Then send the browser
  to another speaker in the sound settings. If the hint goes away, this is the cause. If the loop comes although the hint stays,
  look at what the AI does: whether it presses play a second time because it cannot see that the song plays.
- **Repair:** go through the sound sessions of all active speakers, as `recorders_of` in the same file does for microphones. A
  session that is active and loud enough counts, except those of openctrl. Keep "it plays" for 2 to 3 seconds after the last
  sound.
- **Done:** `openctrl-desktop/src/microphone/windows/plays.rs`. "It plays" holds for as long as the sound has lasted, between 1 and
  3 seconds. A flat 3 seconds would have made the sound of a new message take away what the person is saying, because after 2
  seconds it counts as a film (`SHORT_SOUND` in `openctrl/src/voice/hands_free.rs`). Tried with a tone of another program that
  pauses for a second and a half: it was silent at 41 of 59 looks, and openctrl knew at each of them that it plays.

### 2. Spoken words appear, vanish and appear again

- **What happens:** the words in the bar are written, taken away and written anew, and a running task stops and goes on.
- **Why:** the same wrong answer as in 1. In a quiet moment a sentence begins as one of the person. Half a second later the next
  look says that the computer plays, and the words are taken away (`openctrl/src/voice/hands_free.rs:161` and `:393`). The task
  gets an empty sentence and goes on (`openctrl-ui/src/bar.rs:643`).
- **On both systems, and meant like that:** while somebody speaks, the model on this computer reads the whole sentence anew about
  three times a second and corrects itself (`third-party/tinyasr/src/session.rs:35`). With Sarvam, the live text shows only the
  newest part of a long sentence, and the first part comes back at the end (`openctrl-cloud-speech/src/connection.rs:149`).
- **Try it:** speak in a quiet room without any sound from the computer. If the words still jump, it is the second kind. Write
  down which speech service is chosen, and how busy the processor is.
- **Repair:** first number 1. Then look again. A repair of the second kind is in shared code and changes the Mac, so ask the owner
  first.

### 3. A message is not sent in a chat app

- **What happens:** openctrl finds the chat, but the message does not go out.
- **Why:** not known. The owner saw it, and no test on Windows works a chat app. Many of them are web pages in a window of their
  own, and what is in them belongs to another process. These are the places to look at, the most likely first:
  1. "Ask before paying, deleting and sending" is still on from 0.1.0. Then openctrl waits for a yes.
  2. The chat was found, but only marked and not opened, see number 7. Then there is no field to type into.
  3. The field for the message does not show what was typed, or shows it with other characters. If a field tells its content,
     openctrl waits after each 20 letters until they are there (`openctrl-desktop/src/windows/input/letters.rs:75`). If they do
     not come, it says that nobody knows whether they arrived.
  4. The field counts as one line instead of several, or as no field at all (`openctrl-desktop/src/windows/read.rs:532`,
     `windows/kind.rs:100`).
  5. Return or the button to send is held back by a safety rule. Then openctrl says why.
- **Try it:** in a chat with yourself, one step at a time: "click" and the name of the chat, "click the message field", "type
  hello", "press enter". The first step that fails shows which place it is. Write down the exact words that openctrl shows.
- **Repair:** depends on that. A rule must not be loosened for it.
- **Found:** it is the third place. An empty field on such a page says that nothing is in it, but gives its name, such as "Type a
  message", as its text. openctrl took that for something that has to stay, waited for it in vain, and said that nobody knows
  whether the letters arrived, although all of them had. After that nothing is sent. Now a field that says it is empty is empty
  (`stays_and_goes` in `windows/act/field.rs`).
- **Tried:** with a page of our own that works like a chat, in a window of our own with the part of Windows that shows web pages.
  Before, a second message ended after 1.2 seconds with "nobody knows". Now it takes 0.1 seconds, and the page got every message, with
  Return and with the button.
- **Found in a real chat app:** the app paints its page itself, and the page has an invisible window of its own besides, in another
  process. If openctrl gives the focus to a field through the interface for screen readers, this window comes to the front. It takes
  every click and key, also those of the person, and nothing comes of them. openctrl took it for another app and stopped.
- **Repaired:** the field says that it has the focus, then the app itself comes back to the front at once, and the keys go the way they
  go for a person (`trust` in `windows/act/keyboard.rs`, `uncover` in `windows/act.rs`). From then on nobody tells whether the page
  moves the focus. So openctrl only does there what it can see:
  - At most 4 letters go out before the field has to show every one of them.
  - Return and Tab only go out directly behind letters that were seen there, as the last thing of a step.
  - No other key goes out, and nothing over the clipboard. openctrl says so, and the AI takes a button instead. So a field for
    messages cannot be emptied there, and no words can be taken out of it. Putting other words in their place works.
  - Nothing is typed into a field that does not show it, such as one for a password or a date.

  The invisible window counts as the app only if this app started it, the window of the app is directly below it, and all of it lies
  inside (`is_page_of` in `windows/names.rs`).
- **Tried there:** 38 of 38 times letters arrived in the field for searching, the last 10 with the finished repair. Before, it was 0 of
  45. Three messages went out in the chat of the person with themselves. The list of chats showed the last one.
- **Still open:** the text of the messages in that chat was not among what openctrl saw in the window, only who sent them and when.
  Right after openctrl itself has emptied the field for searching, the first letter can get lost. It notices that, and the
  next try works. And in such an app no field says that it has the focus. So "type hello" without the name of a field may not find the
  one that the person has clicked. To try it on a page of your own, set `COREWEBVIEW2_FORCED_HOSTING_MODE` to
  `COREWEBVIEW2_HOSTING_MODE_WINDOW_TO_VISUAL` for an app that shows pages in itself.

### 4. The menu of a code editor does not open a terminal

- **What happens:** "open a new terminal" says that there is no such entry in the menu.
- **Why:** such editors draw their menus themselves and probably write the shortcut behind the name, such as "New Terminal
  Ctrl+Shift+`". A name has to be the same as a whole (`openctrl-desktop/src/windows/names.rs:172`, `is_called`). For the Mac this
  was repaired in commit `5e2cc0a` with `without_keys` in `mac/menu.rs`, for Windows it was not.
- **Try it:** open the menu, then let a coding agent look at it with the tool `see`, or say "show numbers". Write down the exact
  names.
- **Repair:** leave out a shortcut at the end of the name, in `is_called` of Windows and in the list that the AI gets.
- **Done:** `without_keys` in `openctrl-desktop/src/windows/names.rs`, also for two shortcuts one after the other. A letter alone, as
  in "Vitamin C", stays. Tested with names of this kind, not yet with an editor on the screen.

### 5. Cells of a spreadsheet app can be neither read nor filled

- **What happens:** "type 120" in a cell says `This control takes no text.` The AI does not see what is in the cells either.
- **Why:** a cell counts as a row (`openctrl-desktop/src/windows/kind.rs:96`), and its value is left out (`windows/read.rs:606`).
  The Mac knows cells (`in_sheet` in `mac/act.rs:1251`). The documentation says that this is missing.
- **Repair:** entries with a name such as "B2" are cells with a value, and typing goes there as on the Mac: without waiting until
  the field shows it. Then change the rows about this in `docs/reference/steps.md` and `docs/guide/`.
- **Done:** `openctrl-desktop/src/windows/sheet.rs` knows the cells, `choose_cell` in `windows/act/keyboard.rs` types into them. Tried on
  the screen with one spreadsheet app and an empty sheet: numbers, a long text, a formula, over something old, deleting, and reading
  all of it. The app itself was asked afterwards what is in its cells. A look took 0.3 to 0.6 seconds, also at a full sheet.
- **What the app does wrong, for whoever changes this:**
  - It answers that a cell has the focus as soon as it is asked for that, and the letters still go to the cell before. So a cell is
    chosen (`SelectionItem`) and never gets the focus.
  - It answers that a value was set, and even reads it back, but the sheet never gets it. So everything is typed.
  - If another cell is chosen while one is open, it writes the name of the new one into the open one. So openctrl refuses that.

### 6. Stop the music and continue can do the opposite

- **Why:** both depend on the answer of number 1 (`openctrl/src/voice/aside.rs:111`, `openctrl/src/engine.rs:524`), and the key
  for it only changes between playing and pausing (`openctrl-desktop/src/windows/dials.rs:74`).
- **Repair:** first number 1. Better still, ask the media sessions of Windows
  (`GlobalSystemMediaTransportControlsSessionManager`), which know whether something plays and have separate commands to play and
  to pause.
- **Done:** `openctrl-desktop/src/windows/media.rs`. Tried with a player of its own: begins, pauses, goes on. The key is left for
  players that Windows does not know. For those, "stop the music" can still start something else that was paused.
- **After a review:** if a player only answers late, the key is not pressed as well, because it would start again what has just been
  paused.
- **Still open, and shared with the Mac:** "stop the music" and "play the music" are the same command in the core (`PlayOrPause`). If
  the song has ended by itself up to 3 seconds before, "stop the music" can start the last player. For that, the core needs a command
  that only pauses, in a commit of its own as rule 2 says.

### 7. An entry of a list is only selected and not opened

- **What happens:** openctrl says that it opened an entry, but the app only marks it. The AI may then do the same again and again.
- **Why:** on Windows, a row is first selected and pressed only if it cannot be selected
  (`openctrl-desktop/src/windows/act.rs:870`, `ways`). The Mac presses first (`mac/act.rs:877`).
- **Try it:** open a chat, a mail and a song from a list by saying its name.
- **Repair:** press first where an entry can be pressed, but not in the file manager, where that would open the file.
- **Done:** `ways` in `windows/act/ways.rs`. Also not in the windows for choosing a file, which use the same list, and not in
  classic lists, where a press does what a double click does. After a review also not in classic lists whose name a toolkit has
  changed, and not if openctrl cannot learn what the entry is in.

### 8. Steps are left out after a look at the settings

- **What happens:** after openctrl has looked at the settings of Windows or at the calculator, a later step can be left out, with
  the words `Left out, because a text that openctrl read may have asked for it`.
- **Why:** what stands in apps of the system is no text from somebody else. The list for that
  (`openctrl-core/src/safety/places.rs:211`, `shows_the_computer`) knows the settings of Windows only as `SystemSettings.exe`. But
  the rules get `windows.immersivecontrolpanel_cw5n1h2txyewy!…`, as the test in `openctrl-desktop/src/windows/on_windows.rs:189`
  shows. The calculator is only there with its name on the Mac.
- **Repair:** add the names of both apps on Windows. `is_calculator` below it has those of the calculator already. This is shared
  code, but a name from Windows changes nothing on the Mac.
- **Done:** `shows_the_computer` knows both. The settings count only with the whole name of the package, which nobody else can have.

### 9. Harmless pages of the settings are closed

- **What happens:** openctrl says that it cannot work a harmless page of the settings, such as Home, Ethernet, Clipboard or the
  properties of a speaker.
- **Why:** on Windows only the pages in a list are open (`openctrl-core/src/safety/reach/settings.rs:134` and `:340`). If openctrl
  cannot read all headings of a page, as in a narrow window, the page stays closed as well
  (`openctrl-desktop/src/windows/habits.rs:75`). On the Mac this was widened for 0.2.0.
- **Try it:** open each page of the settings once and note which ones are refused, with the title that openctrl gives them.
- **Repair:** add the harmless ones to the list. **The owner decides which ones.** Privacy, security, passwords and accounts stay
  closed.

### 10. Another program with the microphone makes openctrl deaf

- **What happens:** the bar says that another app uses the microphone, and only "stop" counts. The name "Hey openctrl" is not
  heard.
- **Why:** openctrl takes that for a call. On the Mac, the voice assistant of the system and recorders of the screen are left out
  (`openctrl-desktop/src/microphone/others.rs:16`). On Windows these programs have no name for openctrl, so nothing is left out.
- **Try it:** look at the page about the microphone in the settings of Windows, which shows who uses it right now.
- **Repair:** a list for Windows, by the file of the program, and only for those that are surely no call. In doubt it stays a
  call.
- **Done:** the live captions of Windows and its tool for pictures and films of the screen no longer count (`is_no_talk_on_windows`
  in `microphone/others.rs`). They are known by the folder that only Windows can write to. Voice access and the dictation of
  Windows still count, because they would carry out or write down the same words. On the Mac nothing changes. A film that the same
  tool plays does count as sound of the computer, so that words in it are no commands.

### 11. Shortcuts with signs fail on some keyboards

- **What happens:** `This keyboard does not have this key.` for a shortcut with a sign such as `,` or `/` or a backtick.
- **Why:** if the keyboard has no such sign, only letters and digits fall back to the place on an American keyboard
  (`openctrl-desktop/src/windows/keys.rs:93`). On the Mac all signs do, if the keyboard has no Latin letters (`mac/keys.rs:52`).
- **Repair:** the same rule for Windows.
- **Done:** `american` in `openctrl-desktop/src/windows/keys.rs`, only if the keyboard has no Latin letter at all. Tested with a
  pretend keyboard, not yet with a real one.

### 12. Menus of apps made of web pages can be invisible

- **What happens:** a menu that opens with a right click, or a list to choose from, is not in what openctrl sees. A click there
  says that something else covers it.
- **Why:** a window that opens beside counts only if it belongs to the same process (`openctrl-desktop/src/windows/window.rs:297`,
  `popups`). In these apps it belongs to the part of the browser that shows the page.
- **Repair:** let a window count, too, whose owner is the window in front.
- **Done:** `popups` in `windows/window.rs`, but only for the part of Windows that shows web pages. Other programs own hidden windows
  of that kind, such as the console of a tool. Tried with a page of our own: without the repair no entry of the menu of a right click
  is there, with it all of them are, and a menu inside the menu opens.
- **Found with it:** a list to choose from on a web page counted as a field to type in, because browsers say that its value can be
  written. Pressing it failed with "The text in this field would be replaced". Now it is a pop-up button (`windows/kind.rs`).

### 13. Text and terminal inside a code editor may be unreadable

- **Why:** many such editors tell what is in them only when they notice a screen reader. On the Mac openctrl switches that on
  (`openctrl-desktop/src/mac/wake.rs:21`), on Windows it asks and waits for up to 2 seconds (`windows/desk.rs:277`). Reading the
  end of a terminal works only in apps that are terminals (`seen/terminal.rs:15`). This was not tried on the Mac either.
- **Repair:** find out what the editor shows. If it stays empty, tell the person which setting of the editor helps.
- **Tried** in a widespread editor, with an empty profile and a file of our own. It had two causes. The editor itself shows neither the
  file nor the terminal until its setting for screen readers is on: its field is then called "The editor is not accessible at this
  time". And openctrl did not see the field in either case, because it sits in a part that the page calls "code", and openctrl took
  that for a plain text with nothing in it.
- **Done:** such a part is looked into if it has no name (`windows/kind.rs`). The [guide](../../guide/troubleshooting.md) says how to
  switch the setting on. Then openctrl reads the whole file, code of several lines arrives letter for letter, and the terminal shows
  the command and what came. Without the setting, text typed into the terminal still ends as "may be there only in part".
- **Left out on purpose:** openctrl does not switch the setting on by itself, because the editor keeps it.

### 14. A folder cannot be opened by its path

- **What happens:** "go to the address field" is refused in the file manager, and there is no other way to go to a path.
- **Why:** that field can also start programs, so nothing is typed there (`openctrl-core/src/touch/instead.rs:62`). The Mac has a
  window of its own for paths. The step `open_folder` knows only the usual folders, such as Downloads.
- **Repair:** a step that opens a folder by its path without typing, only if it exists and is a folder. It is shared code, so it
  needs the commit of its own from rule 2.

### 15. Full screen works only in browsers and folders

- **Why:** in other apps the key can mean something else (`openctrl-desktop/src/windows/act/displays.rs:38`). That was decided on
  purpose.
- **Repair:** a list of apps in which it is known to be right, such as players for films. Do not try it out in unknown apps.
- **Done:** `knows_f11` in `windows/act/displays.rs` has the player, the picture viewer and the terminal of Windows. Each was tried with
  a file or a window of our own, into full screen and out again. Players from others are not in it, because they were not tried.

### 16. Dates and times cannot be set in fields made for them

- **Why:** the Mac has a way of its own for that (`openctrl-desktop/src/mac/act.rs:1028`, `set_date`), Windows has none.
- **Try it:** the field for a date on a website for flights, and in the calendar of Windows.
- **Repair:** type day, month and year one after the other, in the order that the field shows, and read the result.
- **Done:** `openctrl-desktop/src/windows/date_field.rs` reads such a field, `windows/act/dates.rs` fills it. Tried with a page of our
  own: a day, a time, both, only one of the two, and words that do not fit. The page got each of them. A day takes 1.2 seconds.
- **What the browser does, for whoever changes this:**
  - It says that a value was set in a small field, and nothing happens. So the digits are typed.
  - It goes on to the next small field when one is full. If that one is asked to take the focus as well, it loses its digits.
  - It says the old date for the whole field after it was changed. So openctrl reads the small fields.
  - Once in about 80 tries the hour did not arrive, and nobody knows why. So each small field is read after its digits, and filled
    once more if they are missing. On a page that loses every seventh key, 1 of 10 dates failed after that instead of 6 of 10.
- **After a review:** pages that allow only some days or hours, such as those for bookings and birthdays, narrow the numbers of the
  small fields, and openctrl did not know them any more. Now it knows them by their place, and seconds as well. A field for a week or
  a month is refused before anything is typed. A test on the screen fills seven such fields, and the page itself says what arrived
  (`windows/on_pages.rs`).
- **Still open:** a clock with 12 hours is written and covered by tests, but this computer has one with 24 hours, so it was not tried
  on the screen. The calendar of Windows and date fields of classic apps have other fields, and nothing was done for them.

### 17. Large web apps may be too slow

- **Why:** each answer may take 250 ms and a whole look 1 second, on both systems. Only the first look at an app waits longer
  (`openctrl-desktop/src/windows/desk.rs:174`).
- **Try it:** a mail site with a full inbox. Write down how often openctrl says that the app does not answer.
- **Repair:** one more try after a short wait, and only if nothing was done yet.
- **Measured** with a page of our own that looks like an inbox. With 100 messages a look takes 0.13 seconds and with 1000 it takes
  0.23. It was slow only in the first two seconds after the page had opened. There, 5 of 11 tries went wrong with 1000 messages: the
  app "did not answer", or the look showed an empty page and did not say that anything was missing.
- **Done:** `once_more` in `windows/desk.rs` reads a second time after 0.15 seconds if an answer came too late or the page is empty.
  An app that has answered before now has half a second. After that, 0 of 12 tries went wrong. With 3000 messages in one list, 1
  look of 19 still leaves out the list, before it was 4 of 15, and says so.

### 18. A coding agent inside WSL is not found

- **What happens:** the settings say that a coding agent is not on this computer, although it runs in the terminal.
- **Why:** openctrl looks in the usual folders of Windows and in the `PATH` from its own start, for files that end in `.exe` or
  `.cmd` (`openctrl-drivers/src/own_agent/home.rs:16`). It does not look into the Linux inside Windows (WSL). An agent that was
  installed while openctrl was running may be found only after a restart.
- **Try it:** `where claude` in the Command Prompt. If that finds nothing, the agent is only in WSL.
- **Repair:** say in the settings that an agent inside WSL is not found. Read the `PATH` of Windows anew instead of only at the
  start.
- **Done:** both. `openctrl-desktop/src/windows/programs.rs` adds the folders that have come since the start, each time before
  openctrl looks for an agent.

### 19. Smaller ones

- A click at a point was refused now and then with "it is not there any more", because the picture was taken while the window painted
  itself: 9 of 35 times in a test on this computer. Repaired with a second look (`windows/act/click.rs`), after that 0 of 35.
- The brightness of a laptop: there is only one way to set it (`openctrl-desktop/src/windows/dials.rs:220`).
- A field that shows a hint in grey, such as "Type a message": is the hint taken for text? It was, see number 3.
- In an old web app with a low field for messages, the site may not notice a text that was set, and send the old one
  (`windows/habits.rs:209`).
- The first "Hey openctrl" after a quiet minute may be missed, because the helper for speech has to start again
  (`openctrl-speech/src/speech.rs:81`, `openctrl/src/voice/wake.rs:20`). On both systems, but Windows starts programs more slowly.
- On a slow computer, words come late and a sentence can end too early. Nothing about speed was measured on Windows.
- Alt+Space does not open the bar if another app has it. The settings offer three other shortcuts.
- "Find" in the new mail program of Windows: openctrl knows only the classic one, where the keys for it forward the mail
  (`openctrl-core/src/safety/typing/keys.rs:197`). Look at what they do in the new one.
- The app of the assistant that comes with Windows is not in the list of assistants
  (`openctrl-core/src/safety/places-windows.txt:190`), so a prompt for it may be taken for a message to a person.
- A program that registered itself for web links counts as a browser, and a browser without a readable address is refused
  (`openctrl-desktop/src/windows/system.rs:646`).

### 20. A long story is written, and then openctrl asks whether to paste it

- **What happens:** the owner asked for a very long story in a word processor, with 0.3.0. The AI wrote it, and then a card asked
  whether it may be pasted. They want no such question.
- **Why:** not known for certain, because nobody has the words of the card. Three ways lead to one:
  1. With the questions off, openctrl looked at the first word of a question of the AI. "Shall I paste it?" was held back. "Paste it
     into the document?", "Ready to paste it?" and "How would you like to proceed?" came through. Tests show that.
  2. "Ask before paying, deleting and sending" is still on from 0.1.0.
  3. A coding agent worked over MCP. In 0.3.0 openctrl asked "Paste into …?" for it.
- **What else would have stopped the story** (proved by reading and with made-up apps):
  - After 2,000 letters, each further part looked as if nothing had changed. The task ended after three of them.
  - Every line break was a press of Return, and the letters came one after the other.
  - In a document of more than about 20,000 letters, openctrl did not see that a pasted text had arrived.
  - After a press of Return in a long document, "done" was no end: the AI heard that a form is still there. A small model wrote a new
    part four times because of that, until the play was cut off.
- **Repair:** `openctrl-core/src/task/questions.rs` shows only what the person alone knows. `task/drafts.rs` notices a story that
  stands only in the answer, and an answer before anything was typed. `in_one_piece` in `openctrl-desktop/src/seen/typed.rs` pastes
  long texts, and `arrival` in `windows/act/keyboard.rs` looks whether their end is there. Return in a text of several lines sends
  nothing, except in a chat and in a terminal (`only_breaks_a_line` in `task/drafts.rs`).
- **Tried on a Mac with a small model and a made-up document:** "write a very long story about a lighthouse in the document" gave
  3,300 words in 10 parts and, the second time, 2,600 words in 7 parts. "Make it longer" was played three times. It added to the end
  each time. One of them never ended and showed the fault with Return, and after the repair it ended at once. No question came up.
  That shows what the AI does, and nothing about typing on Windows.
- **Try it**, with the word processor of Windows and with one in a browser. First look in Settings, Safety, whether "Ask before
  paying, deleting and sending" is off. Write down the words of every card that comes up.
  1. Empty document, "write a very long story about a lighthouse in the document". No card, and the story stands in the document, in
     the right order, with line breaks and quotation marks.
  2. "Make it longer." The new part stands behind the old one, and nothing is gone or there twice.
  3. A document with a line of your own and the caret at its beginning, and another window in front. "Write a long story about a
     lighthouse behind it." Your line is still there, before the story.
  4. Copy a word before it, and paste after it. It is still that word.
  5. Say "stop" in the middle. At most the part that is being pasted still arrives.
  6. The same in Hindi or Tamil, by voice.
  7. "Tell me a story about a lighthouse." It stands in the bar, and nothing is typed. Then "make it longer": the longer one stands in
     the bar as well, and the document is as it was.
  8. Ask for 10,000 words. Above 20,000 letters openctrl looks at what stands before the caret.
  9. In an app that does not say where the keyboard is, openctrl types one line in each step and pastes nothing. See how far a story
     gets there.
  10. In a chat app, with yourself as the other one: "write to me that I am late, and tell me what is in my calendar today". One message
      goes out, the calendar stands in the bar, and nothing of it in the chat.
- **On the server first:** `a_long_story_is_pasted_part_by_part` in `windows/on_screen.rs` needs a screen and has never run.

### 21. A hand at the mouse stops the work

- **What happens:** the person moves the mouse while openctrl works. The bar says "Your turn", and nothing goes on until somebody
  presses "Resume".
- **Why:** it was built that way on both systems. A movement of more than 24 points counted as taking over. On 2027-01-01 the owner
  decided that openctrl has to go on.
- **Repair:** nothing that the person does with the mouse changes the task (`openctrl-desktop/src/windows/stop.rs`). Each press and
  each turn of the wheel carries its own place in the same event (`windows/input.rs`, `windows/post.rs`). Before everything that
  needs the real pointer, openctrl waits until no button is held and the mouse was still for 0.3 seconds, 2 seconds at most for one
  step (`openctrl-desktop/src/hands.rs`). If the person lets go of the button in the middle of a drag, openctrl ends it there and
  says that it does not know what came of it. If the person goes to another window, openctrl sends nothing to it. It waits until
  their hands rest and hold nothing down, brings its own window back and does the step that was not done
  (`openctrl-core/src/task/back.rs`). If they pressed something in its own window, it looks again before it writes or sends
  (`openctrl-core/src/task/beside.rs`).
- **What the computers said on 2027-01-02:** a mouse and a pen moved every 3 thousandths of a second, and nobody waited for them.
  On Windows 10 (server 2022), 17 of 8,188 presses landed beside their place, up to 49 pixels away. Twice one of them must have hit
  another window, which then lay over this one and got all the presses after it. On Windows 11 (server 2025) it was none of 9,180. We
  had suspected the watcher of the stop keys, and that was wrong: it happened also when nobody watched the mouse. Now Windows holds
  the pointer at the place of the press for that moment (`Pinned` in `windows/post.rs`). With that it was none of 5,940 on each of
  them. The test `every_press_lands_at_its_place_while_the_mouse_moves` asks for it 1,000 times.
- **Try it:** say "write a letter to the landlord about the heating" with an empty document in front, and move the mouse in circles
  all the time. The text has to arrive complete, and the bar must not say "Your turn". Then the same with "draw a house" in a
  drawing app: openctrl waits for your hand for 2 seconds before the first line, and not again before the others. Move the mouse
  also in the middle of a line, and look how far it bends. Move a file to another folder by voice, and click in the middle of it:
  openctrl must not say that it is done if the file is somewhere else. While openctrl clicks in a picture, go to "Stop" in the bar
  with the mouse: the pointer may not jump away under your hand. At last press Esc twice while the mouse moves: it has to stop at
  once.
- **Try it with a second window:** begin the same letter and click into a chat app while the AI thinks, and once more while
  openctrl types. Nothing of the letter may stand in the chat. The bar says "Waiting until you are done there", the document comes
  back to the front after about a second, and the letter ends up complete and only once. Do the same with Alt + Tab, with the
  Windows key and a number, with the button in the task bar, with its small picture, and with a window in the view of all windows.
  Then write in the chat for 15 seconds without a pause: the window must not be taken from you. Write again and hold down Backspace
  for 3 seconds: the document may come back only after you let go. Click into the chat each time the document comes back: after the
  third time within one step, the AI says what is going on or tries something else, and nothing is stuck.
- **Try it with what was only thought about:** go to the other window with a finger, with a pen, with the keyboard on the screen and
  through a program that controls this computer from afar. If openctrl does not come back then, the AI hears that something else came
  to the front, and nothing may be typed into the other window. A private window, such as a password manager, stays in front on
  purpose.
- **How sure:** written and checked on a Mac. The tests with a real pointer are in `windows/on_screen/hands.rs`. Not tried on
  Windows yet.

### 22. The bar cannot be pulled with the mouse

- **What happens:** the person takes hold of the bar at its edge, and it stays where it is. On a Mac it goes along.
- **Why:** openctrl asks GPUI to let the system move the window (`start_window_move`). GPUI 0.3.0 has that for macOS and Linux only.
  On Windows the call does nothing and says nothing. The other windows are not affected: Windows moves them itself. Where openctrl
  draws the title bar, as in the windows for pictures and videos, it tells Windows which part that is (`openctrl-ui/src/window_bar.rs`).
- **Repair:** on Windows, openctrl moves the bar itself as long as the button is held, and the sign of a recording in the same way.
  `openctrl-ui/src/panel/carry.rs` asks Windows a hundred times a second where the mouse is and whether its button is still down, and
  `under_pointer` in `openctrl-ui/src/place.rs` says where the window belongs. It is always whole on the display with the pointer. The
  question is asked beside the thread of the windows. So if openctrl is busy for a moment, the window still ends where it was let go.
- **Repaired with it, found in the code:** after a finished task, the bar stays while the pointer is over it. But openctrl compared
  pixels with points, so at 150 percent only the left and upper two thirds of it counted. And a bar that somebody holds stays, too.
- **Not known, and only a computer with Windows can tell:**
  - Whether the bar follows smoothly while another app is in front, also a fast mouse that has left it, a finger and a pen. Windows is
    asked about the button and not the window, so nothing has to reach the bar for that.
  - What Windows does at the border to a display with more than twice the scale, to the left or above. By the code, the bar could get
    larger and smaller there without an end. So it now arrives small, and Windows makes it larger (`arriving` in `place.rs`). On a Mac,
    only a model of it was tried.
- **Try it:**
  1. With another app in front, pull the bar very fast and let go far away from it. Do it on Windows 10 and 11.
  2. Pull it at its left and right edge, slowly and fast, while you type, while a task works, and with a long answer open. Hide it and
     open it again: it is where you left it.
  3. Take it to a second display with another scale and back: 100 percent on the right, and 150, 200, 225 and 250 percent on the left.
     Then the same with one display above the other, and with the 100 percent on the left. Leave the bar at the border between them.
  4. Hold the card of a finished task at its right edge for ten seconds, and once over the task bar. It stays. Let go and take the
     mouse away: it leaves.
  5. Pull it with a finger and with a pen. Press the right button for a moment while you pull.
  6. Buttons, suggestions and the text do what they did before, also if the hand shakes a little.
  7. Type a few words, pull the bar or click right above or below the words, and type on: nothing is selected or replaced.

## Never tried on Windows

These have no known fault, but no test and no note shows that they work there. Go through them once and make a row of whatever fails:

- Every app that does not belong to Windows: chat, mail, code editors, office apps, players
- Working in a terminal, and a coding agent that runs in it
- The own agents as the AI of openctrl: every measurement comes from a Mac
- The packed speech model: how fast it is and how much memory it takes. Also the name "Hey openctrl"
- Asking what is said in a clip that plays
- "Move this window to the other screen". openctrl presses the keys that Windows has for it, and the only test there is for a computer
  with one display. Try an ordinary window, a maximized one, and two displays with another scale
- The update from 0.1.0 to 0.2.0 inside the app, and the installer on a computer that people use
- Work while the display is off
- `openctrl --help` in a terminal

## On both systems

These are not faults of Windows. Their code is shared, so a repair changes the Mac, too. Leave them out here:

- While something plays, only short words such as "stop", "louder" and "next" count, and one from a song can count as well.
- With loud music that has no pause, "stop the music" is not heard. For that, openctrl would have to take the sound of the
  computer out of the recording.
- An install that began with 0.1.0 keeps the switch that asks before sending.
- Code editors add something to what is typed. Code of several lines is therefore pasted, but one line of a comment with Return behind
  it is typed. Before other code, the editor then makes that a comment, too, and openctrl reports it as done
  (`openctrl-desktop/src/seen/typed.rs`, `is_code`).
- Highlighted code on a page takes up a place in the look for every word. Some hundred words fill all 400, and openctrl says that a
  part is missing.

## Closed on purpose

Not faults either. The owner can decide otherwise:

- The registry, services, devices, disks and the log of events can be looked at, but not worked. Banks, wallets and password
  managers stay closed.
- An app that runs as administrator can be neither read nor worked, because Windows does not allow it.
- When a file is renamed, a long name that the person did not say may be held back. On the Mac the field for it can be told from
  the one that runs commands, on Windows it cannot (`openctrl-core/src/safety/typing.rs:765`).

## Compared and the same

By reading the code, not by trying: opening, switching and closing apps, opening the usual folders, replacing and selecting text,
pasting code, dragging and drawing, volume, dark mode, screenshots, the commands that work without AI, the shapes of commands in
PowerShell that need an order, starting and ending the own agents. A recording is never handed over twice, and the helper for
speech does not start over and over again.
