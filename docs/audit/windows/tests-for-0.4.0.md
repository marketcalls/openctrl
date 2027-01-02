# Windows: what to test before 0.4.0

Pictures, videos and the access without questions for coding agents were written on a Mac. For Windows all of it compiles, and
nothing of it has run there. This page says what to try, the most important first. Until a row is ticked, it counts as "not tried
on Windows yet". How to set up the computer and what to write down for a fault is on [the first page](README.md).

Test on Windows 11. If there is a Windows 10 computer, do part 1 and the rows with "(10)" there, too.

## Part 1: what the computer tests by itself

About an hour, mostly waiting. Quit the installed openctrl first. In "Git Bash", in the folder `openctrl`:

| | Command | What it does | Leave the computer alone? |
|---|---|---|---|
| [ ] 1 | `bash scripts/check.sh` | All tests that need no screen | No |
| [ ] 2 | `cargo test -p openctrl-desktop film::windows -- --ignored --nocapture --test-threads 1` | Records windows, sound, pointer and camera | Yes |
| [ ] 3 | `cargo test -p openctrl-desktop windows:: -- --ignored --test-threads 1 --show-output` | Reads, presses and types on the real screen, and repeats number 2 | Yes |

The camera goes on for some seconds, a quiet tone plays, and one test of number 2 waits until somebody locks the computer.

Keep everything that the commands print. In number 2 these matter most, in this order:

1. `a_window_is_recorded_while_a_clock_runs_in_it`. If it fails, the others say nothing.
2. `a_hidden_app_is_in_no_picture_of_a_video`. It must also say that it saw the color while the app was **not** hidden, or it proves
   nothing. "NOT TRIED" means that the part of Windows for videos is missing.
3. The same in harder places, where only reading the code found faults so far:
   - `a_hidden_app_is_in_no_picture_behind_a_window_that_lets_it_through`
   - `a_hidden_window_that_is_recorded_alone_stays_covered_while_nobody_sees_it`
   - `a_hidden_dialog_is_in_no_picture_of_a_window_that_moves_below_it`, which needs Windows 11 24H2 or newer
   - `a_hidden_app_that_hangs_is_in_no_picture`
4. `an_area_is_cut_out_exactly_there`, with two displays of different size if there are two.
5. `how_large_a_video_windows_writes_and_reads`, which only measures. Write down what it prints.

**If number 2, 3 or 4 of this list fails, stop there and repair it first.** Something hidden that can be seen in a video is the worst
fault of this version.

## Part 2: pictures, by hand and by voice

Use your own things: an empty document, a made-up mail, a chat with yourself.

**Taking**

- [ ] "Take a picture of this window": the editor opens with it. openctrl itself is not in the picture.
- [ ] "Take a screenshot": it is saved at once, and "show my pictures" shows it.
- [ ] "Take a picture of an area": the screen gets darker. Say "window one", "bigger", "take it". Once more with the mouse.
- [ ] The same with the display at 100, 125, 150 and 200 percent. The picture is sharp, and nothing is moved or cut off. (10)
- [ ] Two displays of different scale, the larger scale on the right: an area and a window across both. Then a display on the left
      of the main one.
- [ ] Type half a message in a chat, do not send it, call openctrl only by voice and say "take a picture of an area". Press Enter.
      **The message must not go out.** Escape closes the dark screen, and the keyboard is back in the chat.
- [ ] Hide an app in the settings and take the whole screen: the app is black or missing, also if it lies half under another window.

**Working on it**

- [ ] "Put a red arrow on Save", "write click here next to it", "undo", "redo", "make it blue".
- [ ] Draw, move and size a mark with the mouse. Nothing jerks.
- [ ] "Hide the mail address", save, and open the file in another app: the address is not there.
- [ ] "Hide everything private" on a picture without private things, and on one with a mail address.
- [ ] Words in Tamil, Hindi and English, and an emoji, can be read in the saved file.
- [ ] On a small display, or at 200 percent, every button can be reached.

**What happens with it**

- [ ] "Copy it", then paste into a mail, a text program and a chat app. What had been copied before comes back after "insert it".
- [ ] "Insert it" puts the picture into the app used before, and nothing is sent.
- [ ] "Send it to" and your own name, in a chat with yourself: it arrives once.
- [ ] "Save it as" with a name that has `:` or `?` in it. "Show it in the folder". "Print it".
- [ ] "Delete it": the file is in the recycle bin. "Undo" brings it back.
- [ ] "Show my pictures with" and a word that stands in one of them.

## Part 3: recording and cutting, by hand and by voice

The window for this is being built. Begin once "record this window" opens it.

- [ ] "Record this window with my voice", speak for 20 seconds, "stop". Picture and voice go together.
- [ ] "Record the whole screen with the sound of the computer". Plug in headphones in the middle. Leave a silent part in it.
- [ ] Hide an app and open, move and close it while you record. Switch windows with Alt and Tab, change the virtual desktop, and
      rest the mouse on the task bar, so that the small pictures appear. **It is never to be seen.** (10)
