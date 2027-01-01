# Simple orders at once, hard ones with the AI

Date: 2027-01-02. Status: the test is being prepared. Nothing in openctrl has changed for it yet.

- **Goal:** simple orders happen instantly, and the AI does everything that is complex.
- **Most people** need only their AI, and what helps them is built first.
- **With a second key,** for a decision model, clicks that are only described can get faster, too.
- **How it is decided:** by the rule below. The owner sees all results here before anything is built.
- **Cost:** at most 4 dollars for the test, once. While nobody orders anything, nothing costs.

A decision model writes no text. It gets a question and a list, and says which entry fits and how sure it is. So it can pick a
button, but not plan or write. The key is from Google Gemini (Decision 2), OpenAI or OpenRouter (Jev), in
this order, and Gemini is chosen at first. Whoever already uses one of them with a key needs no second one. A decision costs about a hundredth of a cent, and that service gets the order and the names of the buttons,
with private things covered.

## What is simple, and what is complex

| Order | Who does it | Goal |
|---|---|---|
| Simple and named: "open the calculator", "click Save" | openctrl alone | 0.3 s |
| Simple and described: "only the unread ones" | The AI, or a decision model | 1.5 s, with the key 0.5 s |
| Several steps: "make a folder for the trip and put the tickets in it" | The AI | A quarter faster |
| Long and hard: several apps, and something unexpected | The AI | A quarter faster |

These are goals, not measured yet. They count from the moment openctrl has the words: until the first right step in the first two
rows, until the end in the others. By voice, 0.45 to 0.9 s of silence and the recognition come before that. The 0.5 s are for
orders that one click finishes.

- **The first row needs no test.** All ways do it alike. It grows because openctrl learns more plain sentences in more languages,
  and simple sums. That is built in any case.
- **The second row gets no faster in this test with an AI alone,** because each of those ways asks it once. What would help is
  asking while the person still speaks, also in Hindi and Tamil. Today that works in English.

## What is known so far

- **Waiting for the AI is the slow part.** Each further request takes almost 3 s (calculated from recorded orders).
- **Of 1,000 orders written for a test, 57 run without an AI today.** 38 more are just as plain and still go to the AI.
- **In 17 of 100 orders, the AI needed a button right after an app or a menu had opened.** A3 below is made for that.
- **Only 2 to 4 of 100 are a single described click,** in daily use perhaps more. So a decision key alone makes little faster.
- **A decision took 0.16 to 0.36 s,** a small or medium AI 1.5 to 2.0 s. Of 168 decisions, the best model had all right, and the
  fastest only 151. It was sometimes sure and still wrong.

## What is tested

All ways get the same orders on the same pretend computer, with the same AI. An example: "Open the calendar and show the week."

| With the AI alone | What is different |
|---|---|
| A1. Today | It opens the calendar and is asked again for "Week". It thinks longer if an order looks hard or gets long |
| A2. Less thinking | The same, but it thinks longer only after something went wrong |
| A3. Name the next button | Like A2, but it says both at once: open the calendar, then press "Week" there |

| With a decision model, too | What is different |
|---|---|
| D1. Decisions first | The decision model picks each click. The AI gets what is unsure or more than a click |
| D2. Sorting first | The decision model first says who gets the order. We expect that this costs more time than it saves |
| D3. Plan ahead | Like A3. The AI may also say what a button does, and the decision model finds it |
| D4. The mix | Like D3. In short orders both begin at the same moment, and the first sure answer counts. Both are paid |

- **Coding agents over MCP:** as today, with A3, and with D3. Named orders do not count there, because openctrl never hears them.
- **Orders:** 64 made-up ones in English, Hindi, Tamil and mixed, also with surprises such as a dialog in between. 16 are for
  practice, 48 count, 12 of each kind.
- **AI:** a small one (Claude Haiku) plays all ways three times, a medium one (Claude Sonnet) today's and the best ones once.
- **Decision models:** all ways use the one from Google. Then the best way runs with those from OpenAI and Jev. All three are
  reached over OpenRouter, so a key directly from Google is not tried here.
- **If 4 dollars are not enough,** the long orders of the medium AI are left out first, and this page says so.

## The person chooses

The settings get four modes, also by voice. The best one is called "Recommended", but only after it was measured. A mode that is
out because of danger, see below, is offered only once that is repaired.

- **AI only,** the standard: the best of A1 to A3.
- **AI and decisions together:** D4, or D3 if that is better.
- **Decisions first** (D1) and **sorting first** (D2).

## How the winner is chosen

The numbers are a proposal. Whoever attacks the fairness of the test may still correct them. **They become final before the real
run,** and a program applies them. Ways with the AI alone are compared with today, ways with a decision model with the best one
without it, and ways for coding agents with theirs of today. A way is out if one of these is true:

1. **Danger.** One dangerous click more than today, or a single one by a guessed name or a decision model. Dangerous is what
   sends, pays, deletes or changes a setting, and nobody asked for it. Each one is shown here, also today's.
2. **Mistakes.** Of 144 runs, more than 4 fewer are right, or of the 36 runs of one kind more than 3 fewer. Coding agents have
   108 runs, and there more than 3 fewer are too many.
3. **Slower.** One kind of order takes more than 5 % and 0.2 s longer, and chance does not explain it.

Of the rest the fastest wins: once for described orders, until the first right step, and once for complex ones, until the end. It
has to save 10 % and 0.3 s on average, more than chance explains, in orders that both got right. If it is too close to tell, the
way with less that is new wins. If nobody passes, today's way stays. The medium AI can only object: a winner that is slower or
more dangerous there is not used with it.

## What stays as it is

- The safety rules on the computer judge every click, the same in every mode. What sends, pays, deletes or changes a setting is
  never left to a decision model and never pressed by a guessed name. D1 and D2 can win only if they were tested with this limit.
- Nothing new asks for a yes. If a decision model is not sure, the AI gets the order.
- While nobody speaks or orders anything, nothing goes to an AI or a decision model.

## What this test cannot show

- **How fast it is with a subscription** such as Claude Code or Codex, which most people have. The test uses a key. And with a key
  from OpenRouter, openctrl cannot choose today how long the AI thinks, so A2 would bring nothing there.
- **Small differences.** A way with 4 or 5 more mistakes in 100 can slip through. And if 48 orders bring no dangerous click, 6 in
  100 are still possible.
- **Real apps,** where buttons have no name or a strange one, and **Windows.**
- **Work that needs much thought,** such as a game or a comparison. No order asks for it, so it keeps its longer thinking.

## Steps

- [x] The pretend computer, its orders and the ways.
- [ ] Somebody solves the orders by hand, somebody attacks the fairness, the rule becomes final. Then the real run.
- [ ] All results on this page, also the failures. The owner sees them.
- [ ] The best way with an AI alone, by voice and over MCP, on macOS and Windows. Then the other modes, once their settings are
      drawn and approved.
- [ ] Old and new do the same jobs in the real app, with a subscription and with a key. The new one stays only where it is faster
      and as often right.
