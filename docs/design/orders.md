# What the owner has ordered, and what holds it

How openctrl has to behave, from the owner's own use. The orders themselves are in [CLAUDE.md](../../CLAUDE.md), under the same names.
This page says for each one which tests hold it, so that no release loses it again.

- **The check** (`scripts/check.sh`) fails if a test that is named here is gone or switched off, or if an order stands only on one of
  the two pages.
- **No release is built** while a row says "open": `scripts/release-ready.sh` stops it. Only the owner can move a row to a later
  version. Then it says "not before" with that version and the day on which they said so.
- **A test cannot prove everything.** It works with a pretend computer. What only a real one can show is in
  [what to try on Windows](../audit/windows/tests-for-0.4.0.md).

| Order | What exactly | Held by |
|---|---|---|
| Hands-free from start to end | Every job can be begun, corrected, stopped and finished by voice alone | open |
| Hands-free from start to end | Every job can be done over MCP alone | open |
| No confirmations | What the person ordered is done without a question | `whoever_wants_no_questions_gets_what_they_ordered_and_nothing_else` |
| No confirmations | A coding agent over MCP is asked about nothing | `without_questions_an_agent_begins_at_once_and_is_asked_about_nothing`, `without_questions_an_agent_is_not_asked_about_either` |
| No confirmations | The AI never asks whether to paste, go on or how to proceed, in any wording | open |
| No confirmations | YOLO mode is the standard: no question, and no stop before the work is done | open |
| No confirmations | Safe mode asks once before it sends, pays, deletes or changes access, also for a coding agent, and takes the answer by voice | open |
| No confirmations | The person changes between both modes by voice. A coding agent, a page or a file never can | open |
| The mouse never pauses the work | A movement, a click or the wheel neither pauses nor ends a task, and nothing lands in the wrong place because of it | open |
| It goes on by itself | Something in the way does not end a task | `a_task_goes_on_as_soon_as_nothing_is_in_the_way`, `a_task_waits_while_the_computer_is_locked_and_then_goes_on` |
| It goes on by itself | A long job has no end before its work is done | `a_whole_job_goes_on_where_a_task_would_be_stopped` |
| It goes on by itself | After a way that failed, it takes another one before it gives up | open |
| What was ordered gets made in the app | A very long text goes into the document, part by part | open |
| What was ordered gets made in the app | A presentation is made from start to end | open |
| The bar can be moved | With the mouse on Windows, also to another display | open |
| Everything can be taken back and done again | Several steps back and forward, by voice, by mouse and over MCP | open |
| Both systems do the same | What was not tried on Windows is named | open |
| Simple orders at once | Plain and named orders run without an AI | open |
| Simple orders at once | Everything complex goes to the AI, and so does whatever is in doubt | open |
| Simple orders at once | Everything works with the AI alone, and a decision model only adds speed | open |
| Simple orders at once | The person chooses one of four modes, also by voice. "AI only" is the standard, and only a measured mode is called "Recommended" | open |
| Simple orders at once | Decision models stand in the order Gemini, OpenAI, Jev, and Gemini is chosen at first | open |
| Simple orders at once | While nobody orders anything, nothing goes to an AI or a decision model, and nothing costs | open |
