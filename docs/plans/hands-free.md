# Without keyboard and mouse

Date: 2026-12-29. Status: part 1 is built and tested with a fake desktop. Nobody has used it on a real screen yet. The owner
asked for this: a person should be able to put keyboard and mouse away on every system, and rely on it.

**Goal:** everything that hands do on a computer can be said, and small things happen at once, without AI and without cost.

## Part 1: clicks, keys and numbers (built)

| Say | What happens |
|---|---|
| "click Save", "right click the report", "double click notes" | Presses what has this name in the window in front |
| "select India", "choose file", "tick I agree", "uncheck newsletter" | The same, but only if exactly that is there. Otherwise the AI gets the words |
| "show numbers", then "7" or "right click 7" | Everything that can be pressed gets a number, also what stands in an open list, and files that are shown as icons |
| "click invoice", then "also click contract" | Selects the second file, message or row together with the first. "Command click" does the same, and on Windows "control click" |
| "full screen", "leave full screen" | Gives this window the whole display and takes it back. On Windows only for browsers and folders; for others openctrl says which key to name |
| "move this window to the other screen" | The same part of the next display. "Left" and "right" stay on the display that the window is on. "Put them side by side" uses the display of the window in front. "Show them side by side" goes to the AI, because it can be about two products |
| "take a screenshot of this window", "put this window on the left" | Means the window in front, also if it is a message or a small window of its app. A question moves together with the window that it hangs on |
| "volume 40", "set the volume to forty percent" | Sets it at once, but not while the computer plays sound, because a film could say it. Then "louder" and "quieter" work |
| "pause the music", then "continue" | Plays it again. If it plays already, or something else was said in between, "continue" means the task that stopped before. "Go on" always means the task |
| "brightness 40" | Sets it on Windows. A Mac takes no number, so openctrl says to use "brighter" or "darker" |
| "make it brighter" | The display. If the command before was about a photo, a picture or a drawing, the AI gets it |
| "click File", "click the edit menu" | On a Mac, opens this menu of the menu bar, unless something in the window is called exactly so. Then its items have names and numbers, too: "click Duplicate", "show numbers" |
| "drag 3 to 7", while the numbers are there | Takes one thing to the other |
| "show grid", then "42", then "7" | For places without names: numbers over the whole window, then finer ones around 42, then a click. "Click 42" clicks at once, "drag 3 to 40" draws a line or moves something |
| "press enter", "press down three times", "press command shift p" | Presses these keys |
| "press B", "press the letter F" | Presses a button with this name. Without one it is the key, as players and slide shows use them. Not in a text or a sheet, where only "press the B key" does it, and never in mail and chats, where one letter can delete |
| "next slide", "previous photo" | Presses the button for it. Without one it is Page down or an arrow, but not in a text |
| "go back", "new tab", "copy", "undo", "save", "zoom in" | Presses the shortcut of this system. In word processors, notes and sheets the AI zooms, because there the keys delete cells or change the letters |
| "undo that" | Takes back what openctrl did last, if that was less than five minutes ago: opens the closed tab again, or takes out the text. For everything else the AI hears what was done, also after a Return that sent something. It may delete what the last command made, and it knows what stood in a field before. Answers and hints in between do not count. Right after "move the bar down" or "close the settings" it takes that back. If a coding agent did it, openctrl says so. "Undo" alone is always the key |
| "go to top", "scroll all the way down", "go to the end of this page" | Scrolls there. In a large text the caret goes along |
| "open the browser", "new window" | Opens the browser that the person has chosen in the system, or another window of it. "New window" also works for folders |
| "print", then "print" once more | Opens the window for printing, and then prints |
| "find on this page", "address bar" | Opens the field for it. Then "type" and the words. A word alone is a new command. In a folder openctrl never types into the address, and says what works instead |
| "press the Windows key", "open the start menu" | Opens Start, only on Windows. "Press Windows T" goes to the taskbar and "press Windows B" to the icons beside the clock |
| "press Windows L" | Locks the computer, only on Windows. If it does not lock within three seconds, openctrl says so |
| "new line", "new paragraph" | Begins one in a text with several lines, and sends nothing. In a word processor it is a real paragraph, or the next point of a list |
| "force quit Notes", "kill Notes" | Ends an app that hangs, without asking it. What is not saved in it is lost. Not for openctrl itself, and not for the app that shows your files and your desktop. After "kill the" the word "app" has to follow, because "kill the music" means something else. On Windows a website that was installed as an app is ended only if the browser shows nothing else, because all of it goes with it. The AI cannot do it |
| "close this window" | Presses the window's own button for it. "Close this tab" closes only the tab. If a window of openctrl is in front, it is that one |
| "open your settings", "openctrl settings" | Opens the settings of openctrl. "Open the settings" are those of the computer. "Open your settings" is the safer one, because the name can be heard as something else |
| "move the bar down", "put the bar in the top right corner" | The bar goes there and opens there from now on. "Move the bar back" takes it to its first place |
| "move the bar to the other screen" | It goes to the same place there, and opens there until the pointer leaves its display. "The right screen" is the one furthest to the right. With one display openctrl says so |
| "press delete" | The key with this name. On a Mac it takes away what is before the caret, and "press forward delete" what is behind it. On a file it asks, and then puts the file into the Trash |
| "type 120", with a cell of a sheet chosen | Writes it into the cell. "Press tab" goes to the next one. Built for the Mac. On Windows openctrl cannot write into cells yet, and says so |
| "type hello world", "type shoes in the search field", "type Plan in the subject" | Writes just that. In a search field it takes the place of the last search |
| "replace five with six" (also if "5" stands there), "delete the word maybe", "insert Miller after Kim", "capitalize Kim", "select the words at five" | Changes only these words, in the field with the caret |
| "type Dear Sam comma new line thank you full stop" | Writes the signs and begins the line |
| "insert a comma after Kim", "replace and with a comma" | Writes the sign, also a bracket, a quote, an at sign, a slash or an underscore. "The word comma" is the word |
| "replace Sarah with S A R A", "type spelled S A R A" | Writes "Sara" |
| "delete that", with something selected | Takes out just that. With nothing selected, it is the same as "scratch that" |
| "mute", "unmute" | The sound. In a call, the own microphone |
| "scratch that" | Takes out what was typed by voice last. Said again, the text before it |

