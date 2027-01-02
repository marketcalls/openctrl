# Pictures and videos: take, edit, find again

Date: 2027-01-01. Status: steps 2 to 7 are built for 0.4.0 and tested with made-up pictures and sound. On one Mac, tests have recorded
the real screen and the sound of the computer, and have cut and saved that. On Windows, recording, cutting and saving videos pass their
tests on two servers. Nothing was tried with a real microphone or camera yet. What is missing stands in [Still open](#still-open). The
owner asked for the complete set, with videos and their sound in the same version, and builds it on a Mac. Every tool, its settings
and the screens stand in [the design](../design/pictures-and-videos.md).

**Goal:** a person takes a picture or a video of the screen, changes it and uses it, without leaving openctrl. All of it works by
voice alone, and all of it works with the mouse, too.

"Take a picture of this window. Put a red arrow on Save. Write 'click here' next to it. Hide the mail address. Copy it."

## How it works

1. **An editor of its own.** After "take a picture", it opens in a window of openctrl. Buttons are there for everybody who likes
   them, and each of them can also be said.
2. **openctrl knows what is in the picture.** At the moment of the picture it also reads the controls of the window and where they
   are. So "on Save" is found exactly, without an AI and without guessing. In a file that somebody opens, it reads the words in
   the picture instead.
3. **Two of them? Numbers.** If "Save" is there twice, both get a number, and the person says one. Nothing is drawn on a guess.
4. **For a place without a name** there are "top left", "a little higher", "bigger", and the grid that openctrl has already.
5. **Everything stays changeable.** An arrow stays an arrow: "make it blue", "move it to Cancel", "delete the second one". The
   picture as it was taken is kept, and "back to the original" always works.
6. **Simple commands need no AI.** Only what has to be thought about goes to one, such as "explain this picture with three steps".

## What it can do

| Part | By voice and with the mouse |
|---|---|
| Take a picture | whole screen, one window, an area, a control by its name, a long page that scrolls, after some seconds, with or without the pointer |
| Take the words | the text of a picture or an area, into the clipboard |
| Draw | arrow, line, pen, box, circle and other shapes, text, speech bubble, numbered steps, highlighter, symbols |
| Hide | black out, blur, coarse squares, replace words by gray bars |
| Point out | spotlight, magnifier |
| Cut | crop, cut out a strip in the middle, trim empty edges, select an area or one color, eraser, fill |
| Arrange | move, size, turn, mirror, front and back, group, line up |
| The whole picture | size, canvas and its color, several pictures in one, border, shadow, torn edge, slant, page curl, background, color and light, another color, filters, watermark, date and name of the app |
| Styles | any color, also one from the picture, width, font, shadow and where it falls, and how much shows through; own styles with a name, "use my red style" |
| Use it | copy, save as PNG, JPEG or PDF, print, put into the app in front |
| Take a video | whole screen, one window or an area; microphone, sound of the computer, camera in a corner, pointer; pause and go on |
| Edit a video | play, cut off start and end, cut out a part, how loud the voice and the computer are, one frame as a picture, save as MP4 or as a moving GIF |
| Find again | the last ones, by day, by app, by own words, and by the words that are in the picture: "the picture with the invoice" |
| Presets | a way of taking pictures with a name, such as "my report picture", also with a shortcut |

**Left out on purpose:** uploads with a sign-in of their own, because openctrl already works the apps and pages of such services
like a person would. Also connecting a phone.

## Safety

- **Hidden means gone.** What is blacked out is not in the saved or copied picture any more. Blurred text can sometimes be
  read again, so "hide" blacks out. Who asks for blur gets it, and openctrl says this once.
- **Only the finished picture leaves the editor.** The original and the list of controls stay on the computer. Before a picture
  goes to another person, the person sees it, and the rules for sending hold as everywhere.
- **No recording without a sign.** A recording starts only on the person's own word, shows all the time that it runs, and ends with
  "stop", with Esc twice, and at a limit for time and for free disk space. What was recorded until then is kept.
- **Password managers and hidden apps are left out** of pictures and videos, as today.
- **An AI gets pictures only as today:** masked, and only for the request at hand. It gets no video.
- **Deleting can be undone.** It happens at once, and what is deleted goes to the trash of the system.
- Changing a picture in the editor asks nothing, because it can be undone.

## How it is built

- **A new crate without any system in it** holds the picture, its parts, each change and undo, and draws the finished picture. The
  same code draws for the screen and for the file, or a saved arrow would sit somewhere else than the one that was seen.
- **The core** understands the commands and keeps the rules. **The desktop crates** take pictures and videos with the means of each
  system. **The UI** shows the editor in GPUI.
- **One way for everything.** A click, a sentence and an AI all end up as the same orders, which stand in
  `crates/openctrl-core/src/editor/`. The crate `openctrl-picture` carries them out. So nothing works only with the mouse or only by
  voice, and a test needs neither a window nor a microphone.
- **Videos use what the system brings** for writing and reading MP4. So no video code has to be shipped.
- **What is there already:** pictures of a window and of the screen in `mac/picture.rs` and `windows/picture.rs`, the words in a
  picture in `text.rs`, files in `screenshot.rs`, the microphone in `microphone`, the sound of one app in `playing`, all in
  `crates/openctrl-desktop`. `tiny-skia`, `cosmic-text`, `image`, `png` and `gif` are in `Cargo.lock` through other crates.
- Linux follows with its own stage, like everything else.

## Order of work

Each step has its own acceptance tests, which the owner sees first, and each is useful by itself.

1. **Two trials before anything else,** because the rest hangs on them: does one way of drawing serve screen and file, with sharp
   text, and does a video with its sound play smoothly in a window of GPUI? Both on both systems, with numbers.
2. **The editor with the daily tools:** arrow, box, text, steps, marker, hide, crop, undo, copy, save.
3. **Taking pictures:** area, control by name, delay, pointer, long page, words of a picture, presets.
4. **All other tools,** styles and the changes of the whole picture.
5. **Finding pictures again.**
6. **Recording** with my voice, the sound of the computer, the camera and the pointer.
7. **Editing videos and their sound.**
8. **Three faults in other apps,** found while this was explored. They can be repaired at any time:
   - Done: "Open" found an app only by its exact name in the start menu, not if a year stands in the middle of it.
   - A slow window is read only in part. One with 88 controls showed 4 to 20 of them within the limit of one second.
   - A button without a name stays without one, although a text inside it says what it is. openctrl does take the text inside a button
     as its name, so in that window something else was wrong. Perhaps the text was not read in time either.

   The last two were seen on the Windows computer. Their cause has to be measured there, before anything is changed.

## Built on a Mac, and right on Windows

The lessons of 0.3.0 stand in [Windows from a Mac](../developers/building-and-testing.md#windows-from-a-mac). For this plan they mean:

- **Most of it goes into the crate without a system:** the marks, the commands, undo, drawing, the timeline, the names of files. The
  tests for it run on all three systems with every push, so a mistake shows the same day.
- **Each step brings its Windows part along.** Whoever leaves Windows for the end finds all differences below at once. Until
  `check-windows` is green, a row is called "not tried on Windows yet".
- **Green is not enough here.** The computer of the checks has Windows 10's windows and no person in front of it. So each step is also
  tried by hand on a real Windows 11, above all recording, sound, camera and playing.
- **A new test for the screen first runs several times in a small job,** for about 200 credits. A push to `main` costs about 1,400,
  so each holds a finished step.

**How we know it:** *here* means that it is in our code or was measured by us. *Manual* means that the maker of the system says so.
*Reports* means that other people describe it. *To try* means that nobody has looked yet, so do not build on it before the trial.

### What is different on Windows

| About | What is different | So | How we know |
|---|---|---|---|
| Size of a point | 1.25 and 1.5 pixels are common, and two displays can differ. A Mac has 1 or 2 | Keep places in pixels of the picture, and round only when drawing. Test with 1, 1.25, 1.5 and 2 | Here |
| Several displays | A display on the left or above has negative places. Windows gives one picture of all displays, a Mac one for each | The area to choose goes across displays on both | Here |
| Picture of a window | `PrintWindow` gives one picture and waits up to 1.5 s for a slow app | Good for pictures. A video needs `Windows.Graphics.Capture` | Here, and manual |
| A yellow frame | Before build 20348, so on every Windows 10, the system draws one around what is recorded, and no app can switch it off | Say so in the guide. Look whether it gets into the video | [Manual](https://learn.microsoft.com/en-us/uwp/api/windows.graphics.capture.graphicscapturesession.isborderrequired) |
| openctrl's own windows | They can be left out since Windows 10 version 2004. Before, a black area stays | The sign of the recording uses what `Hidden` in `picture.rs` does | Here, and [manual](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowdisplayaffinity) |
| MP4 | The part for it, Media Foundation, is missing on the N editions until the person installs a package | Load it only when a video is wanted, or openctrl may not even start there. Say in words what is missing | [Manual](https://support.microsoft.com/en-us/topic/78cfeea5-c7d9-4aa8-b38f-ee4df1392009), the start is to try |
| Size of a video | By its manual Windows reads at most 4096 x 2304, and 3840 x 2160 with 30 pictures a second. A Mac takes an upright screen, too | On Windows a larger or a higher screen is recorded smaller, so 1440 x 2560 becomes 1296 x 2304. An ignored test says what a computer really takes | [Manual](https://learn.microsoft.com/en-us/windows/win32/medfound/h-264-video-decoder). Both servers also write and read upright ones, up to 2304 x 4096. More is to try |
| Order of the pictures | By its manual the encoder does not look at later pictures by itself. In truth every second one waits for the next, and all times are one picture too late | Tell it not to, and ask whether it has heard that. Otherwise take the simple profile, which has no such pictures. A picture out of order ends the file with an error | Here |
| Several sounds in one MP4 | Windows lists the tracks in an order of its own, the last one first, and the manual promises none. It names them only by counting | Each track says something in the file that no other one says. It is looked for there, and never by its place in the list | Here |
| A recorded window that becomes larger | One more picture of the old size comes after Windows was told the new one. Whoever copies more than it has loses the graphics card, and then a thread of Windows ends the whole app | Ask each picture for its own size before copying. Close the old way to the screen before a new one is opened | Here, and [manual](https://learn.microsoft.com/en-us/windows/win32/api/d3d11/nf-d3d11-id3d11devicecontext-copysubresourceregion) |
| MP4 on the computer of the checks | A Windows server normally comes without that part | Ask it with `Get-WindowsFeature Server-Media-Foundation`. If it is missing, the job installs it first. Look whether that needs a new start | [Manual](https://learn.microsoft.com/en-us/windows-server/administration/server-core/server-core-roles-and-services) |
| Sound of the computer | While nothing plays, nothing arrives, not even silence | Fill the gap by the clock, or the sound runs ahead of the picture. A test records a silent part in the middle | Reports, and here for one app |
| Sound of one app | Promised only from Windows 11 on | On Windows 10 offer the sound of the whole computer, and say why | Here |
| Words in a picture | Only in languages that are installed, and there may be none | The library says that it cannot search in pictures, instead of finding nothing | Here |
| Clipboard | Apps take different formats of a picture, and some lose what is see-through | Put PNG and a bitmap there, and try mail, a text program and a chat app | To try |
| Names of files | `: ? * < > \| " / \` are forbidden, and so are a few names and a dot at the end | One function for both systems makes the name out of spoken words | Manual |
| A file that is open elsewhere | It cannot be replaced, and a video that somebody still writes cannot be read | Write a new file beside it, then change places. If that fails, keep the new one and say so. Finishing a video waits until its file is closed | Here for reading, the rest is to try |
| Fonts | The font of a Mac is not there | Keep the name of the font and a second choice in the mark. Tests draw with a font that they bring along | To try |
| Colors | A Mac screen shows more colors than most others | Change to sRGB when the picture is taken, or the same red differs. Look at a Windows screen with HDR, too | To try |
| Camera and microphone | One switch in the settings of Windows, and no question appears | If nothing comes, name that switch in words | Here for the microphone |
| Microphone and camera on the computer of the checks | Probably none, and the sound service is off until the job starts it | Ask the computer first. Tests work with sound and pictures from a file | Here for the service |

### What the Mac needs

- **Two promises became wrong with the first recording,** and both are changed: in `scripts/bundle-macos.sh` that the voice is never
  kept, and in [core.md](../design/core.md) that the sound of an app is recorded only in memory. The page on
  [privacy](../guide/privacy.md#what-is-stored-on-your-computer) says what is kept, where, and for how long.
- **The camera** has its entry in `packaging/macos/entitlements.plist` and its reason in `Info.plist`. Without them, macOS refuses
  without asking. Whether the question comes up in a signed app is to try.
- **macOS 14 is the oldest that openctrl supports.** The system's own recording to a file and the microphone in the stream of the
  screen [came with macOS 15](https://developer.apple.com/videos/play/wwdc2024/10088/). So openctrl writes the file itself on both,
  and takes the voice from its own microphone.
- **Two sounds stay two tracks** until the video is saved. They have different formats, and both their times begin at the same moment.

### Sound on both systems

What openctrl records today is made for understanding speech: one channel with 16,000 samples a second. A video needs 48,000, and
two channels for the computer. So it gets a way of its own beside the old one, and speech keeps working while a video is recorded.

## Decided

The owner said "start" on 2027-01-01. What nobody had decided by then follows the proposals, and each can still be changed:

| Question | Answer |
|---|---|
| Videos and their sound | Part of 0.4.0, not of a later version (the owner) |
| The look | [The eight screens](../design/pictures-and-videos.md) (the owner) |
| Cutting a part out of a video, and deleting a picture | At once and without a question, with Undo beside it. What is deleted goes to the trash of the system |
| "Take a screenshot" | Saves at once, as before. "Take a picture" opens the editor |
| "Send" in the editor | Puts the picture into the app that was used before, and sends nothing. Only "send it to Mara" sends |
| Where pictures go | Into the library and as a file into the folder for screenshots, because nobody should have to search |
| What the library holds | What openctrl took. Other files can be opened, for now only in the dialog that "open a file" shows |
| Marks on a video | Only "hide" in 0.4.0, arrows and words later |
| Recording sound without a picture | Yes, because the timeline and the recording are the same |
| The longest recording | One hour. openctrl says so ten minutes before |
| Spoken commands in a recording | openctrl cuts out its own at the end, and one word brings them back |
| Simple orders without an AI | English completely, the most common ones also in Hindi and Tamil. Everything else goes to the AI |

## Still open

Each row goes away in the commit that does it. What changes the look needs a drawing first, and the owner's yes.

| What | How it is today |
|---|---|
| Trying all of it | By voice and by hand, with a real microphone and camera, on a Mac and on Windows 10 and 11: [what to try](../audit/windows/tests-for-0.4.0.md) |
| The window for cutting | It has more in it than its drawing. The owner sees both side by side and decides which one changes |
| An area while a task runs | "Record the screen" and "record this window" begin beside a task, "record an area" does not: the darker screen would stand in the way of the task. openctrl says what to say instead |
| A hidden app in the Dock of a Mac | A window that is minimized shows a small picture of itself there, also one of an app that has to stay out. In a video of the whole screen one sees that small picture, and probably in a picture, too. To cover it, openctrl has to find out where it is in the Dock |
| A file for each picture | Decided was the library and a file in the folder for screenshots. Today, "take a picture" puts it only into the library, and "save it" makes the file. "Take a screenshot" does both. The owner decides whether that may stay |
| Hindi and Tamil | Nobody who speaks them has checked the words |
| Opening a file by its name | "Open a file" and adding a picture from a file show the dialog of the system, and openctrl does not look for a file by the name that somebody says. The dialog belongs to openctrl, and every look of it goes past its own windows. So nobody can choose a file there by voice, which breaks the rule that everything can be done without hands. It needs a list of files that fit what somebody says, such as "open the photo of the cabin from my downloads", and a drawing of that. The owner decides whether it comes before 0.4.0 |
| Saving as JPEG or PDF with the mouse | Only by voice. The button saves a PNG. It needs a place in the editor and in the menu of the library |
| Presets with the mouse | They are kept, renamed and forgotten by voice only. It needs a drawing |
| A shortcut for a preset | It has a name and no keys yet |
| The dark screen on Windows | No check tries it on a real screen, nor whether it gets the keyboard after a start by voice |
| Many own pictures | The editor reads all of them before the first order. With a few hundred large ones, the first order waits for that |
| A picture that could not be read | It stays so. openctrl says why, and does not try once more by itself |

## Done when

- [ ] Every row of the table works by voice alone, from the first word to the saved file, on macOS and on Windows.
- [ ] Every row also works with the mouse alone.
- [ ] Blacked out text is in no byte of the saved file. A test looks for it.
- [ ] A picture with 50 parts answers to a change at once. The limit is measured in step 1 and then written here.
- [ ] openctrl without an open editor needs no more memory than 0.3.0.
- [ ] An hour of video neither fills the memory nor loses sound and picture against each other, also with silent parts in it.
- [ ] Each step was tried by hand on a real Mac and on a real Windows 11, and `check-windows` is green.
- [ ] The guide, the list of commands and the README describe it, in the same commits.
