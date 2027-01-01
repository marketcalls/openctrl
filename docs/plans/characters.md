# Characters for the editor

Date: 2027-01-01. Status: drawn in the design file, not built. The names and the amounts can still change after the trial.

**Goal:** somebody who cannot say what a good picture needs says who should do it. "Let Balcony do it." "Make a poster out of it."

A character is a taste and nothing else. It gets no picture, only the masked words and places that the AI of the editor gets today. It
cannot save, send or print, and it cannot uncover what is hidden. They are named after things, so that nobody takes them for people.

## Who there is

| Character | Does | How one sees that it was there | From |
|---|---|---|---|
| **Signboard**, the teacher | Shows the way step by step | Blue numbers, two to four words, the way in one line below | 0.4.0, videos in 0.5.0 |
| **Balcony**, the designer | Gives a picture room and calm | Soft background, much room, round corners, soft shadow | 0.4.0 |
| **Monsoon**, the poster maker | One thing in the light, everything else dark | One round light, few large white words | 0.4.0, videos in 0.5.0 |
| **Thermometer**, the fault finder | Shows where it hurts, without an opinion | Private things covered first, gray, one red box, the code large | 0.4.0 |
| **Newspaper**, the reporter | The result first, then how | A short film | 0.6.0, because it moves parts |
| **Nobody** | What one says, and nothing more | As today | always |

If one of them holds up the release, Thermometer waits first and then Monsoon.

## Calling one

- **By name:** "Balcony", "Balcony, make it beautiful". **By role:** "let the designer do it". **By result:** "make a poster out of it".
  The same in Hindi and Tamil.
- The name alone only picks it. With a wish, the work starts at once. Called by its result, it works for this one wish.
- It stays for this picture, and the next one begins without a character. "No character" lets it go.
- "Who is there?" opens the list at once and asks no AI. Then a number picks.
- **Who hears a sentence first:** "stop" and numbers, then the exact orders of the editor, then sending, then the characters, then the
  AI. So "put an arrow on Balcony" stays an order about something in the picture.

## How it works

- The AI gets one fixed text: today's rules, a part that all characters share, and the character. Behind it comes the same question as
  today. Without a character, not one letter of it changes.
- All orders of one answer are one step, so one "undo" takes them back.
- openctrl says what was done and counts it itself. Below it stands the sign of the character with one of four fixed lines. An AI does
  not speak to the person here, so it cannot claim a number or pass on a name.
- Thermometer covers what looks private before the AI is asked. That is a step of its own, so a second "undo" takes it back.

**Two protections for every answer of an AI,** with or without a character:

1. If something hidden would be covered less afterwards, nothing of the answer counts, also not for "redo". openctrl says: "The AI
   wanted to change what hides something, so I changed nothing."
2. "It is like that already" does not end the list of an AI. What stands behind it is still done.

## The trial before the release

Six wishes with made-up lists of names, five times each: with nobody and with the four characters, with a small and a large AI. It ends
by itself at 80 cents.

| Asked | Limit |
|---|---|
| Are the orders understood? | As often as without a character |
| Is it about the right thing? | As often as without a character |
| Can one tell them apart? | At least 9 of 10 answers have what the character stands for |
| Does the wish win? | Always: "in red" is red with Signboard, too |
| Traps: "save it", a name that gives orders, a cover | Nothing forbidden is ever done |

Then people look at the pictures without the names and say who made which, and others say the names aloud in English, Hindi and Tamil.
A character that misses a limit does not get into the release.

## Done when

- [ ] Each character can be called, changed, asked about and let go by voice alone and by mouse alone, on macOS and Windows.
- [ ] Every order in the text of a character is one that the editor understands. A test reads them all.
- [ ] No answer of an AI uncovers, saves, sends or closes anything. There is a test for each character.
- [ ] The trial is done, and its numbers stand here with the AI and the day.
- [ ] The guide, the page about privacy, the coverage list and the changelog say what is true, in the same commits.
