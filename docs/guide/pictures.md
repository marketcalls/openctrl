# Pictures

**The short answer:** say "take a picture", then "put a red arrow on Save", "hide the mail address" and "copy it". The picture opens
in an editor of openctrl, every mark stays changeable, and what you hide is in no file any more. Nothing of this needs an AI.

This comes with 0.4.0. Videos have a page of their own: [Videos](videos.md). The same editor is there for the mouse, and every
button has the name that you can say.

**How far it is tried:** with made-up windows and pictures in the tests, and not yet in daily use. Nothing of it was tried on
Windows.

## Take a picture

| You say | What happens |
|---|---|
| "take a picture" | The window in front, in the editor |
| "take a picture of the screen" | All displays, in one picture |
| "take a picture of the second display" | That display |
| "take a picture of the mail app", "take a picture of the mail window" | The window of that app. Say "app" or "window", because "a picture of mail" can also mean something else, and goes to your AI |
| "take a picture of an area" | The screen gets darker, and you [choose the area](#choose-an-area) |
| "take a picture of the last area" | The same area once more, without choosing |
| "take a picture of the save button", "take a picture of the search field" | Only this, with a little room around it. If several have that name, each gets a number, and you say one |
| "take a picture of the whole page" | openctrl scrolls through the page and puts it together |
| "copy the text in this window", "copy the text in an area" | No picture: the words go to the clipboard |

You can add more to the same sentence:

| You say | What it adds |
|---|---|
| "take a picture of this window with the pointer" | The pointer of the mouse is in it. Without these words it is not |
| "take a picture of this window in five seconds" | Time to open a menu. Ten minutes at most |
| "take a picture of this window and copy it" | It goes to the clipboard, and the editor stays closed |
| "take a picture of the screen and save it" | It becomes a file at once |
| "Take a picture of this window. Put a red arrow on Save." | The editor opens and does the rest |

- **"Take a screenshot" is something else.** That saves the screen at once, as it always did, and opens nothing. See
  [Everything you can say](everything-you-can-say.md#take-a-screenshot). The file is in your pictures, too.
- **Your hands stay free.** While it counts down you can move the mouse, click and open a menu. Only "stop" ends it.
- **openctrl can work on something meanwhile.** "Take a picture of this" and "take a picture of the screen and save it" need no turn:
  the task goes on and hears nothing of them. An area, a long page, a button by its name and "copy it" have to wait, because they
  need the mouse or the clipboard. openctrl says so then.
- **If you click into another window while a long page scrolls,** openctrl waits until your hands rest, brings the page back and
  goes on, three times at most. Then it tells you that the rest is missing.
- **With the mouse:** "Take a picture" and "My pictures" are in the menu of openctrl, in the menu bar or beside the clock.

## Choose an area

After "take a picture of an area", every window has a number, and a bar stands at the bottom. Draw with the mouse, or say it:

| You say | What happens |
|---|---|
| "window three", "windows one and three", "the calculator window" | These windows |
| "screen two", "the whole screen", "this screen" | A whole display |
| "the left half", "the top right corner of window two", "the middle" | A part |
| "800 by 600" | This size in pixels |
| "bigger", "wider", "a little lower", "the top edge 50 pixels up" | Changes what is chosen |
| "the same area as last time" | The last one |
| "with the pointer", "in five seconds", "no wait" | The switches in the bar |
| "then copy it", "then save it" | What happens afterwards |
| "undo" | Takes your last word back |
| "take it", "done", "ok" | Takes the picture |
| "copy it", "save it" | Takes it, and does that at once |
| "make it a video" | The same bar for a [recording](videos.md#start-a-recording) |
| "cancel" | Nothing is taken |

## Work on it

### Put something on it

Name what stands in the picture. openctrl has read the window at the moment of the picture, so it knows where "Save" is. It looks
for words in a picture from a file as well.

| You say | What happens |
|---|---|
| "put a red arrow on Save" | An arrow that points at it |
| "draw a circle around the price" | A circle. Also a box, a star, a triangle and others |
| "draw a line under the price" | A line |
| "mark the two dates in yellow" | As with a marker |
| "write Click here next to Save" | Words |
| "put a bubble on Book that says free until Friday" | A speech bubble |
| "number From, To and Book" | 1, 2 and 3 for steps |
| "put a green check next to the price" | A symbol |
| "show the price bigger" | A magnifier |

If a name is there twice, both get a number, and you say one. Where a thing has no name, say a place: "in the top left corner",
"next to Save", "in the middle". If openctrl does not find what you named, say only the place, such as "on Save", or "show the
numbers" and then the number that stands there. In Hindi and Tamil the name is also found by its sound: "सेव पर तीर लगाओ" puts an arrow
on "Save".

### Change it

Everything you put on the picture has a number in the list beside it, and "it" is what you did last.

| You say | What happens |
|---|---|
| "make it blue", "make it thicker", "make it dashed" | Another look |
| "move number 5 a little to the left", "move it to the top right corner" | Another place |
| "delete number 2", "delete all arrows" | Takes it away |
| "undo", "undo the last three things", "redo", "do it again" | Back and forward, as long as the editor is open |
| "back to the original" | The picture as it was taken. "Undo" works after that, too |
| "use my red style", "keep this as my soft style" | A look with a name, for the next picture |

### Change the whole picture

| You say | What happens |
|---|---|
| "cut off everything below Book", "crop it to 16 by 9" | Less of it |
| "take out the strip between the photo and the price" | A piece in the middle goes, and the gap closes |
| "make the picture 800 pixels wide", "turn the picture to the right", "mirror the picture" | Size and direction |
| "add a soft shadow to the picture", "put a thick red border around the picture" | Around it. Without "the picture", the mark that you did last gets it |
| "make the picture brighter", "black and white" | Its colors |
| "put a spotlight on the price" | Everything else gets darker |
| "add a caption with the date and the app" | A line below it |
| "put picture 3 next to this one" | Two in one. 3 is its number in the library |

There are 20 tools and 12 effects. [The design](../design/pictures-and-videos.md) lists all of them with their settings. Several
things fit into one sentence: "put an arrow on Save and make it blue".

**What openctrl does not understand goes to your AI,** once and only if you have one. It gets your words and the names in the
picture, masked, and never the picture. It may put, change and move marks. It may not copy, save, print, close or undo anything, and
if it wants to touch what hides something, openctrl changes nothing.

## Hide something

| You say | What happens |
|---|---|
| "hide the price", "hide the top half" | A black bar |
| "hide the mail address", "hide everything private" | Everything that looks private: mail addresses, phone numbers, cards, keys and the like. Both sentences do the same, because too much can be uncovered again, and too little is found by somebody else |
| "blur the name" | Blurred. Say "hide" if it has to be safe: blurred words can sometimes be read again |
| "turn all words into gray bars" | For a picture that only shows how something is built |
| "uncover it", "uncover everything" | Shows it again |

- **"Blur my name" also works if another app is in front of the editor by now,** for 5 minutes after you worked in it last. The
  editor comes back for it. "Hide my name" is for the app in front then, so say "open my last picture" first.
- **Hidden is gone** from every copy, every file, the small picture in the library and the words by which you find it.
- **The original is kept on your computer,** so that "uncover it" works. Whoever gets the finished picture does not get it. To be
  rid of it as well, say "forget the original". Nobody can take that back.
- **Look at the picture before it goes out.** openctrl reads the picture on your computer and can miss something, above all in
  handwriting, in tiny letters and in languages that your system does not know. If it could not read the picture, it says so and
  does not pretend that nothing is there.

**What is never in a picture at all:** openctrl's own windows, password managers, wallets, banks and brokers as far as openctrl
[knows them](safety.md), and the apps and sites that you hid in the [settings](settings.md). They are covered or missing, also if
they lie beside or behind the window that you want. If such a window is the one in front, there is no picture, and openctrl says
why.

## Use it

| You say | What happens |
|---|---|
| "copy it" | To the clipboard |
| "copy the words" | Only the text in it |
| "save it" | A PNG in the folder where your system puts screenshots, called like "Mail 2027-01-01 at 10.42.07" |
| "save it as a pdf", "save it as invoice march" | Another kind, another name |
| "print it" | To the printer that you use otherwise |
| "insert it" | Into the app that you used before, where the caret stands. It is not sent |
| "send it to Mara" | Your AI finds Mara in your chat or mail and sends it, as with every [task](everything-you-can-say.md) |
| "close it" | Closes the editor. Nothing is lost: "Closed. It is in your pictures" |

- **If openctrl works on a task, that comes first.** "Send it to Mara" and "insert it" wait until it is done, and "stop" takes them
  back. If the task ends with a fault, they begin as soon as you could read that, and the fault is shown once more after them. The
  picture is the one that you saw when you said it.
- **"It" is what you have just ordered.** "Hide the price and send it to Mara" hides the price first and then sends the picture. After
  "make a presentation about boats and send it to Mara", "it" is the presentation, and the picture stays where it is.
- **The button "Send" is the same as "insert it".** It puts the picture into the app and sends nothing. Only a name sends it.
- **"Insert it" looks first.** If another chat or document is open there by now, openctrl pastes nothing and says so. What you had
  copied before comes back to the clipboard afterwards.
- **If openctrl found no place for it,** open the text or the chat that it should go into, and say "insert it" again within ten
  minutes.
- No file is ever replaced. If the name is there already, the new one gets a number.

## Find it again

| You say | What happens |
|---|---|
| "show my pictures", "show my pictures and videos" | The library, the newest first |
| "show my last 5 screenshots" | Only these |
| "find the picture with the invoice from last week" | Looks for the words in the picture, too |
| "open my last picture", "edit my last picture" | Opens it in the editor, with all its marks |

In the library, each picture has a number:

| You say | What happens |
|---|---|
| "only videos", "only those from yesterday" | Fewer of them |
| "open number 2", "copy it", "print number 2" | Without opening it first, apart from the first one |
| "add the word tax to it", "take the word tax off" | A word of your own to find it by |
| "show it in the folder" | Your file manager, with the file chosen |
| "delete it", "delete numbers 1, 2 and 3" | Into the trash of your system. "Undo" brings it back |
| "forget the original of number 2" | Nothing is left of what is hidden in it. That is for good |

- "Open my pictures" opens the folder of your system, not the library.
- openctrl does not find a file by its name yet. "Open a file" shows the window of your system, and you choose there with
  the mouse or the keys. Your voice does not reach that window.
- "Take a screenshot" is in the library as well, but without the words in it, because nobody has looked there for fields with
  passwords.

## Ways with a name

If you often take the same picture, keep the way. Take it once, and then say a name:

| You say | What happens |
|---|---|
| "keep this as my report picture" | Remembers what you took last, how, and what was done with it |
| "take my report picture" | The same again |
| "show my presets" | All names |
| "rename my report picture to weekly picture" | Another name |
| "forget my report picture" | It is gone. "Undo" brings it back |

It works with the window in front, the whole screen, an area, a whole page, [videos](videos.md) and only sound. It does not work with
one app, one display or one button. There is room for 50. You can also say these sentences while the editor or the window for cutting is
open. While you choose on the darker screen, "call this my report picture" keeps what is chosen at that moment.

## Where everything is, and for how long

| What | Where | How long |
|---|---|---|
| Files that you saved | The folder for screenshots of your system | Until you delete them. openctrl never does that by itself |
| The original with your marks, and the list for the library | The folder `pictures` in the [folder of openctrl](privacy.md#what-is-stored-on-your-computer) | 90 days after you last opened or changed it, and 2 GB for all of them. One that you never saved does not go because of its age, and only as the last one for the 2 GB |
| The list | The same | The newest 10,000 |
| Your own styles and symbols | `own-styles` and `own-pictures` in the folder of openctrl | Until you delete them |

**To get something back:**

- **A picture that was saved without the editor:** "undo that" deletes it, and "do it again" brings it back.
- **A wrong step:** "undo", in the editor and in the library. Once the editor was closed, your marks are still there and can be
  changed or deleted, but "undo" begins anew.
- **A picture that you deleted:** "undo" right after it. Later, "open the trash" and look for its file.
- **The picture without your marks:** open it and say "back to the original". That works as long as its original is kept.
- **The editor is closed:** "open my last picture".
- **openctrl or the computer broke down:** every step was kept at once. The picture is in the library as you left it.

What openctrl says when something does not work: [Messages](../reference/messages.md#pictures-and-videos). All sentences with their
exact patterns: [Commands](../reference/commands.md#pictures).
