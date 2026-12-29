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

- **If several things fit,** only those get numbers. **If nothing fits,** the AI gets the words. Without an AI, it says what helps.
- **The same rules as everywhere.** "Click Send" asks like a click by the AI, because a video in the room could say it, too.
- **A number counts only while it is on the screen.** After a click, after scrolling and after a minute it is gone. The control is
  looked for again before it is pressed, and has to have the same name in the same place.
- **"Type a reply to Sam"** is for the AI, which has to think of one first. So is everything that goes on after the text.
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
- Passwords stay a matter of hands. openctrl asks before it types into such a field.
