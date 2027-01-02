# Windows: what to test before 0.4.0

Pictures, videos and the access without questions for coding agents were written on a Mac. For Windows all of it compiles, and
nothing of it has run there. This page says what to try, the most important first. Until a row is ticked, it counts as "not tried
on Windows yet". How to set up the computer and what to write down for a fault is on [the first page](README.md).

Test on Windows 11. If there is a Windows 10 computer, do the five things below, part 1 and the rows with "(10)" there, too. What
one can say stands in the guide: [Pictures](../../guide/pictures.md) and [Videos](../../guide/videos.md).

## First: five things by hand

Do these before anything else, each on Windows 11 **and** on Windows 10. Half an hour for one computer. Use a build of this version,
see [Setting up](README.md#setting-up), your microphone, and your own things: an empty document, and a chat with yourself. If one of
them fails, stop there, write down what you saw, and tell it. Something hidden that can be seen, or a message that goes out, is the
worst that can happen.

**1. Nothing hidden gets into a video.** Most important of all.

1. Settings, "Safety", "Apps openctrl stays out of", "Change", and type `Calculator`. Open the calculator and type 777777.
2. Say "record the screen". When the sign has counted down, move the calculator around, put another window half over it, minimize
   it, and bring it back with Alt and Tab.
3. Say "stop", and then "open it". Look at all of it.

**It works if** you never see the number, not even for a moment and not in the small pictures of Alt and Tab: a black area is in its
place, or the window is missing. openctrl's own bar and sign are not in the video either.

- [ ] Windows 11
- [ ] Windows 10

**2. Enter in the dark screen sends nothing.**

1. Write half a message into the chat with yourself. Do **not** press Enter.
2. Hold the key for speech, and say "take a picture of an area". Touch neither the mouse nor the keyboard after that.
3. When the screen is darker, press Enter once. Then press Escape.

**It works if** the dark screen says "Nothing is chosen yet.", and the half message still stands in the chat, not sent. After Escape
you can go on writing there.

- [ ] Windows 11
- [ ] Windows 10

**3. Your voice and the picture become a video that plays.**

1. Say "record this window with my voice". Count aloud to 20, and turn a page or scroll at each five.
2. Say "stop", then "open it", then "save it".
3. Say "show it in the folder" and open the file with the player of Windows.

**It works if** the bar says "Video kept, 0:20" or nearly that, and later "Saved as" with a name. In the player you hear the
numbers, the page turns at the right ones, and "stop" is not to be heard.

- [ ] Windows 11
- [ ] Windows 10

**4. Your hand at the mouse pauses nothing.**

1. Open an empty document and say "write a very long story about a lighthouse in here".
2. While it writes, move the mouse in circles for ten seconds. Then click into the chat with yourself, and let go of the mouse.

**It works if** the bar never says "Your turn" or "Resume". After the click it says "Waiting until you are done there", the document
comes back by itself, and the story goes on. Nothing of it stands in the chat, and no part is missing or there twice.

- [ ] Windows 11
- [ ] Windows 10

**5. What you hide in a picture is gone, and the picture goes where you want it.**

1. Say "take a picture of this window" in front of any window with words in it. The editor opens.
2. Say "hide" and a word that stands in the picture, such as "hide Save". Then say "save it".
3. Click into the chat with yourself, go back to the editor, and say "insert it".

**It works if** the bar says "Hidden", then "Saved as" with a name. In the saved file, opened in another app, a black box is where
the word was. After "insert it" the picture stands once in the field of the chat, and is **not** sent.

- [ ] Windows 11
- [ ] Windows 10

After these five come the rest, in the order of this page.

## Part 1: what the computer tests by itself

About an hour, mostly waiting. Quit the installed openctrl first. In "Git Bash", in the folder `openctrl`:

| | Command | What it does | Leave the computer alone? |
|---|---|---|---|
| [ ] 1 | `bash scripts/check.sh` | All tests that need no screen | No |
| [ ] 2 | `cargo test -p openctrl-desktop film::windows -- --ignored --nocapture --test-threads 1` | Records windows, sound, pointer and camera | Yes |
| [ ] 3 | `cargo test -p openctrl-desktop windows:: -- --ignored --test-threads 1 --show-output` | Reads, presses and types on the real screen, and repeats number 2 | Yes |
| [ ] 4 | `cargo test -p openctrl-ui by_hand -- --ignored --nocapture` | Shows the sign of a recording. Drag it with the mouse, and then press Stop on it | You work it yourself |

The camera goes on for some seconds, a quiet tone plays, and one test of number 2 waits until somebody locks the computer.

In number 1, look above all at three tests of openctrl's own windows. They exist only for Windows and have never run anywhere:
`what_others_may_not_see_stays_hidden_from_them_after_a_recording`, `it_goes_along_with_the_mouse_and_takes_no_keyboard` and
`it_stays_under_the_mouse_on_a_display_with_another_scale`.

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

From start to end, this was tried with made-up pictures and sound only, also on a Mac. So begin with a short video, and go on until
it is saved.

- [ ] "Record this window with my voice", speak for 20 seconds, "stop". Picture and voice go together.
- [ ] "Record the whole screen with the sound of the computer". Plug in headphones in the middle. Leave a silent part in it.
- [ ] Hide an app and open, move and close it while you record. Switch windows with Alt and Tab, change the virtual desktop, and
      rest the mouse on the task bar, so that the small pictures appear. **It is never to be seen.** (10)
- [ ] The same with the page of a hidden website in a browser.
- [ ] With the camera: pull it out in the middle. The rest goes on, and openctrl says so.
- [ ] "Pause", "go on", "remember this place", "stop". These words are not in the finished video.
- [ ] While something is hidden, look through your usual apps for a window that gets a black cover without a reason.
- [ ] The colors of the camera are right, and the picture does not stand on its head. In the corner of the video you are seen as in
  a mirror: that is meant.
- [ ] Lock the computer while it records, let it sleep, and unplug the recorded display. Each time the video opens and goes up to
      that moment.
- [ ] Let openctrl write a long text in an editor, and say "record the screen" meanwhile. The writing goes on, and the video shows it.
- [ ] Put an app in front that runs as administrator, and begin a recording from the icon of openctrl. If the sign names Esc, Esc twice
      ends it. Otherwise the button and "stop recording" do.
- [ ] "Record the screen", without your voice. Close the bar, begin a call with yourself, and say "openctrl, stop recording".
- [ ] Only with Sarvam: begin a recording without your voice, switch off the Wi-Fi, and say "stop" twice. The recording ends, and the
      bar says that it cannot reach Sarvam.
- [ ] "Stop recording and save it", in one sentence. And after another one: "cut it", "cut off the first second".
- [ ] "Cut out from 0:05 to 0:10", "bring it back", "hide the top right corner", "undo".
- [ ] "Save it", "save it as a GIF". Play both in another app and send the MP4 to a phone.
- [ ] One hour with voice. Clap at the beginning and at the end: picture and sound still go together.
- [ ] Drag the sign and the bar while you record, also to a display with another scale. They stay under the mouse, and the app in
      front keeps the keyboard. (10)
- [ ] Switch on that others cannot see openctrl, record something and end it. Then share the screen in a call with yourself: the bar
      is still not to be seen there. (10)
- [ ] In the timeline, turn the wheel, and tilt it if yours can do that: the first goes closer and back, the second goes along it.
      Then "zoom in", "zoom out" and "choose nothing".
- [ ] "Copy it", and paste the video into a mail and into a chat with yourself. Change the video and paste again: the old one is not
      pasted any more.

## Part 4: coding agents

- [ ] With "Ask before paying, deleting and sending" off, an agent works in an app, and openctrl asks nothing.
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
- [ ] Record the screen and let openctrl work on something meanwhile. Esc twice ends both. Once more with "stop recording": only
      the recording ends. Once more, and close the recorded window while the task runs: the sign says why it is over until the bar
      does. "Save it" works before that, and the answer of the task stays long enough to read it.
- [ ] Say "insert it" for a video of some minutes in a chat with yourself, and go on in another window while the file is made. The
      chat comes back once your hands rest, and the video stands there once. Once more, and open another chat there meanwhile: no
      video goes into it, and openctrl says so.
- [ ] While a task works in an app, open a picture in the editor and write a text on it without a pause. Every letter stays in the
      editor, and the task goes on afterwards. The same with the arrow keys in the window for cutting.

The tests of number 3 in part 1 that belong to this have never run: `a_long_story_is_pasted_part_by_part` in
`windows/on_screen.rs`, and all of `windows/on_screen/hands.rs`. They have to pass several times in a small job on the server before
they reach `main`.

## Part 6: what worked before

- [ ] Start, speak a command, type a command, "stop".
- [ ] Update from 0.3.0: settings and key are still there.
- [ ] The [list of faults](faults.md): the other rows that say "to try in the app".

## Good to know

- On Windows 10 a yellow frame stands around what is recorded. It must not be in the video.
- Windows 10 cannot leave the sound of a single app out of a recording. openctrl says so.
- An edition of Windows with an N needs the "Media Feature Pack" for videos. Without it openctrl starts and says what is missing.
