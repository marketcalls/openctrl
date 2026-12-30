# A name that wakes it

Date: 2026-12-30. Status: built on 2026-12-31, not tried with real people yet. The aim of openctrl is that nobody needs a keyboard
or a mouse. Until now the bar opened only with a key. From now on "Hey openctrl" opens it, and what follows in the same breath is
the first command: "Hey openctrl, open the browser".

## What a person gets

- **A switch in Settings, Speech:** "Listen for its name". It is off at first, because the microphone then stays on while the bar is
  closed. The system shows its own sign for that all the time.
- **"Hey openctrl"** or only "openctrl". The bar opens and listens, whether or not it listens by itself otherwise.
- **In every language.** The name is the same everywhere. What comes after it is recognized as always, in the chosen language.
- **The name said once more** while the bar listens changes nothing: "Hey openctrl, stop" is "stop".

## Rules

1. **Nothing leaves the computer before the name.** The small model that comes with the app looks for it, also if a service
   recognizes the commands. Only the sentence with the name goes on to the service.
2. **Nothing is kept.** What was said without the name is gone when the sentence is over. No log says that somebody spoke.
3. **The microphone is off** while the computer is locked, while the display is dark, and while another app records, such as in a
   call. An open microphone keeps a computer from going to sleep, so a dark display has to end it.
4. **Holding a key goes first.** Whoever holds one gets the microphone at once.
5. **The name only opens the bar.** Everything after that has the same rules as words that were spoken to the open bar.
6. **In silence nothing is recognized.** Only the loudness is looked at. The model gets at most the first three seconds of each
   sentence, and its process ends when nobody has spoken for a while.
7. **What this computer plays gives no orders.** A video could say "Hey openctrl, delete everything" and be silent again before
   the bar listens. So the bar opens, but the sentence and the rest of the recording are dropped if the computer played sound at
   any time while it was said. After that, the bar has its own rules for sound that plays.
8. **A headset stays good.** If a Bluetooth headset is the only microphone and nobody chose it, nothing waits for the name.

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
| The name, with the hint | 97 of 108 | 104 of 108 |
| Woken by a sentence without the name | 0 of 144 | 0 of 144 |

- More than before, because "Hey" is often heard as "Pay" or "Say", and `name.rs` takes those too.
- The four that were missed are one voice with noise behind it.
- In the middle, the name was found 0.8 seconds before the sentence was over, and at the latest 0.9 seconds after it.
- The second process had about 100 MB while it recognized something. It ends after a minute in which nobody spoke.

The test `how_often_the_name_is_heard_in_recordings` in `wake.rs` prints these numbers. The recordings are not in the repository.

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
- Another name.
- Orders in the same breath while music plays. For that, openctrl has to take its own computer's sound out of the recording.
