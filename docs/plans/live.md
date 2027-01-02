# Talking while it works

Date: 2026-12-29. Status: parts 1 and 2 are built, part 3 waits for the owner's choice of a look. The owner asked for this after
seeing a computer assistant that a person just talks to. It changes one earlier decision: hands-free listening was planned for
after 0.1.

**Goal:** a person talks, openctrl acts, and they can correct it at any moment without touching a key.

## Where openctrl stands

| What makes such an assistant feel alive | Today | Part |
|---|---|---|
| Starts by itself when the person has finished speaking | Yes, when the keys go up or after a short silence | done |
| Begins before the sentence is over | Yes: opens what is said first, and the AI thinks ahead. See [Beginning while the person still speaks](while-you-speak.md) | done |
| Simple commands, such as opening a site, run at once | Yes, on the computer, without AI | done |
| Can be corrected while it works | Yes, with the keys or hands-free | done |
| Clicks, keys and typing work by voice at once | Yes, without AI. See [Without keyboard and mouse](hands-free.md) | done |
| "Stop" works by voice | Yes, in English, and always with Esc twice or the button | done |
| Listens without a key being held, for as long as the person wants | Yes, as soon as the bar opens | done |
| Stays out of the way when it is done | Yes. Answers and results leave by themselves, without a button to press | done |
| Only a small sign on the screen while it works | Nearly. The bar can be smaller | 3 |
| Shows where it is about to press, with a pointer of its own | No | 3 |
| Puts its answer next to what it is about, with a frame around that | Yes, if the AI names the control | 3 |
| Goes on from what was said before: "18 - 23", then "add 11 to that" | Yes, for an hour and twelve commands. "Forget that" begins anew | done |
| Draws on the screen to explain something | No | 3 |
| Sees the screen all the time | It reads the controls after every step, and gets no video | see below |

## What stays different, on purpose

- **No video.** openctrl reads the list of controls, which is exact and small. One AI call carries many steps, and each step runs
  as soon as it arrives. That works with any model, and should cost far less than video. Both are claims until they are measured.
- **Speech stays on the computer.** Only the words go to the AI, never the sound.
- **A yes to sending, paying or deleting needs a number that only the question shows,** such as "yes 47". A video that plays in the
  room could say yes, but it cannot see the number. After two wrong ones only a hand can say yes. The owner wants to work without
  keyboard and mouse, so on 2026-12-29 this took the place of "never by voice". Since 2027-01-02 a clear "yes" is enough while the
  computer plays no sound, as the approved drawing of safe mode says.
- **It listens only while the bar is open,** after the person has allowed the microphone, and they can always see that it
  listens. The owner decided on 2026-12-29 that nobody has to turn this on.

## Parts

Each part is useful without the next one, and goes to the owner to try.

1. **Speak during a task.** Hold the same keys while openctrl works.
   - The words go to the running task. It ends the step under way, drops the rest of its plan, and asks the AI again with them.
   - "Stop", "stop it" or "cancel", and nothing else in the sentence, stops at once and without the AI.
   - A question that takes words is answered by voice. A question about safety is not.
   - Done when: tests with a fake desktop show that no step of the old plan runs after the new words.
2. **Hands-free.** A click on the microphone in the bar, and it listens until the next click or until the bar closes.
   - A pause of 0.9 s ends a sentence, and 2 s after a word like "and" or "don't". What follows still belongs to it. Too short cuts
     people off, too long feels slow. It is 0.45 s after a whole command that can do no harm, such as "scroll down", and 0.6 s after
     four words or more that send, pay, delete or change nothing for good.
   - While the computer plays sound itself, a video could give commands. So only a few words count, and only if nothing else is
     said: stop, wait, pause, play, louder, quieter, mute, unmute, next, and a yes with the number that the question shows, also
     "stop the music", "pause the video" and "गाना बंद करो". None of
     them does harm if the video said it. The bar tells which ones count now, that a quiet moment is best, and that
     the keys that are held always work.
   - After such a "wait" the task goes on with a click on Resume, or with "go on" once it is quiet. A video could say that, too.
   - A short sound, such as that of a new message, takes no sentence away that the person has already begun.
   - Only what is over within four seconds is recognized then, so a song or a film that talks on costs nothing.
   - While another app uses a microphone, such as for a call, the person talks to somebody else. Then only "stop" counts, and only
     if a task runs or asks. Otherwise nothing is even recognized. The bar says so. A Mac tells which app records since macOS 14.2.
   - A tool that always records, for example to remove noise, makes hands-free useless as long as it does. The way out is to hold
     the keys, or to choose another microphone. The part of macOS that waits for its own wake word does not count.
   - It does not know headphones yet. Neither system says for certain where the sound goes: a loudspeaker with a cable or with
     Bluetooth can look like headphones.
   - Typing, closing the bar or holding the keys ends it.
   - In silence nothing is computed. After a minute without a word it stops listening, and the memory comes back a minute later.
     The minute begins again with every word, and when a task ends, so that there is time to read. While a video or a call goes on,
     no minute runs.
   - "That's all" during a task ends the listening with the task, because the task may still ask something. "Stop listening" ends
     it at once.
   - The words on the button of a card that is shown press that button, such as "open the settings".
   - If a sentence gets lost, because the speech service cannot be reached or the recognition breaks off, the bar says so and goes
     on listening. After three in a row it stops and says why. While a task runs it goes on listening, or nobody could say
     "stop" any more. Only a wrong key, no credit or a model that does not load ends it then, and the bar says that Esc twice still
     stops the task. If the same happens beside a film or in a call, the bar says that it does not even hear "stop".
   - It listens as soon as the bar opens, unless a switch under Speech is off. Speech comes with the app since 2026-12-30. So
     whoever has not allowed the microphone yet, and has loaded nothing for speech, is not asked by the bar. A click on its
     microphone asks.
   - Done when: the recordings give the right sentences, and silence costs less than 1 % of the processor.
   - Measured on 2026-12-29 with 14 recordings of computer voices and the real recognition, on a Mac: all 14 were cut in the right
     place, and each command started about 1.2 s after its last word. Still open: real people, and the processor in silence.
3. **On the screen.** A small sign instead of the bar, a pointer of its own, notes and arrows. The owner sees pictures first.
   - Built: notes. The AI names the control that shows the answer or that the person looks for. openctrl looks that control up again
     and puts a frame around it and the answer beside it. Clicks go through the frame. It leaves at the next click, scroll or key,
     and the note a moment later. An answer over 200 characters, or without room beside the control, stays in the bar.
   - Open: the sign, the pointer, arrows, and a try on a real screen with a real AI.
4. **Numbers.** The benchmark with a real AI: time to the first action, time for the whole task, correct tasks, cost. Until then
   nobody says that openctrl is as fast.
