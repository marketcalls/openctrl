# Beginning while the person still speaks

Date: 2026-12-30. Status: built and tested with a pretend computer. Not measured on a real one yet. The owner asked for this after
seeing an assistant that opens the browser in the middle of the sentence: openctrl waited until everything was said, and only then
began to look and to think.

**Goal:** the first thing happens while the person still speaks, and the rest right after the last word. Nothing that cannot be
taken back happens before the sentence is over.

## Where the time goes today

| After the last word | Time |
|---|---|
| Silence that ends the sentence | 0.9 s |
| The last words from the recognition | about 0.3 s |
| Looking at the screen | 0.1 to 0.3 s |
| The first step of the AI | not measured yet, often 1 s and more |

All of that comes one after the other. Most of it can happen at the same time.

## What changes

1. **Opens at once what is said first.** "Open the browser and look for …" opens the browser as soon as "and look" is heard. Only
   apps and addresses at the very beginning, only if something else follows, and each only once. "And" can also belong to the name
   of an app, so openctrl compares it with the apps that are there. The AI hears that it is open already, and a remembered task
   does not open it again. If the person then says something else, an app too many is open, and nothing else has happened. If it
   does not open, the task begins as if nothing had been tried.
2. **Thinks ahead.** At a short pause (0.25 s) openctrl looks at the screen and sends the words so far to the AI. If the person
   goes on, that is thrown away. If the sentence ends with the same words **and** the screen is still the same, the answer that is
   already on its way is used. Otherwise it is asked again.
   - Until the sentence is over, this work can only read. Its desktop refuses every click, key and text, and it cannot ask the
     person, learn, forget or change anything.
   - It is used only if the whole request would be the same, letter by letter, except for a full stop, commas and capitals of what
     was said. So the numbers of the controls fit, and nothing is decided on an old screen. With a "no", "not", "don't" or "stop"
     in the words, commas count too.
   - Every step still goes through the safety rules and the real words of the person.
   - What is thrown away costs money too, and counts for the limit of the day. At most two for each sentence.
   - The words so far go to the AI at such a pause, with everything private masked as always. Whoever then says "never mind" has
     sent them already.
   - A request with a picture is not sent early, and nothing is sent for a remembered task or for what needs no AI.
3. **Ends the sentence sooner, where that is safe.** 0.45 s after a whole command that needs no AI, such as "scroll down". 0.6 s after
   four words or more. Still 0.9 s after less, or if the words order something that sends, pays, deletes or submits. Still 2 s after a
   word like "and". Whatever is said later goes to the running task, as before.

## What stays

- Stop works the whole time. The answer of the AI is ended with it.
- With a film playing or during a call, nothing begins early.
- In another language than English, the words reach the AI with their translation, which comes only at the end. So for now part 2
  helps with English only. openctrl notices that after the first sentence. Parts 1 and 3 help as far as the words are understood
  on this computer.
- While a task runs, asks something or an app opens, and after a text that may go on, nothing begins early.

## Tests

With a pretend computer: what is opened when, that nothing is pressed before the end, that a changed word or a changed screen is
asked anew, that every early request is paid for once, and the lengths of the pauses. Then on a real Mac with a real AI and computer
voices: the time from the last word to the first step, before and after. Only those numbers are published.
