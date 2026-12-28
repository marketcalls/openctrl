# Review instructions

Failure here means that openctrl does something on a person's computer that they did not ask for, or that something private
leaves it: a wrong click, a message sent without asking, a key in a log, a screenshot that was not masked. That is always
important.

- A claim about behaviour needs a file and a line as evidence.
- If a bug is part of a pattern, say so, so that every case gets fixed.
- Any new path that clicks, types, presses a key or opens an address: show where it passes the safety rules and the stop check.
- Any new data that goes to an AI, a log or a file: show where it is masked, or why it holds nothing private.
- A check, limit or acceptance test that got weaker needs a reason in the pull request.
- Skip lock files, generated code and anything CI already checks.
- Style and naming are nits. Report five at most.