- **If several things fit,** only those get numbers. **If nothing fits,** the AI gets the words. Without an AI, it says what helps.
- **A first name can belong to several.** With mails from "Sam Miller" and "Sam Lopez" in the list, "click Sam" gives both a number.
  "Unread" or "New" before a name does not matter. With a mail from "Mark Lopez" in the list, "click Mark" does not simply press
  "Mark all as read".
- **A page or a window is nothing to click.** Its title has names in it, but a click would hit whatever lies in its middle. So the
  title does not count, and an AI that wants to press the whole page is told to choose something on it. The tab that is open
  already counts only if nothing else is called so.
- **A button inside of a card is not pressed by a click on the card.** If one lies in its middle, the click goes beside it. If there
  is no other place, openctrl presses nothing and names that button.
- **If a window holds more than openctrl can list** (400 things that can be seen), it says so: "Scroll a little, and say it again."
  Then a part of a name is not enough either, and what fits gets a number.
- **The same rules as everywhere.** "Click Send" asks like a click by the AI, because a video in the room could say it, too.
- **An open menu is no way around them.** openctrl closes the menu first, and then does what was chosen as a menu command. So it
  still asks before it deletes something, and names what is selected. Everything that is about the window closes the menu, too.
  While a menu is open, no key goes into it except escape. The first menu, the one of the system, stays closed: it lists what was
  opened last.
- **Numbers can be said as people say them:** "three hundred twelve", "three twelve" and "three one two" are all 312.
- **"Also" is checked like a click.** Afterwards openctrl looks whether everything is still selected, and says so if the list let
  go of something. A question before deleting names all of them.
- **No two numbers sound alike.** "Fifteen" and "fifty" are easily mixed up, so nothing on the screen gets the number 50, and "fifty"
  counts as 15. The same goes for 30 to 90.
- **What nobody can see gets no number.** A banner lies over a page, and the number of a link under it would stand on the banner.
  An open list keeps its numbers also where it hangs out of its window. An app that does not answer in time keeps all of them.
  "Click Delete" does not mean a covered button either, if there is one that can be seen.
- **A button that only shows an icon** is called like the text that appears under the pointer: "click Delete". The same name
  counts for the safety rules, also when an AI presses it.
- **No numbers on a window of openctrl.** They would belong to the app behind it, which nobody sees. openctrl says so instead.
- **A number counts only while it is on the screen.** After a click, after scrolling and after a minute it is gone. On Windows the
  numbers stay if somebody scrolls while the bar has the keyboard, because Windows does not say what the last input was. The keys and the
  buttons of the bar do not take it away, so a number can be said while the keys are held, or typed into the bar. The control is
  looked for again before it is pressed, and has to have the same name in the same place.