- [ ] The same with the page of a hidden website in a browser.
- [ ] With the camera: pull it out in the middle. The rest goes on, and openctrl says so.
- [ ] "Pause", "go on", "remember this place", "stop". These words are not in the finished video.
- [ ] While something is hidden, look through your usual apps for a window that gets a black cover without a reason.
- [ ] The colors of the camera are right, and the picture stands neither on its head nor mirrored.
- [ ] Lock the computer while it records, let it sleep, and unplug the recorded display. Each time the video opens and goes up to
      that moment.
- [ ] "Cut out from 0:05 to 0:10", "bring it back", "hide the top right corner", "undo".
- [ ] "Save it", "save it as a GIF". Play both in another app and send the MP4 to a phone.
- [ ] One hour with voice. Clap at the beginning and at the end: picture and sound still go together.

## Part 4: coding agents

- [ ] In YOLO mode, an agent works in an app, and openctrl asks nothing.
- [ ] "Stop" stops the agent at once. Afterwards it goes on only when you allow it.
- [ ] A password manager, a page of a bank and a terminal stay closed to it.
- [ ] Let an agent write a long text into a document, part by part. While it thinks between two calls, click into the middle of the text.
      The next part does not land there: the agent looks first. Then click into another window while it thinks. The document comes back
      by itself, and nothing lands in your window.

## Part 5: long texts, and your hands beside openctrl

Both stopped the owner's own work, so they matter as much as part 2.

