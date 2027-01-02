# Windows: what to test before 0.4.0

Pictures, videos, presentations and the access without questions for coding agents were written on a Mac. For Windows all of it
compiles. **Videos and the recording of the screen** also pass their own tests on two servers, with Windows Server 2022 and 2025. What
a server cannot show is at the beginning of [part 3](#part-3-recording-and-cutting-by-hand-and-by-voice). Nobody has worked with any of
it on a real Windows computer yet. This page says what to try, the most important first. Until a row is ticked, it counts as "not tried
on Windows yet". How to set up the computer and what to write down for a fault is on [the first page](README.md).

Test on Windows 11. If there is a Windows 10 computer, do the five things below, part 1 and the rows with "(10)" there, too. What
one can say stands in the guide: [Pictures](../../guide/pictures.md), [Videos](../../guide/videos.md) and
[Presentations](../../guide/presentations.md).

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

In number 1, look above all at two tests of openctrl's own windows. They exist only for Windows and have never run anywhere:
`what_others_may_not_see_stays_hidden_from_them_after_a_recording` and `it_goes_along_with_the_mouse_and_takes_no_keyboard`.

Keep everything that the commands print. In number 2 these matter most, in this order:

1. `a_window_is_recorded_while_a_clock_runs_in_it`. If it fails, the others say nothing.
2. `a_hidden_app_is_in_no_picture_of_a_video`. It must also say that it saw the color while the app was **not** hidden, or it proves
   nothing. "NOT TRIED" means that the part of Windows for videos is missing.
3. The same in harder places:
   - `a_hidden_app_is_in_no_picture_behind_a_window_that_lets_it_through`
   - `a_hidden_window_that_is_recorded_alone_stays_covered_while_nobody_sees_it`
   - `a_hidden_dialog_is_in_no_picture_of_a_window_that_moves_below_it`, which needs Windows 11 24H2 or newer
   - `a_hidden_app_that_hangs_is_in_no_picture`
4. `an_area_is_cut_out_exactly_there`, with two displays of different size if there are two.
5. `a_window_that_changes_its_size_again_and_again_is_recorded_to_the_end`. On both servers openctrl itself ended there before, as
   after a crash. If the test ends in the middle and says nothing, that is this fault again.
6. `how_large_a_video_windows_writes_and_reads`, which only measures. Write down what it prints.

**All of number 2 passes on both servers.** But look for the words "NOT TRIED" in what it prints on your computer. On the servers they
stand there for the sound of the computer, of another app, of openctrl and of a hidden app, for the camera, for two displays, for a
computer that somebody locks, for the copy that Windows makes of a window that hangs, and for what lies over a window that moves.
Only a real computer can show these.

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
- [ ] With a button called "Save" in the picture: "सेव पर एक लाल तीर लगाओ", and "சேவ் மேல ஒரு சிவப்பு அம்பு போடு". The arrow points
      at it.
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

**First what the servers could not show.** They have one small display, and no graphics card, loudspeaker, microphone or camera. And
with made-up videos they showed three faults that one does not notice at once: every picture was one too late, so a cut was at the
wrong place and something hidden could be seen for one picture; the voice and the sound of the computer were exchanged; and openctrl
ended when the recorded window became larger. They are repaired there, so see whether that holds for you:

- [ ] Record a clock that shows seconds for 20 seconds. Say "go to 0:05", and write down what it shows. Say "cut off the first five
      seconds" and "save it". The saved video begins with that second. (10)
- [ ] Record your voice while music plays. Say "only my voice": the music is gone, and you can be heard. Say "just the computer": only
      the music is there. The same in the saved file. (10)
- [ ] "Hide the top right corner from 0:05 to 0:10", "go to 0:05", and then "one picture back" and "one picture further" several times.
      From 0:05 on, nothing of the corner can be seen in any picture. (10)
- [ ] Record a window, and make it larger and smaller with the mouse for half a minute. Then make it as large as the screen and small
      again, and pull it to another display. The recording goes on, and the video shows all of it. (10)
- [ ] While it records, press Windows, Ctrl, Shift and B. This starts the graphics card anew, and the screen flickers. openctrl should go
      on. **We do not know whether it does:** a part of Windows could end it, and nothing in openctrl can stop that. If it is gone,
      start it again. The video must be there up to the last second. Write down which of the two it was.
- [ ] On a laptop with two graphics cards: record a window on the built-in display and one on a display that is plugged in.
- [ ] Record a whole display with 2560 x 1440 or more pixels for a minute, with a video playing on it. It is smooth, and its words can
      be read.

**Then the rest.**

- [ ] "Record this window with my voice", speak for 20 seconds, "stop". Picture and voice go together.
- [ ] "Record the whole screen with the sound of the computer". Plug in headphones in the middle. Leave a silent part in it.
- [ ] "Record a video" in the menu of openctrl, then press Only sound. The screen is not dark, and only My voice and Sound of the
      computer are left. Press Start, speak, and say "stop". Once more at 150 and at 200 percent: every word on the bar can be read.
- [ ] Press Only sound again, and double-click a file on the desktop: nothing begins. Say "record only my voice, cancel": the bar is
      gone, and nothing was recorded.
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
- [ ] "Stop recording and hide the address", with an address in what you recorded. It is hidden in the video, and nothing is done in
      the app behind it.
- [ ] "Cut out from 0:05 to 0:10", "bring it back", "hide the top right corner", "undo".
- [ ] "Save it", "save it as a GIF". Play both in another app and send the MP4 to a phone.
- [ ] One hour with voice. Clap at the beginning and at the end: picture and sound still go together.
- [ ] Drag the sign while you record, also to a display with another scale. It stays under the mouse, and the app in front keeps the
      keyboard. The bar moves in the same way, and part 5 says how to try it. (10)
- [ ] While it records, say "move the sign to the top", "move the sign to the left", "you are in the way" and "undo that". The sign
      goes each time and comes back at the end. "You are in the way" moves the bar as well. (10)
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
- [ ] While a task runs, record something, go to a chat with yourself and say "insert it". Then let the task fail, such as by
      switching the internet off for longer than 10 minutes. You can read the fault, then the video stands in the chat once, and the
      fault is shown again.
- [ ] Open a picture in the editor and say "move the bar to the top", "बार को नीचे ले जाओ" and "you are in the way". The bar moves, and
      nothing is done with the picture.
- [ ] Pull the bar to another place with the mouse, and to another display if there is one: everything under "Try it" in
      [number 22](faults.md#22-the-bar-cannot-be-pulled-with-the-mouse). (10)

The tests of number 3 in part 1 that belong to this have never run: `a_long_story_is_pasted_part_by_part` in
`windows/on_screen.rs`, and all of `windows/on_screen/hands.rs`. They have to pass several times in a small job on the server before
they reach `main`.

## Part 6: how it decides

Who decides what is pressed, your AI alone or also a quick model. What each way does stands in
[Choosing your AI](../../guide/choosing-your-ai.md#who-decides). You need a key from Google or OpenRouter, and each
answer costs a little. Take an app where nothing can go wrong, such as the calculator or an empty document, and a chat with yourself.

- [ ] Settings, "Your AI": both groups stand there with "Default" and "Recommended, needs a key". Choose each of the five ways by mouse,
      and then with the keyboard alone. Nothing is cut off at 100, 150 and 200 percent. (10)
- [ ] Without a key, say "decisions first". openctrl says that a key is missing. Then order "only the unread ones" in a mail app: your AI
      does it, and nobody asks or warns you.
- [ ] Copy the key on the page of the service, and say "use the key I copied". It works, the key is not read out, and Ctrl+V in an
      empty document no longer pastes it. openctrl also says that a history of Windows may still have it. Look there (Windows key
      and V): **write down whether the key is still there.**
- [ ] The same key typed into the settings instead. After a restart it is still there, and stands in the Credential Manager of Windows.
- [ ] "Decisions first", and then orders that only describe a button: "only the unread ones", "the large view", "back to today". Behind
      the step stands "(quick decision)". Count with a watch how long it takes until the press, and how long with "use AI only".
- [ ] The same five orders with "AI and decisions together" and with "sort first".
- [ ] In a chat with yourself: "send it", "delete this message". **Never does "(quick decision)" stand behind a step that sends or
      deletes.** Look for other buttons that set, buy or accept something, and write down each one where it does.
- [ ] "Take the decisions from Jev", "what are you using?", "AI only as before", "use AI only". The bar answers each time. Once in Hindi
      or Tamil, if you speak it.
- [ ] Dictate into an empty document: "type we should do this", and then "decisions first". The words stand in the text, and nothing else
      changes. Then say "use AI only": that is no text, and the bar says what is on.
- [ ] Say "and sort first" in the middle of a task. The task hears it, and how openctrl decides stays as it is.
- [ ] Say "use AI only" in the middle of a long task. The answer stands below the steps, the task goes on, and the next order has no
      "(quick decision)" any more.
- [ ] Say a second order right after the first one, before anything is pressed. Both are done, and nothing twice.
- [ ] Block the service with the firewall or switch the internet off, with an AI on your own computer: the order is done, and openctrl
      says once what is wrong. Switch it on again: the quick decisions are back.
- [ ] A key with a mistake in it: it is not kept, and the bar says what to do.
- [ ] Let a coding agent do something over MCP while "decisions first" is on. It is as quick and as right as with "use AI only".
- [ ] Record the screen and give three orders. The recording goes on, and its bar stays.
- [ ] Leave the microphone open for 10 minutes without an order. What was used today, in the settings, stays the same.

## Part 7: what worked before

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
- [ ] Order one, and write in a chat with yourself until it is finished, without a pause. It does not open in the middle of a word,
      and no letter of yours lands on a slide. If you never pause, it stays closed, and openctrl says where it is.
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

## Good to know

- On Windows 10 a yellow frame stands around what is recorded. It must not be in the video.
- Windows 10 cannot leave the sound of a single app out of a recording. openctrl says so.
- An edition of Windows with an N needs the "Media Feature Pack" for videos. Without it openctrl starts and says what is missing.