- **A click by the grid** asks nothing by itself, because the person has just chosen that very point. What is written there still
  asks: "Buy", "Send", "Delete", a field for a signature. So does a button without a name. If it looks different there by then,
  nothing is clicked.
- **A window that comes up while somebody speaks** gets nothing of it. openctrl says "Calendar came to the front. Say it once more if
  you mean this window." The same goes for a new question of the same app. A choice by number is not held up by that.
- **What is said while openctrl types or presses keys** waits until that is done, and so does everything that is said while an app
  opens. "Press down ten times" and then "press enter" are two commands, one after the other. If the first one does not work,
  openctrl names what it has not done. "Stop", "no" and "wait" end all of it, also the keys that are being pressed. A task with the
  AI hears new words at once, as before.
- **What waits behind a question waits longer.** If openctrl shows numbers, the next command begins after one of them is chosen.
  Behind a task with the AI it begins only if the AI is done without an answer to read, a doubt or a step that it left out. The
  AI knows what waits and does nothing of it.
- **"No, the other one"** takes back everything that waits. The AI gets these words together with what they are about. Right after
  "type …" they can be the next sentence of the text, so they take nothing back there.
- **"No, I meant Kim"** right after a text is a correction and is not written into it. After "no", openctrl asks "What should I do
  instead?", and what is said within a minute is the answer. "Sorry, I meant to call you" stays a sentence for Sam. What was wrong
  is not done from memory again.
- **"Don't do it"** also counts at the end: "send it to Sam. No, don't do it" sends nothing. "मत करो" after a comma is the same, and so is
  "actually, never mind".
- **"This"** means the window that was in front when the person began to speak. If another one came up meanwhile, the AI is told so.
- **"Try again"** repeats a short command that did not work. If a part of it may have been done already, openctrl says that instead,
  because a second time could be one too many. "Go on" is about the task before it.
- **"Saved", "Closed the tab" and "Copied"** are only said if it is so, and so is "Went back", or "Pasted" and "Dragged it there"
  for files. If the app asks something first, such as where to save it or whether to replace a file, openctrl says so. "Click"
  and the name of a button answers it, such as "click cancel". "Save" presses the button Save there. As long as the question is
  open, nothing is called saved. If nothing was selected, openctrl says that nothing was copied.
- **Files on a Mac** can be neither cut nor dragged by openctrl. Whoever tries hears what works: "copy", open the other folder, and
  "press command option V".
- **A microphone that goes away,** such as a headset without power: the bar says so. If the same one is back within five minutes and
  the bar is still open, openctrl listens again by itself. The bar stays open for that time, also below an answer. It never takes
  another microphone. A click on the microphone begins at once.
  Not tried with a real headset yet.
- **"Mute" while another app uses a microphone** presses the button for it, if the call is in front and has exactly one. Otherwise
  openctrl changes nothing and asks what is meant. "Mute the sound" is always the sound.
- **"Type करो …", "type karo …", "type பண்ணு …"** write only what comes after the "do". Whoever takes a breath there is waited for,
  as after "type". "Type दो किलो" is written as it is.
- **"வேண்டாம்" and "बस दो" can be answers.** "Not needed" and "just two" end nothing if the AI has just asked for words. "Stop",
  "रुको" and "நிறுத்து" still do.
- **"Type a reply to Sam"** is for the AI, which has to think of one first. "Type my name is Sam" is a sentence and is written.
  "Type hello and send it" is for the AI, too. After "type I will sign it and send it back", openctrl asks "Write this, or do
  it?", because only the person knows where the text ends.
- **What is said after a text** may belong to it: "type Hi Sam, the contract is wrong", a breath, "delete the old version". For a
  minute, as long as the caret stays in the field with that text, openctrl asks "Write this, or do it?" before it takes such a
  sentence as an order. Clear commands such as "press enter" and "send it" are done without that question. Between two texts there
  is a space. The minute begins anew when the person starts to speak or answers. Whoever goes on speaking while the question comes
  up is asked about both sentences. "Thank you so much" can be the end of a message, too.
- **Instead of an answer to that question,** the person can go on writing. Before a new line, a correction and the next "type …",
  openctrl writes the sentences that wait. "Scratch that" leaves them out and changes nothing in the text. Before "send it",
  "press enter" and "click send" it asks once more. Any other clear command drops them.
