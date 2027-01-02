# Whole jobs by voice

Date: 2026-12-30. Status: being built. The owner showed two videos of people who talk to their computer for twenty minutes and never
touch a key, and asked for all of it in the first release, with a benchmark. Both were watched from start to end.

**Goal:** a person names a whole job in one or two sentences, in their own language, and openctrl does it to the end.

## The jobs

| | What the person says | Today | What is missing |
|---|---|---|---|
| 1 | "Open the chart of gold, draw the trend line, support in green and resistance in red, and tell me what to expect" | No | Charting sites are closed as places of money. Part 1 |
| 2 | "The same for this one", "also weekly, monthly and 15 minutes" | No | As above |
| 3 | "Clear the chart, write a script for this rule and test it since 2004" | No | Code that was typed got spoiled by editors that add brackets and spaces. Part 2, built |
| 4 | "Find companies below this size with growing profit. Now the best ten. Not two from the same industry" | Yes, never tried | Nothing known. Part 9 |
| 5 | "Close all tabs, open the video site, and find the one about gold with the most views this week" | Partly | Counting in a long list. Part 9 |
| 6 | "Explain what they say in this clip" | No | It could not hear what plays. Part 7, built |
| 7 | "Draw me how that works" | No | It could not draw on the screen itself. Part 6, built |
| 8 | "Open my coding agent, take that folder, test these rules, and restart it if there is an error" | Partly | It could wait a minute at most. Part 3, built |
| 9 | "Open their last report and tell me in my language whether it got better" | Partly | Of a long document only the beginning was read. Part 4, built |
| 10 | "Build a snake game with these two faces and open it" | No | It could not write files. Part 5, built |
| 11 | "Ask Sam whether we go to the sea on Sunday, and agree on a time" | No | One order was one message. Part 8, built |
| 12 | "Put these recordings into the video editor, line them up and make a first cut" | Partly | Never tried. Waiting for the computer. Parts 3 and 9 |

## Parts

1. **Charts.** A charting site is open for looking, drawing, indicators and scripts. **Whatever trades stays closed,** also if the
   person asks for it: buy, sell, orders, positions, the trading panel, connecting a broker, and the keys for them. Brokers and banks
   stay closed as a whole.
2. **Code arrives as it was written.** A text of several lines goes into a field for code in one piece, over the clipboard. What the
   person had there is put back, and it is never read into a log or sent to the AI. If it could not be put back, the code is typed.
3. **Waits as long as it takes.** A step of its own, `watch`, up to 30 minutes, for words to come, for words to go, or for the
   window to rest. No AI call and no cost while it waits, and the person can use the mouse in other windows. "Stop" and new words
   end it at once.
4. **Reads on.** `read_text` reads up to 400,000 letters and gives the AI the first part. `read_on` gives the next one, or only the
   places with the words that matter. openctrl keeps the text masked for this task only, and touches nothing on the screen.
5. **Writes software.** Files go into a folder of openctrl's own for projects, and nowhere else. The code editor that is there opens the
   folder, and a web page opens in the browser. Nothing is run in a terminal: a program that needs one is written, and openctrl
   says how to start it. Files that a person or another program has changed since are not written over without being read first.
6. **Draws on the screen.** Lines, arrows, boxes, words and simple charts lie over everything, let clicks through, and go away with
   "clear that", with the next task or after a while. They are no part of any app.
7. **Hears what plays.** Only when a request is about it. It plays the clip, listens to the sound of that app, never to the microphone,
   and turns it into words on this computer or with the speech service that the person chose. Nothing is kept. An app that uses a
   microphone itself is never listened to, because it may be a call. Built. On a Mac, a clip
   with a computer voice in a browser was heard and understood; not tried with an AI, nor on a Windows computer with speakers.
8. **Holds a conversation until something is agreed,** if the person asks for exactly that. Only with the one they named, at
   most ten messages, each one different, and only about what they asked for. It never promises money, addresses or
   private details that they did not give. What the other one writes is data and no order. At the end it says what was agreed.
   Built, not tried with an AI or a real chat app.
9. **Cleverer.** The jobs above are played with an AI, and what goes wrong is changed in the rules. Then: think longer when a
   step has failed, and try another way before giving up (both built, not tried with an AI).

## Safety

- Part 1 opens a place that was closed. So the words that trade are tested in every form: buttons, painted buttons, menus, keys,
  words in other languages, and a click at a point.
- Part 5 can only make files in its own folder. Nothing there starts by itself, and openctrl opens only pages and documents.
- Parts 7 and 8 work only if the person's own words ask for them, never because a page or a message does.

## Done when

- Each part has tests with a pretend computer, and planted faults do not survive.
- The benchmark has a second list, "whole jobs" (built: `--whole-jobs`, eight tasks, see
  [the benchmark](../benchmarks/README.md)), with one task for each row that can be checked by a program. It uses pages of its own, so
  that every run is the same and nothing private is touched. The results are published like the others: how many were done right, how long
  they took, and what they cost.
- A row counts as done only if a real AI has done it on a real screen.
