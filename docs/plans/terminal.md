# Working in terminals

Date: 2026-12-31. Status: in work. The owner wants to run commands and their coding agent in a terminal by voice, on the Mac and on
Windows, also in the terminal of a code editor. First they agreed to "only your own words". After trying 0.1.0 they asked for full
access, without a question.

## What done means

1. "Open the terminal and start Claude" opens a terminal, types the command and presses Return.
2. "Check pull request 12 and tell me if CI is green" writes that to the coding agent in the terminal, waits until it has finished,
   and says the answer.
3. "List the files in my downloads folder in the terminal" works without a coding agent: openctrl finds the command itself.
4. The same in the terminal of a code editor.
5. Nothing asks, unless somebody chose safe mode. Then deleting and publishing ask.

## The rules

| What | For the person | For a coding agent over MCP |
|---|---|---|
| Typing and pressing keys in a terminal, a console, the Run window | Goes | Never, as before. It could answer its own questions there |
| A command that deletes, uninstalls, publishes, ends or switches off something | Only if they ordered that, like everywhere else | Never |
| A command after openctrl read a text from somebody else, such as a web page | Only if they spoke of running something, of a terminal or of the coding agent | Never |
| A command that reads passwords, or changes openctrl itself | Never | Never |
| An address in a command, of a bank or of a hidden site | Never | Never |

A list of commands has gaps. A script can do anything, and its name does not tell. The documentation says so.

## Steps

- [x] The rules in `safety/shell.rs`, with tests first
- [x] A long text in a terminal is shown and read from its end, on both systems
- [x] Waiting sees what changes at the end of a long text
- [x] The AI is told how to work in a terminal
- [x] Dictation into a terminal
- [ ] Tried in a real terminal window on a Mac, with a real coding agent
- [ ] Tried on Windows by the test computers, and by the owner
- [x] Documentation, changelog, coverage list
