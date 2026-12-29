# Pictures for the AI

Date: 2026-12-29. Status: built and tested with a fake desktop. No real AI has got a picture from openctrl yet.

**Goal:** openctrl can see what no list of controls says: a photo, a drawing, a game, the timeline of a video editor. "Look at this
photo and draw it" and "play chess with me" need that.

## How it works

1. **A picture goes along only when it helps,** because it costs time and money: when the person asks about something to see, to
   draw or to play, when the AI asks for one, after a step that failed or changed nothing, and in a window that shows almost no
   controls. If only the picture showed what a step did, the next turn gets one, too, so a game that openctrl does not know goes on.
   The design wanted one with nearly every request. That can still come, if the benchmark shows that it helps.
   A large photo goes along as a JPEG. The smooth pictures that come with macOS shrank from 1.5–1.7 MB to 0.12–0.2 MB that way.
2. **What is private is black in it.** The computer recognizes the words in the picture by itself, and they are masked like every
   other text. Fields for passwords and controls with something private are covered as a whole. If openctrl cannot be certain,
   there is no picture, and the AI is told so.
3. **The AI can work at a point of the picture:** click, double-click, right-click, and drag from one point to another. A
   double-click opens the text of a box, and dragging moves a chess piece or a clip on a timeline. The AI is told how large the
   picture is, and for an area to draw in, where that begins in it. If the window has moved since, nothing is done, and the AI gets
   a new picture.
4. **A photo stays in view.** Normally only the newest picture goes along. To draw a photo in another app, the AI can keep one, and
   then sees it together with the sheet that it draws on. Only one is kept, and only until the task is over.
5. **Not every AI can see.** One that cannot is offered no picture. If a service refuses the first one, the task goes on without.
   A model on the person's own computer gets none, because many of those cannot see and only fail.
6. **Did it work?** After a step in a painted area, openctrl compares the picture before and after, but only around the place where
   the step was, and a blinking cursor is too little. What moves somewhere else says nothing about the step. A key that goes to a
   whole page counts for what is painted on that page, because many games listen there.
7. **A button can change a photo, and no list shows it.** Then the AI is not told that nothing happened, or it would turn the photo
   twice. It is told that only the picture shows a change, and has to look at it before it goes on. A task does not count as
   standing still while something painted changes.
8. **The other side of a game needs time.** The AI can look again as long as the board changes. After three looks in a row
   without any change, the task ends. The AI can also wait, up to ten times after each of its own moves. A wait sees only the list
   of controls, so it always takes all of its time when the answer is painted.

## Safety

- What the computer reads at the point counts like the name of a button. "Buy coins" in a game asks, although no list knows this
  button. The same goes for where a line begins and ends when something is dragged in a game.
- "OK", "Yes" and "Continue" say nothing themselves. So openctrl also reads what stands above them, and asks if that is a price, a
  purchase or a warning.
- A button that shows only a price asks like "Buy". A button can be much wider than its words, so the next words in the same row
  count too if nothing is written at the point itself.
- A picture of a bin often has a name that only people who cannot see get to hear, such as "Delete". A click on it asks by that name.
- After a yes openctrl looks at the picture again. If the button or the price has changed by then, nothing is clicked.
- A click in an area that the app paints itself asks once in each app or site: "Click here?". Whoever asked for a drawing or a game
  is not asked. Only an order counts, such as "draw a house" or "add a box to the diagram", not "send the drawing to Sam".
- That also holds for the next commands in the same app or site, for five minutes, so "a little higher" does not ask again.
- Dragging is judged at both ends and asks once, too: "Drag this here?". "Slide to pay" always asks. So does something dropped on
  "Upload" or "Attach files", except inside a drawing that the person asked for.
- A single letter or digit asks "Press w?", because in a list of messages it can delete. It does not ask in a game or a drawing
  that the person asked for, if something painted is there. In mail, in chats and in a dialog it always asks. Capital letters,
  signs, Return, Delete and keys that are held together are judged as everywhere else.
- After a yes to "Press w?", the same key in the same app or site does not ask again during this task. Every other key does, and
  so does typing there. In mail, in chats, in a list and where something is selected, the same key asks each time, because it
  could delete the next message.
- In a game that the person asked for, a card goes onto a card without a question, also where each card is a control with a name.
  "Upload", "Trash", "Buy", "OK", something from a list, and mail and chats still ask.
- In a drawing that the person asked for, words are a part of it. A box called "Order Router" is no button, also where the page
  lists its words as a text. "Buy now", "Cancel order" and "Share board" stay buttons. A field without a name is a label there and
  no message.
- "Submit" and "Erase" below the word or the numbers of a puzzle are moves, and so is "Discard" in a game of cards. Not in a dialog
  or beside a price, and "Submit" not while a longer text stands in a field.
- A button that the list knows counts only where it really is. "Resign" beside the board says nothing about a square of it.
- "Keep only the first minute of this video" orders deleting the rest of it, with the key or the menu item for what is selected.
  A button called "Delete" could take the whole video, so it needs that word.
- Deleting something in a drawing asks "Delete what is selected here?" and no longer names the whole drawing.
- A field for a signature always asks, and so does a line beside the words "Sign here" or "Signature" in a picture, such as in a
  scanned form.
- A picture counts as text from somebody else. What is written in it is never an instruction.

## Measured

On one Mac with an Apple chip, while it was also building:

| What | Result |
|---|---|
| Recognizing the words of a window with 360 words | about 0.16 seconds |
| The first time after a new version was installed | more than 5 seconds, because the system prepares it |
| Memory of the test program with it | 95 MB at most |

If the first time takes too long, openctrl tries it once more. If that is not enough either, there is no picture in that turn.

## Not in this part

- Buttons that are only symbols. Where no word stands, nobody but the AI knows what a click does.
- Pictures for coding agents.
- Moving pictures. A game that needs quick reactions cannot be played like this, because each look at it takes seconds.

## Done when

- [x] Tests with a fake desktop: when a picture goes along, what is black in it, clicks at the right place, a window that has moved,
      an AI that cannot see, a photo that is kept, and what asks first.
- [x] The words of a picture are recognized on a real Mac and on real Windows.
- [ ] A real AI finds a button in a picture and clicks it, on both systems.
- [ ] A real AI draws a photo on a drawing site, plays a game of chess, and cuts a video.