- **With the questions switched off,** nobody hears "Write this, or do it?". After a text, "open …", "search for …", "can you tell
  me …" and a question with "what" or "how" are for openctrl, and so are "attach …", "underline …" and "delete the last sentence".
  "Delete the word …" and "capitalize …" are never written. If openctrl does not find the words, the AI gets the sentence.
  Everything else is written, also "delete the old version", because "scratch that" takes a text back and nothing takes back what
  was deleted. "Type I am late and send it to Sam" goes to the AI,
  "type I will sign it and send it back" is written. A number, a key or the whole name of a button is an order by itself.
- **A long answer** moves with "scroll down", "scroll up", "next page" and "more", as long as its card is there. If all of it is visible, these
  words are for the window behind it.
- **A word that was said before the answer came,** such as "hmm" or "wait", leaves the answer there.
- **"Previous page"** presses the page's own button for it. If there is none, it goes back. **"Next page"** presses "Next page" or
  "Next" in a browser. If there is none, or anywhere else, the AI decides.
- **Polite words change nothing.** "Could you close this window?" and "okay, copy that for me" do what the short words do, also for
  openctrl's own windows.
- **"Copy that" and "close it"** mean the answer as long as it is shown, in the bar or as a note. "Hmm", "okay" and "I see" leave
  it there. "Close it" takes only the answer away, and openctrl goes on listening. "Close" alone is the button and closes the bar,
  too. If openctrl has just told about a window that came up, "close it" is that window. "Put that into my notes" means all of the
  answer, up to about 4,000 characters.
- **"Which ones did you delete?"** is answered with the names of the steps of the last task.
- **"OK" or "no" to an app that asks something** presses nothing. openctrl says once more to say "click" and the name of the button.
- **Questions about openctrl** get what is true now: the model, what today has cost, the limit, where speech is turned into text and
  what can be said.
- **A question while a task runs** gets its answer below the running step, and the task goes on.
- **Signs in a dictated text** are comma, full stop, question mark, exclamation mark, and open or close bracket and quote. After
  "a", "the" or "this" they stay words, and so does "a new line of code". Period, colon and dash count only after "insert" and
  "replace", because they are ordinary words, too. Whoever types the command into the bar gets the words as they are.
- **Changing a text** works if its words are there exactly once. If they are there more often, openctrl asks for some of the words
  around them. If the same word was heard again, it says so and asks to spell it. If they are not there, they may be the next
  sentence of the text or something else on the screen, so it asks, or the AI gets them. "Delete the file" is never taken for a
  word: only "delete the word …" is. Afterwards the caret is back where it was. So what is typed next comes behind the text, also
  if a name stands below it.
- **"In the subject" at the end** names the field if one on the screen is called exactly that. If one is only called something like
  it, the AI decides. In a field for mail addresses, "sam at example dot com" gets its sign.
- **Keys for pages** ("go back", "new tab") work only where a page or a folder is in front. Elsewhere the AI decides.
- **Keyboards differ.** openctrl uses the keys that every keyboard of the system has. If a sign is missing on this one, it says "This
  keyboard does not have this key" and presses nothing. "Print" and "save", said once more, press the one button for it in about
  25 languages. If there is no single such button, openctrl says how to choose one. Nobody has tried this on such keyboards yet.

## Next parts

1. **A grid that stays** after a click, for drawing and for games.
2. **Pictures for the AI,** with private text covered. Built, see [pictures.md](pictures.md). No real AI has got one yet.
3. **A word that wakes it,** recognized on the computer only, so that nobody has to press a key to open the bar. Built, see
   [wake-word.md](wake-word.md). It has not been tried with real people yet.
4. **Numbers that stay on.**
5. **Steady scrolling** until the person speaks.

## What keeps a person from relying on it

- Its name opens the bar only for people who switched that on, and then it listens for a short time. For all others the first press
  of the shortcut needs a hand.
- An app that shows its controls to nobody has no names and no numbers. There the grid helps, and an AI that can see. On a Mac,
  both need the permission for Screen Recording.
- Loud sound from the computer itself covers the words. Then "stop" and "pause" are heard best in a quiet moment, and the held keys
  always work. Taking the computer's own sound out of the recording is not built yet.
- A dictated sentence that sounds like a clear command, such as "close the window", is still carried out. Whoever wants it written
  begins with "type".
- Passwords stay a matter of hands. openctrl asks before it types into such a field.
- If a window comes to the front by itself while openctrl types, it stops at once and says so. On Windows 11 one letter can land in
  that window, on Windows 10 up to three.
- The microphone hears everybody in the room. The AI is told to do nothing because of words that clearly belong to another talk.
  But "yes, just send it" to a colleague sounds like an order for the task that runs. Only a word that wakes openctrl, or a filter,
  can tell the two apart.
