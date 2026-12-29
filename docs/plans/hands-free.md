# Without keyboard and mouse

Date: 2026-12-29. Status: part 1 is built and tested with a fake desktop. Nobody has used it on a real screen yet. The owner
asked for this: a person should be able to put keyboard and mouse away on every system, and rely on it.

**Goal:** everything that hands do on a computer can be said, and small things happen at once, without AI and without cost.

## Part 1: clicks, keys and numbers (built)

| Say | What happens |
|---|---|
| "click Save", "right click the report", "double click notes" | Presses what has this name in the window in front |
| "show numbers", then "7" or "right click 7" | Everything that can be pressed gets a number |
| "press enter", "press down three times", "press command shift p" | Presses these keys |
| "go back", "new tab", "copy", "undo", "save", "zoom in", "go to top" | Presses the shortcut of this system |
| "type hello world", "type shoes in the search field", "type Plan in the subject" | Writes just that |
| "replace five with six", "delete the word maybe", "insert Miller after Kim", "capitalize Kim", "select the words at five" | Changes only these words, in the field with the caret |
| "scratch that" | Takes out what was typed by voice last. Said again, the text before it |

- **If several things fit,** only those get numbers. **If nothing fits,** the AI gets the words. Without an AI, it says what helps.
- **The same rules as everywhere.** "Click Send" asks like a click by the AI, because a video in the room could say it, too.
- **A number counts only while it is on the screen.** After a click, after scrolling and after a minute it is gone. The control is
  looked for again before it is pressed, and has to have the same name in the same place.
- **"Type a reply to Sam"** is for the AI, which has to think of one first. So is everything that goes on after the text.
- **What is said after a text** may belong to it: "type Hi Sam, the contract is wrong", a breath, "delete the old version". For a
  minute, as long as the caret stays in the field with that text, openctrl asks "Write this, or do it?" before it takes such a
  sentence as an order. Clear commands such as "press enter" and "send it" are done without that question. Between two texts there
  is a space.
- **Changing a text** works if its words are there exactly once. If they are there more often, openctrl asks for some of the words
  around them. If they are not there, they may be the next sentence of the text or something else on the screen, so it asks, or the
  AI gets them. "Delete the file" is never taken for a word: only "delete the word …" is. Afterwards, what is typed next comes
  behind the text again.
- **"In the subject" at the end** names the field if one on the screen is called exactly that. If one is only called something like
  it, the AI decides. In a field for mail addresses, "sam at example dot com" gets its sign.
- **Keys for pages** ("go back", "new tab") work only where a page or a folder is in front. Elsewhere the AI decides.

## Next parts

1. **Places without controls,** such as a drawing or a game: a grid over the screen, made finer by voice.
2. **Pictures for the AI,** with private text covered. Built, see [pictures.md](pictures.md). No real AI has got one yet.
3. **A word that wakes it,** recognized on the computer only, so that nobody has to press a key to open the bar.
4. **Numbers that stay on,** and dragging from one number to another.
5. **Steady scrolling** until the person speaks.

## What keeps a person from relying on it

- Until a word can wake it, the first press of the shortcut needs a hand.
- An app that shows its controls to nobody has no names and no numbers. There only the AI can click, by what it sees in a
  picture. A grid will help without AI.
- A dictated sentence that sounds like a clear command, such as "close the window", is still carried out. Whoever wants it written
  begins with "type".
- Passwords stay a matter of hands. openctrl asks before it types into such a field.
