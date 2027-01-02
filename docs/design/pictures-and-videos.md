# Pictures and videos: the look, and everything it can do

Date: 2027-01-01. Status: built for 0.4.0, and tested with made-up pictures and sound. On one Mac, tests have recorded the real screen
and the sound of the computer. On Windows, recording, cutting and saving videos pass their tests on two servers. Nobody has tried it
with a real microphone or camera yet. The order of work, the safety, what differs on Windows and what is still missing stand in [the
plan](../plans/pictures-and-videos.md). How people use it: [Pictures](../guide/pictures.md) and [Videos](../guide/videos.md).

This page is the complete list. Whoever builds a part takes its settings from here, and its sizes, colors and words from the
owner's design file, page "Screens · Pictures and videos". The pictures below are for a first look and not for measuring.

## The eight screens

| | Screen | What it shows |
|---|---|---|
| 1 | [Editor](pictures-and-videos/1-editor.jpg) | Tools on the left, settings on the right, all marks in a numbered list, the last pictures below |
| 2 | [Every tool](pictures-and-videos/2-tools.jpg) | The 20 tools with their settings, and what to say for each |
| 3 | [The whole picture](pictures-and-videos/3-whole-picture.jpg) | 12 effects, and size, order and groups |
| 4 | [Several marks chosen, dark](pictures-and-videos/4-several-dark.jpg) | The bar for lining up, and the dark colors |
| 5 | [Video](pictures-and-videos/5-video.jpg) | The same window with a timeline, its sound and the camera |
| 6 | [Taking a picture](pictures-and-videos/6-taking.jpg) | The chosen area and the bar for taking |
| 7 | [While it records](pictures-and-videos/7-recording.jpg) | The sign before, during and after a recording |
| 8 | [Library](pictures-and-videos/8-library.jpg) | Finding by the words in a picture, by day, by app and by own words |

## Rules of the look

- **The name on a button is the word to say.** No tool has a second name that only the voice knows, and none is a bare symbol.
- **Every mark has a number** in the list "On this picture". "Move number 5 a little to the left" always works.
- **Pink belongs to the pointer** and to what it is about: the handles, the frame of an area, the part of a video that is cut out.
  A chosen tool is gray, so that pink keeps its meaning.
- **One filled button on a surface.** In the editor it is Save, and in the bar for taking it is "Take it" or "Start".
- **What was heard shows in the bar that openctrl has already,** with Undo beside it. The editor has no second place for messages.
- **Nothing counts before it can be seen.** An effect shows its result at once, and "back to the original" always works.

| Part of the window | Size in points |
|---|---|
| Window | 1440 x 900 in the design, with the desk taking what is left over |
| Bar at the top | 52 high |
| Tools | 148 wide, two columns of buttons with 64 x 54, symbols of 20, words of 12 |
| Settings | 292 wide, 18 free on each side |
| Last pictures | 124 high, each 104 x 58 |
| Bar for taking | 880 wide |
| Sign while it records | 560 x 54, with a red frame of 2 |

The colors for marks are red `#E0362C`, amber `#F0A30A`, green `#178A5A`, blue `#2563D9`, ink `#1F1126` and white. Everything else
uses the colors that `crates/openctrl-ui/src/theme.rs` has already.

## The tools

| Tool | Settings | For example |
|---|---|---|
| Move | Find things in the picture by itself, snap to edges and centers | "Move number 5 a little to the left" |
| Area | Box, circle, corners or freehand; what stays behind is empty or filled in; snap to what is there | "Choose the part with the form" |
| Same color | How alike, what stays behind, in the whole picture or only here | "Choose everything that is white" |
| Crop | Free, 1:1, 4:3, 16:9, or a width and a height | "Cut off everything below Book" |
| Cut out | Takes out a strip and closes the gap: six edges, each across or down, and the gap | "Take out the strip between the photo and the price" |
| My styles | Sets of own styles, add one, give it a name | "Use my red style" |
| Arrow | Color, start and end (plain, head, dot), line (full, dashes, dots), width, start size, end size, see-through, curved, shadow | "Put a red arrow on Book" |
| Line | Color, ends (round, flat, dot), line, width, see-through, curved, shadow | "Draw a line under the price" |
| Pen | Color, tip (round, square), width, see-through, smooth the line, shadow | "Underline the price by hand" |
| Marker | Color, see-through, follow the line of text | "Mark the two dates in yellow" |
| Shape | Box, circle, rounded box, triangle, star, hexagon, diamond; inside, edge, edge line, width, see-through, shadow | "Draw a circle around the cabin" |
| Symbol | Collections, own ones, size, see-through, shadow | "Put a green check next to the price" |
| Text | Color, edge and its width, font, bold, italic, underlined, left, center, right, size, line space, see-through, shadow | "Write Our cabin in white, a little bigger" |
| Bubble | 12 forms, inside, edge, words, where the lines stand, size, see-through, grows with the words, shadow | "Put a bubble on Book that says free until Friday" |
| Steps | 1 2 3, A B C or a b c, the next one, inside, number, form, size, see-through, shadow | "Number From, To, Your mail and Book" |
| Magnify | Circle or box, bigger by, edge and its width | "Show the window of the cabin bigger" |
| Hide | Black out, blur, squares, and how strong | "Hide the mail address" |
| Simplify | Bars for words, boxes for pictures, colors from the picture or one color, all at once | "Turn all words into gray bars" |
| Fill | Color, how alike, see-through | "Make the button blue" |
| Eraser | Width, see-through, soft edge | "Erase the sun" |

