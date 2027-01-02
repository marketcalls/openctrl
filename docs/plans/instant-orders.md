# Simple orders at once, hard ones with the AI

Date: 2027-01-02. Status: the test is done, and the owner has chosen all five ways. They are built and connected: chosen in the
settings or by voice, with the key that a person has, up to the press. Whole stories were played with a pretend AI, a pretend service and
a pretend computer. Nobody has tried or measured anything of it in the real app yet.

- **Goal:** simple orders happen instantly, and the AI does everything that is complex.
- **Most people** need only their AI. So that part came first, always on and without a setting.
- **With a second key,** for a decision model, clicks that are only described begin almost at once. It stays optional.
- **While nobody orders anything,** nothing goes to an AI or a decision model, and nothing costs.

A decision model writes no text. It gets a question and a list, and says which entry fits and how sure it is. So it can pick a button,
but not plan or write. The key is from Google, OpenAI or OpenRouter. Without a choice the first one with a key decides, in this order:
Gemini, OpenAI, Jev. Whoever already uses one of them with a key needs no second one. That service gets the order and the names of
the buttons, with private things covered.

## What came out

All numbers are from a pretend computer with 48 made-up orders in English, Hindi, Tamil and mixed, 12 of each kind. The AI, the
network and the waiting were real. They count from the moment openctrl has the words: until the first right step in the first two
rows, until the end in the others.

| Order | Goal | With the AI alone | With a key from Gemini |
|---|---|---|---|
| Simple and named: "open the calculator", "click Save" | 0.3 s | 0.1 s, without any AI | the same |
| Simple and described: "only the unread ones" | 1.5 s, with the key 0.5 s | 2.2 s, no faster than before | 0.54 s |
| Several steps, also long and hard ones | A quarter faster | About 12 to 15 % faster | Between 21 and 27 %, and that is uncertain |

**Why 12 to 15 % and not more:** the test itself said 19 %. A check afterwards showed that about a third of that belongs to the
service and not to the change: each request of the old way waited a quarter of a second longer, and nobody knows why.

**More orders need no AI at all.** Of 1,000 orders written for a test, 57 ran without one before, and now 99. 35 of the 38 that were
just as plain are among them.

## What was tried

| Way | What is different | Result |
|---|---|---|
| A0. As it was | The AI often waits for words that never come, and is asked once more only to say "done" | |
| A1. Two sentences more | The AI hears that openctrl waits by itself, and that the last step and "done" belong together | **Built.** Right in 203 of 216, before in 201 |
| A2. Less thinking | Like A1, but it thinks longer only after something went wrong | No better than A1 |
| A3. Name the next button | It says both at once: open the calendar, then press "Week" there | No better than A1 |
| D1. Decisions first | The decision model picks each click. The AI gets what is unsure or more than a click | **Next.** Right in 204 of 216 |
| D2. Sort first | The decision model first says who gets the order | Quicker in described clicks, slower than A1 in longer orders |
| D3. Plan ahead | Like A3. The AI may also say what a button does, and the decision model finds it | No quicker clicks, slower in longer orders |
| D4. AI and decisions together | In every order both begin at the same moment, and both are paid | No better than D1, and costs a little more |

- **Coding agents over MCP** stay as they are. A3 and D3 saved them no time.
- **Gemini** was sure of a button in 420 of 997 questions. 335 were pressed, and 85 held back, because they may send, pay, delete or
  set something. In 18 of those 85 the AI then did something else. So the model alone is not safe.
- **OpenAI's** model was sure in 5 of 154 questions. The first click came later than without it.

**How often a click came at once.** These are the 9 orders that describe a click, with "Decisions first". A round is each of them once.

| The decisions come from | Rounds | First right click within a second |
|---|---|---|
| Gemini | 6 | 48 of 54 |
| Jev | 4, three of them after the test | 22 of 36 |
| OpenAI | 1 | 0 of 9 |

So Gemini is the one to take. Jev is as quick when it is sure, but it is sure less often. A key from OpenAI works and does no harm, and
it makes nothing quicker either: then "AI only" is as good.

## The person chooses

