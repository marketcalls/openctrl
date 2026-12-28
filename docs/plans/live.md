# Talking while it works

Date: 2026-12-28. Status: part 1 is being built. The owner asked for this after seeing a computer assistant that a person just
talks to. It changes one earlier decision: hands-free listening was planned for after 0.1.

**Goal:** a person talks, openctrl acts, and they can correct it at any moment without touching a key.

## Where openctrl stands

| What makes such an assistant feel alive | Today | Part |
|---|---|---|
| Starts by itself when the person has finished speaking | Yes, when the keys go up | done |
| Simple commands, such as opening a site, run at once | Yes, on the computer, without AI | done |
| Can be corrected while it works | No. The keys do nothing during a task | 1 |
| "Stop" works by voice | No. Esc twice, or the button | 1 |
| Listens without a key being held, for as long as the person wants | No | 2 |
| Only a small sign on the screen while it works | Nearly. The bar can be smaller | 3 |
| Shows where it is about to press, with a pointer of its own | No | 3 |
| Writes and draws on the screen to explain something | No | 3 |
| Sees the screen all the time | It reads the controls after every step, and gets no video | see below |

## What stays different, on purpose

- **No video.** openctrl reads the list of controls, which is exact and small. One AI call carries many steps, and each step runs
  as soon as it arrives. That works with any model, and should cost far less than video. Both are claims until they are measured.
- **Speech stays on the computer.** Only the words go to the AI, never the sound.
- **A yes to sending, paying or deleting is never given by voice.** A video that plays in the room could say it, too.
- **Hands-free is something the person turns on,** and they can always see that it listens.

## Parts

Each part is useful without the next one, and goes to the owner to try.

1. **Speak during a task.** Hold the same keys while openctrl works.
   - The words go to the running task. It ends the step under way, drops the rest of its plan, and asks the AI again with them.
   - "Stop", "stop it" or "cancel", and nothing else in the sentence, stops at once and without the AI.
   - A question that takes words is answered by voice. A question about safety is not.
   - Done when: tests with a fake desktop show that no step of the old plan runs after the new words.
2. **Hands-free.** A tap on the keys opens the bar, and it listens until the person closes it.
   - A pause ends a sentence. Its length is chosen with real recordings: too short cuts people off, too long feels slow.
   - In silence nothing is computed. After a minute of silence it stops listening, and the memory comes back a minute later.
   - A switch under Speech turns it off. It is only there after the person has loaded what speech needs.
   - Done when: the recordings give the right sentences, and silence costs less than 1 % of the processor.
3. **On the screen.** A small sign instead of the bar, a pointer of its own, notes and arrows. The owner sees pictures first.
4. **Numbers.** The benchmark with a real AI: time to the first action, time for the whole task, correct tasks, cost. Until then
   nobody says that openctrl is as fast.