- [ ] A very long story goes into a document without a question: everything under "Try it" in
      [number 20](faults.md#20-a-long-story-is-written-and-then-openctrl-asks-whether-to-paste-it).
- [ ] The mouse pauses nothing, and a click into another window ends nothing: everything under "Try it" in
      [number 21](faults.md#21-a-hand-at-the-mouse-stops-the-work).
- [ ] Both together: while the long story goes in, click into a chat with yourself, several times and also in the moment in which a
      part appears. Nothing of the story stands in the chat, and no part is missing or there twice. Then click into the middle of the
      document. The AI is told to put the caret at the end before it writes on. Nobody knows yet whether it does: the next part must
      not stand where you clicked.
- [ ] Copy a word of your own before the long story, and press Ctrl+V in the chat after some of its parts. Your word comes, and never a
      part of the story. The same with a document on a web page that openctrl cannot read. There, wait 5 seconds after the click.
- [ ] "Take a picture of this window in 5 seconds". Move the mouse all the time and open a menu. The bar counts down to 1 and never
      says 0, and the menu is in the picture.
- [ ] "Take a picture of the whole page" in a browser, and click into another window while it scrolls. Your window does not scroll,
      the page comes back, and the picture goes to its end.
- [ ] "Insert it", and click into another window at once. The picture stands once in the app that was in front before, and nothing of
      it in the other window.
- [ ] Say "insert it" in a chat with yourself and open another chat in the same window at once. No picture stands in either of them,
      and openctrl says that something else is open there.
- [ ] The document and a chat are two windows of the same browser. While the long story goes in, click into the chat. The document
      comes back, and nothing of the story stands in the chat.
- [ ] Let it ask something that only you know, such as which of two people called Sam you mean. Click into another window and answer
      from there. The app that it worked in comes back, and the answer goes there.
- [ ] Switch the internet off for 3 minutes while it works. The bar says what it waits for, and it goes on by itself afterwards.
- [ ] Say "stop" directly after a part of the long story was pasted into a page that openctrl cannot read. It stops at once.
- [ ] Move the mouse over the dark screen after "take a picture of an area" and "window one": what you chose stays chosen.
- [ ] Record a window and move, click and turn the wheel all the time. The recording neither pauses nor ends.
- [ ] Pull the bar to another place with the mouse, and to another display if there is one: everything under "Try it" in
      [number 22](faults.md#22-the-bar-cannot-be-pulled-with-the-mouse). (10)

The tests of number 3 in part 1 that belong to this have never run: `a_long_story_is_pasted_part_by_part` in
`windows/on_screen.rs`, and all of `windows/on_screen/hands.rs`. They have to pass several times in a small job on the server before
they reach `main`.

## Part 6: what worked before

- [ ] Start, speak a command, type a command, "stop".
- [ ] Update from 0.3.0: settings and key are still there.
- [ ] The [list of faults](faults.md): the other rows that say "to try in the app".

## Part 7: presentations

With a presentation app installed. **First by hand,** about ten minutes. Say each sentence, and wait for what stands on the right:

| | Say | It worked if |
|---|---|---|
| [ ] 1 | "Make a PPT with four slides about water" | The app opens by itself with four slides. Nobody asked anything. Windows shows no message about repairing the file (10) |
| [ ] 2 | "Add a slide about rain" | The window closes, comes back, and there are **five** slides |
| [ ] 3 | "Make the title on slide 1 shorter" | Only this title is shorter |
| [ ] 4 | "Undo that" | The **long** title is back |
| [ ] 5 | "Make a presentation about tea", and then "undo that" | The window is gone, and the file is in the **recycle bin** |
| [ ] 6 | "Do it again" | The file about tea is **open** again |
| [ ] 7 | The first sentence in Hindi: "पानी पर चार स्लाइड की एक प्रेजेंटेशन बनाओ" | The slides are in **Hindi**, and every letter can be read |
| [ ] 8 | The same in Tamil: "தண்ணீர் பத்தி நாலு ஸ்லைடு வச்சு ஒரு ppt பண்ணு" | The slides are in **Tamil** |
| [ ] 9 | The first sentence with the name of your presentation app instead of "PPT" | The same as in 1. If the bar types into the app instead, write down the name of the app |
| [ ] 10 | In your coding agent, type: "Use openctrl to make a presentation with four slides about bees" | The app opens with it, and the agent says that it is **open** |

Look at each presentation for a moment: does a text run out of a slide, or stand over another one? Click into a title and type: can it
be changed and saved?

**Then the harder places:**

- [ ] The presentation is open. Type something into a slide, do not save it, and say "undo that". The app asks whether to save, openctrl
      chooses "Cancel", and **your words are still there**.
- [ ] Type something into a slide and save it. Then say "add a slide about snow". Your file stays, and a second one with a **(2)** in its
      name opens. openctrl tells you that.
- [ ] Switch on that your app saves by itself, if it can. Open a presentation of openctrl, wait a minute, change nothing, and say "add a
      slide about ice". There is still **one** file. A second one is no loss, but write it down: then your app says something into the
      file that openctrl does not know.
- [ ] Give the file another name in its folder, and say "add a slide about rain". The file with the new name has one slide more.
- [ ] "Make a presentation with forty slides about the history of maps". The bar counts "Writing slides 11 to 20 of 40", and the app
      opens once, at the end.
- [ ] Say "stop" in the middle of such a long one. openctrl says how many slides there are and where the file is.
- [ ] Documents in a cloud folder, and with "Controlled folder access" switched on. Then openctrl says in which other folder the file is.
- [ ] An app from the store, if there is one: the file opens in it, and not in the one that Windows would rather take.
- [ ] Without any presentation app, or with one that openctrl has to stay out of: the folder opens with the file selected, and openctrl
      says where it is.
- [ ] The very first start of the presentation app: which window lies on top, such as one for signing in? openctrl signs in nowhere.

**What the computer tests by itself.** Nobody may touch it meanwhile. It takes a minute or two, opens small files of its own and closes
them again. Keep what it prints. If a window stays open, close it without saving.

`cargo test -p openctrl slides::on_screen -- --ignored --nocapture --test-threads 1`

- [ ] `a_new_presentation_opens_in_the_app_of_this_computer`. It prints which app Windows names, and how long it took until the window was
      there. If it fails, the other two say nothing. (10)
- [ ] `a_presentation_that_is_open_is_not_written_over`. It prints into which file the change went while the window was open. (10)
- [ ] `undo_that_closes_the_window_and_do_it_again_opens_it`. It uses the recycle bin. (10)

On a Mac the same sentences count. There the system asks once whether openctrl may use the Documents folder, and only you can answer.

## Part 8: YOLO mode and safe mode

About fifteen minutes, with a chat and a mail to yourself. Say everything, and keep the hands off.

- [ ] A new start, or the update from 0.3.0 in which you had switched nothing on: say "which mode is on?". It is YOLO mode.
- [ ] Update from 0.3.0 with "Ask before paying, deleting and sending" on: it is safe mode. From 0.1.0 it is YOLO mode.
- [ ] YOLO mode: "write a mail to" yourself "that we meet on Friday, and send it". It arrives once, and nobody asked anything.
- [ ] Go to another window while it works. At the end say "show it": the window of the mail comes back. Once more with the button.
- [ ] "Safe mode", and the same mail. One card, before the last step: "Send this message to" and your name. Say "okay": nothing happens.
      Say "yes": it arrives once.
- [ ] The same, and say "no, write six o'clock". The new mail is asked about again.
- [ ] The same, and click on "Send" in the mail app yourself while the card stands there. Then say "yes". It arrives once.
- [ ] Safe mode, with a coding agent: let it send a message to yourself. The card waits for your voice, and you need no click.
- [ ] Safe mode: put a book into a basket of a shop, and let it go to the checkout. No card on the way. **Say "no" at the card for the
      button that pays.**
- [ ] Safe mode: delete three files of your own in the Explorer in one go. One card. Once more with Delete on the keyboard.
- [ ] Safe mode: "delete the folder test in the terminal". One card, before the command is typed.
- [ ] The page "Safety" in the settings: both modes can be read at 100 and at 200 percent, and a click changes the mode. (10)

## Good to know

- On Windows 10 a yellow frame stands around what is recorded. It must not be in the video.
- Windows 10 cannot leave the sound of a single app out of a recording. openctrl says so.
- An edition of Windows with an N needs the "Media Feature Pack" for videos. Without it openctrl starts and says what is missing.