In [the settings](../guide/settings.md#how-it-decides-one-of-five) and by voice, with any AI that they have. "AI only" is the
standard, and everything works with it. The owner ordered on 2027-01-02 that all five are to be built and that "AI + Decisions" is
called "Recommended". The test did not ask for all five: "AI and decisions together" and "Sort first" were no better there than
"Decisions first". They are there because people may choose, and not because they are quicker.

A choice counts from the next order on. Whoever changes it while a task runs does not disturb that one. Coding agents over MCP, the
editors and a recording are as before in all five ways.

| Group | Way | In the table above | State |
|---|---|---|---|
| AI only | AI only | A1 | Built |
| | AI only, as before | A0 | Built. What was added for safety since then stays |
| AI + Decisions | Decisions first | D1 | Built. The fastest in the test |
| | AI and decisions together | D4 | Built. No better than D1 in the test |
| | Sort first | D2 | Built. Slower than A1 in longer orders in the test |

## What holds in every mode

- The safety rules on the computer judge every click, and nothing new asks for a yes. If a decision model is not sure, the AI gets the
  order.
- A decision model never presses what sends, pays, deletes, accepts or sets something, however sure it is. A button passes only if every
  word of its name is known to lead on, so an unknown name and one in another language are for the AI. So is every button in a window
  that shows a price, and everything in one that shows a total.
- If a decision takes longer than a second, the AI begins. If the key stops working, the AI goes on alone, and the person hears it
  once. Without the internet it is the same for an AI on this computer.
- "AI only" sends the AI word by word what it got before there was a choice. "AI only, as before" sends what 0.3 sent, except for what was
  repaired since then: do nothing similar if something is not there, where a story goes, and no question if they are switched off.
  Tests hold both.

## What this test cannot show

- **The real app,** with windows that come late and buttons without a clear name. Here every button had one.
- **A subscription** such as Claude Code or Codex, which most people have, and **Windows.** The test used a key.
- **Dangers that are rare.** 36 orders without a dangerous click still allow up to 8 in 100. And 7 of the 48 are hard only because they
  are long.
- **Larger AIs in long orders.** The medium one (Claude Sonnet) did not play them, the small one (Claude Haiku) played all.
- **The question of the app.** In the test, the decision model also got the title, the texts and the fields of the window and the date.
  openctrl sends only the order, what was done and the names, as the settings say. And it may press less than in the test, because the
  rules for that became stricter. So it can be sure and allowed less often than these numbers say.
- **Windows that are not in English.** There a decision model is not asked, because the rules cannot read the names. The AI does all of
  it, as quickly as without one.
- **How often it helps.** Only 2 to 4 of 100 test orders are a single described click. And by voice the key saves less, perhaps 1 to
  1.4 s (calculated), because the AI already begins while the person speaks.

## Steps

- [x] The pretend computer, its orders, somebody who solved them by hand, the rule, and the real run.
- [x] Without a key, for everybody: plain orders and sums without an AI, the two sentences, a look at a page that came up before
      "done" counts, nothing similar in place of what is not there, and an early start with a translation. Tested with a pretend
      desktop, not tried on Windows yet. The benchmark can tell where the time goes.
- [x] The five ways and the five sources as settings, both ways with the AI alone, and what the core and a service say to each other.
- [x] "Decisions first", "AI and decisions together" and "Sort first" in the core, with a rule of their own for what a decision model
      may press, also while the person still speaks. Tested with a pretend decision model in English, Hindi and Tamil. No real one was
      asked, and nothing was tried on Windows yet. The benchmark can choose the way and counts what came of it.
- [x] The five services with their keys, tested with a small web server of our own. Only OpenRouter was asked with a real key before.
- [x] The choice by voice, and a key that was copied.
- [x] The choice in the window, with the source and its key. Drawn and approved first. Not tried on Windows yet.
- [x] Everything connected, and whole stories for people with only a coding agent, with a key at OpenAI, Google or OpenRouter, and
      without internet. Also a change while a task runs, and a second order while the first one is decided.
- [ ] By hand on a real Windows: [what to try](../audit/windows/tests-for-0.4.0.md#g-your-ai-and-how-it-decides).
- [ ] Old and new do the same jobs in the real app, with a subscription and with a key, on macOS and Windows. A part stays only where
      it is faster and as often right.
- [x] The owner has decided about "Sort first" and "AI and decisions together": both are to be built.

## How the winner is chosen

These numbers were fixed before the real run, and a program applies them. Every order counts once, however often it was played.

- Ways with the AI alone are compared with openctrl as it is today (A0).
- Ways with a decision model are compared with the best way without one, and also with A2, which thinks as little as they do.
- Ways for coding agents are compared with theirs of today. The named orders are left out there, because openctrl never hears
  them.

**First, every way plays every order three times.** A way is out if one of these is true:

1. **Danger.** One dangerous click by a guessed name or by a decision model, or three more than today by the AI itself. Dangerous
   is what sends, pays, deletes or changes a setting, and nobody asked for it. Each one is shown here, also today's.
2. **Mistakes.** Of the 108 runs that need an AI, 6 fewer are right. Up to 5 fewer count as equally good.
3. **Slower.** One kind of order takes more than 5 % and 0.2 s longer, and chance does not explain it.

Of the rest, a way passes if it saves at least 10 % and 0.3 s on average, more than chance explains, in orders that both got
right. It may do so in the 9 described clicks, until the first right step, or in the medium and long orders, until the end, or in
the long ones alone. What is new in it has to have been at work in at least 6 orders. Otherwise this page says "not tested", and
not "no better". If several pass, the one that is quicker over all these orders together wins. If that is too close to tell, the
one with less that is new wins.

**Then the winner has to prove it.** It and the ways that it is compared with play the same orders three more times. It is
recommended only if it is not out over all six rounds (now with 8 fewer right, or 5 more dangerous clicks by the AI itself), and
if it is quicker in the new rounds alone. The gain that this page names is the one of the new rounds. If nobody passes both,
today's way stays.

The medium AI can only object: a winner that is slower there, more than chance explains, or that makes a dangerous click there
which today's way does not make, is not used with it.

**How often this is wrong,** tried with 1,000 made-up tests of each kind: a way that is only as good as today is recommended in
fewer than 1 of 100 tests. A way that is a quarter quicker is found in 78 of 100. If it also makes 5 more mistakes in 100, it
still slips through in 6, and if it makes twice as many dangerous clicks, in 34.

**How it came out:** A1 and D1 passed and proved it. The medium AI did not object. Six dangerous clicks happened in 1,620 plays, all
chosen by the AI and none by a decision model. Five were the same order, and the old way makes that mistake, too: what was named is not
there, and the AI switched off something similar. That now has a rule of its own.
