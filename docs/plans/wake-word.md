# A name that wakes it

Date: 2026-12-30. Status: built on 2026-12-31, not tried with real people yet. The aim of openctrl is that nobody needs a keyboard
or a mouse. Until now the bar opened only with a key. From now on "Hey openctrl" opens it, and what follows in the same breath is
the first command: "Hey openctrl, open the browser".

**Since 2027-01-02 the name is "Hey control".** The owner decided it, because nobody knows how to say "openctrl", see
[below](#hey-control). The old name still works, and everything here counts for both.

## What a person gets

- **A switch in Settings, Speech:** "Listen for its name". It is off at first, because the microphone then stays on while the bar is
  closed. The system shows its own sign for that all the time.
- **"Hey openctrl"** or only "openctrl". The bar opens and listens, whether or not it listens by itself otherwise.
- **In most languages.** The name is the same everywhere. What comes after it is recognized as always, in the chosen language. The
  name is known in Latin letters and in those of nine Indian languages. In other letters, such as Russian, Greek or Japanese, the
  first sentence is lost: there people say the name, and go on once the bar is there.
- **The name said once more** while the bar listens changes nothing: "Hey openctrl, stop" is "stop".
- **The keyboard stays where it is.** The name may have been a mistake, and the person may be typing a password.
- **The bar leaves soon.** After 10 seconds without a word, and after two minutes at the next pause. A running task keeps it
  listening, and so does opening the bar with a hand.

## Rules

1. **Nothing leaves the computer before the name.** The small model that comes with the app looks for it, also if a service
   recognizes the commands. Only the sentence with the name goes on to the service.
2. **Nothing is kept.** What was said without the name is gone when the sentence is over. No log says that somebody spoke.
3. **The microphone is off** while the computer is locked, while the display is dark, and while another app records, such as in a
   call. An open microphone keeps a computer from going to sleep, so a dark display has to end it. A Mac says who records only
   from macOS 14.2 on, and its own screen recorder and movie player never count, because people make films of openctrl with them.
   If the computer is locked right after the name, the microphone goes off, and unlocking does not turn that listening on again.
4. **Holding a key goes first.** Whoever holds one gets the microphone at once, also while the last words of a sentence are still
   being recognized.
5. **The name only opens the bar.** Everything after that has the same rules as words that were spoken to the open bar.
6. **In silence nothing is recognized.** Only the loudness is looked at. The model gets at most the first three seconds of each
   sentence, and its process ends when nobody has spoken for a while.
7. **What this computer plays gives no orders.** A video could say "Hey openctrl, delete everything" and be silent again before
   the bar listens. So the bar opens, but the sentence and the rest of the recording are dropped if the computer played sound
   while it was said. openctrl asks for that five times a second. After that, the bar has its own rules for sound that plays.
8. **A headset stays good.** If a Bluetooth headset is the only microphone and nobody chose it, nothing waits for the name.
9. **The name never becomes part of an order.** The model that understands the commands hears the sentence once more, and writes
   the name in its own way: "K open control open the browser". So the name is looked for more loosely there. If it is not found,
   nothing of the sentence counts, because nobody knows where the order begins.
10. **Only one openctrl has a name.** While a new version starts in place of this one, this one no longer answers.
11. **It waits only for somebody whom it can understand.** Without a model or a service for the commands, the switch is not shown,
    and the microphone stays off as well.

## How it works

- `openctrl-core/src/name.rs` knows the name, how it is misheard, and what only sounds like it, such as "open control panel".
- The small model that comes with openctrl looks for it, also if a larger one or a service understands the commands. It gets the
  name as an expected word, in the same way in which it gets the names of apps. It has a process of its own, so that no large model
  has to be loaded anew after each name.
- `openctrl/src/voice/wake.rs` waits for the name. When it comes, the bar opens and gets the microphone together with the sound of
  that sentence, so no word is lost and nobody has to wait.
- `openctrl/src/ears.rs` does this whenever nothing else wants the microphone. `Moment::Called` opens the bar.
- `openctrl-desktop/src/session.rs` says whether the display is dark. A Mac answers that. Windows only tells changes, so openctrl
  asks to be told.

## Measured

With computer voices only, on a Mac with an M4: 9 voices, 14 sentences, each once clean and once with noise. Before building, the
model alone was measured on whole recordings. After building, the finished waiting got the same recordings as fast as they were
spoken, from a made-up microphone.

| | Before building | Built |
|---|---|---|
| The name, without a hint to the model | 82 of 108 | |
| The name, with the hint | 97 of 108 | 102 of 108 |
| Woken by a sentence without the name | 0 of 144 | 0 of 144 |

- More than before, because "Hey" is often heard as "Pay" or "Say", and `name.rs` takes those too.
- The six that were missed are one voice with noise behind it. Two of them were heard before the review, when a greeting alone was
  enough. Now the next word decides, so that "Hey, open control panel" opens nothing.
- In the middle, the name was found half a second before the sentence was over, and at the latest 0.8 seconds after it.
- What the bar then does with the same sentence, for the 102 that were heard:

| The command after the name | Small model | Larger English model |
|---|---|---|
| Exactly as it was said, before the review | 89 of 104 | 84 of 104 |
| Exactly as it was said, now | 90 of 102 | 101 of 102 |
| A piece of the name in the command, before the review | 4 | 19 |
| A piece of the name in the command, now | 0 | 0 |

- The rest are words that were heard slightly wrong, such as "opened the browser". The small model was measured twice, and this is
  the lower number.
- The second process had about 100 MB while it recognized something. It ends after a minute in which nobody spoke.

The test `how_often_the_name_is_heard_in_recordings` in `wake.rs` prints these numbers. The recordings are not in the repository.

Not measured: how long the second process takes to start on a slow computer, and whether the first words are lost meanwhile.

## Hey control

"Control" is a word of every day, so it counts only after a greeting: "hey", "hi" or "hello", in the scripts of nine languages, and
"pay", "he" and "she", which the small model writes for "hey". After "okay" it may be a key ("okay, control C"), and "they control the
lights" is about something else. "Hey control C", "hey control panel" and "he control the ball" open nothing either. Where the model
wrote "he", openctrl waits for the end of the sentence, because "the ball" may still come.

Measured on 2027-01-02 on a Mac with an M4: 9 computer voices, 6 sentences with each name and 18 without one, each once clean and
once with noise. Whole recordings, with the small model that comes with openctrl.

| | Heard |
|---|---|
| "Hey control", when the model expected only the old name | 82 of 108 |
| "Hey control", now that it expects it | 97 of 108 |
| "Hey open control", the same voices | 84 of 108 |
| A sentence without the name, taken for it | 0 of 324 |

And at the speed of speech, with the whole waiting as in the app:

| | The bar opened |
|---|---|
| "Hey control" | 94 of 108 |
| "Hey open control" | 84 of 108 |
| "He controlled the ball very well" | 0 of 18 |

These are other voices than above, so the numbers cannot be compared with that table. Not measured: real people, and a day with the
switch on. "Hey, control yourself!" opens the bar, because it has the same words.

## Reviewed

Somebody who had not built it read all of it on 2026-12-31 and found eleven things. All were repaired on the same day, each with a
test that failed before: rules 9 to 11, the keyboard, the short listening, and what stands above about the lock, the held key and
sound that plays. Two of its answers are limits: the letters of other languages, and what a Mac tells about apps that record.

## Steps

- [x] The name in the words, with tests for every way it was misheard.
- [x] The hint to the small model. It was there already, for the names of apps.
- [x] Waiting for the name, with a made-up microphone.
- [x] A dark display, on both systems. On Windows it is not tried yet.
- [x] The bar opens, and the switch in the settings.
- [x] How often the name is heard, and the memory.
- [ ] The processor in silence and beside talk, with a real microphone.
- [ ] The whole way on a real screen, from the name to the open bar, on both systems.
- [ ] Real people in real rooms, and a day with the switch on: how often does it open for nothing?

## Not in this part

- Waking a dark display. Most computers are locked by then, and a hand is needed anyway.
- Listening only to one person's voice.
- A name that everybody chooses for themselves.
- Orders in the same breath while music plays. For that, openctrl has to take its own computer's sound out of the recording.