**For every tool:** any color, also one taken from the picture, lighter and stronger; and a shadow in nine directions with its
color, how soft it is and how far it falls.

## The whole picture

| Effect | Settings |
|---|---|
| Shadow | Soft, distance, dark |
| Border | Color, width |
| Edges | Torn, waves or fade; all around, top or bottom; size |
| Caption | Date and time, app or site, own words |
| Slant | Away to the left, right or top; how much |
| Page curl | Left or right corner, size |
| Light and color | Brightness, contrast, color, tone |
| Filter | Gray, old, pencil, sharp; strength |
| Replace a color | New color, how alike, only inside the chosen area |
| Spotlight | Circle or box, dark, bigger by |
| Watermark | Words or a picture, corner or middle, see-through |
| Background | Color, room, corners |

- **Size:** trim empty edges, size of the picture, size and color of the canvas, several pictures in one.
- **Turn:** right, left, by degrees, mirror left and right, mirror top and bottom.
- **Order:** to the front, one forward, one back, to the back.
- **Line up:** left, center, right, top, middle, bottom, same gaps.
- **Groups:** group, take apart, fix it to the picture. Also a grid and snapping, each on or off.

## Taking

| | Picture | Video |
|---|---|---|
| What | Area, window, whole screen, long page, words | Area, window, whole screen, only sound |
| Options | Pointer, wait some seconds, what happens then | My voice, sound of the computer, camera, pointer |
| Presets | With a name, such as "my report picture" | The same, such as "my lesson video" |

Only sound has no picture, so nothing on the screen is chosen, and the screen is not dark. My voice and the sound of the computer are
the only two switches then. They stay as they were, and if neither is on, both go on. It never records nothing: with both off,
"Start" says what to do. The camera and the pointer are as before as soon as there is a picture again. A double click on what lies
there only chooses it, because the person did not see yet what would be recorded.

What the person turns off stays off, as long as they do not choose only sound again: neither "undo" nor the second half of the same
sentence turns the microphone on. "Record only sound" begins before anybody sees the switches, so it means both, as without the bar,
except for one that was turned off there.

Whoever says "cancel" or "stop" in a sentence that would begin gets no picture and no recording, wherever that word stands.

The hands of the person stay free. They can move the mouse and open a menu while a picture counts down, and only "stop" ends that. If
they click into another window while a long page scrolls, or just before a picture goes into an app, nothing is done there: openctrl
waits until their hands rest, brings the right window back and goes on.

A recording counts down three seconds. Then the sign shows the length, how loud it is, what is recorded, Pause and Stop. "Wait"
pauses, "go on" goes on, and "stop" or Esc twice ends it. The sign is never in the video itself.

Nobody is heard or seen longer than they need to be. In a long countdown, microphone and camera go on twenty seconds before it
begins. After ten minutes in a pause they go off, and the computer may lock itself as usual; both are back when it goes on. After an
hour in one pause the recording ends and is kept, with a warning ten minutes before.

A picture waits until openctrl has looked where hidden windows were. If a browser answers slowly, the video moves less smoothly, but
it does not stand still. If no new picture gets in for four seconds, whatever the reason, the sign says so.
The pointer and its clicks wait as well, and over something hidden they are not in the recording.
After a pause the video goes on with what is on the screen then, also if nothing moves there.

## Videos and their sound

- **Trim** the start and the end, and **cut out** a part: "cut out from 0:12 to 0:18". The timeline shows the pictures, the sound
  and how long the video is after the cut.
- **Everything can be taken back,** also "back to the original", and also after the window was closed or openctrl was updated. The
  last 50 steps lie beside the recording. An AI can cut, too, but only the person brings back what was cut out.
- **Two sounds, each with its own loudness:** my voice, and the computer. Each can be off, and "no sound at all" silences both.
- **In the picture:** pointer and clicks, and the camera, small or big. This can still be changed afterwards, so the camera and the
  pointer are kept beside the video and are drawn in only when it is saved.
- **Save as** a video or a moving GIF, or this moment as a picture.
- **Saving goes on** after the window was closed. If openctrl ends before the file is finished, nothing half is left of it, and the
  next start says which video was not saved. A recording is not deleted while a file is made of it.

## Library

All, pictures, videos and moving GIFs, each with its number. By app, by own words and by day. The search also finds the words that
are written in a picture. What it finds has numbers, so that "open the second one" works.

## Not drawn yet

These work already, and their look was made without a drawing. So each waits for the owner's yes:

- Saving as PNG, JPEG or PDF, and printing. The last two kinds have only words and no button.
- Messages when something fails: no space on the disk, no microphone, no camera, a part of the system that is missing. They stand in
  the bar and on the sign.
- The questions of the Mac for the microphone and the camera. They come when somebody wants them in a video for the first time, and
  not in the first start.
- Taking a long page while it scrolls. The bar says what it does.
- The window for cutting. It has more in it than picture 5: three sizes of the camera, the tool Hide, buttons for one step, handles
  in the timeline, and the size beside "Save as".
