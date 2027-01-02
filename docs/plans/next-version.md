# The version after 0.1.0: 0.2.0

Date: 2026-12-31. Status: released as 0.2.0 without the benchmark, on the owner's words: "will do a release now" and "then we
will fine tune in the next version". The open rows and the benchmark go into the version after it. This list holds what was found already, most of it
while the documentation was checked against the code. None of the faults lets a step past the safety rules.

## What the owner asked for after trying 0.1.0

- [x] No question before anything, from the first start. More protection may come later.
- [x] A prompt for another AI goes out without a question and without an order of its own.
- [x] Chat apps are open like any other app: no "Allow …?", nothing "private", and dictation works there.
- [x] Terminals, also the ones inside code editors: openctrl types there, presses Return, waits and reads what comes. See
  [terminal.md](terminal.md). Tried in a real terminal of a Mac, not in an editor and not on Windows yet.
- [x] A song without the name of a site: the results of a video site, and the first one that fits.
- [ ] 1,000 everyday requests, such as playing music, the weather, a timer, a search in a shop, flights, food and messages to
  friends. Two rounds on a pretend computer are done, see [the numbers](../benchmarks/0.2.0.md). Open: what still goes wrong most
  often, and then a real screen.
- [ ] A diagram that is thought out first, such as the architecture of a trading system: openctrl lays out the boxes itself and puts
  them into the drawing tool as real shapes that can be changed, also into one that somebody hosts themselves. See
  [diagrams.md](diagrams.md).
- [ ] Whole commands while the computer plays music: openctrl takes the computer's own sound out of what the microphone hears. Now
  only short words such as "pause" and "next song" count then.
- [ ] Production-grade code. The rules are in `CLAUDE.md` and checked, what is still too long is in
  [code-quality.md](code-quality.md).

- [ ] A new terminal in a code editor: choosing the command is repaired. Typing into that terminal and reading it was not tried on a
  real screen yet.
- [ ] After opening a chat, openctrl paused once as if somebody had moved the mouse. It ignores its own movements, so it was a hand
  or another program. Try it again with a record of where the movement came from.

Except for the terminal and one message in a chat app, none of it was tried on a real screen yet.

## What a person would notice

- [x] Going back to an AI in the settings window chooses its first model, not the one used before. "Use NAME" does it right.
- [x] While the settings are open on "Your AI", a change by voice is kept, but the page still shows the AI from before.
- [x] The list "Another service" has a service with the same name as an own agent. Whoever chooses it gets the agent.
- [x] A model on the own computer never gets a picture, although the settings can say that it sees them. Say so, or let it see.
- [x] For OpenCode the settings say that openctrl cannot hold the daily limit. It does count what OpenCode tells at the end of a
  turn, so a question about the limit can come all the same.
- [x] A question that nobody answers in time reaches the AI and a coding agent as "The person said no".
- [x] A full disk during an update is called "cannot replace itself here", and an error of the release page is called offline.
- [x] While an update waits for a task to end, only its page in the settings says so.
- [x] In the hands-free bar, a missing permission loses its title and its button.
- [x] A new shortcut written into the settings file by hand shows in the window, but counts only after a new start.
- [x] If one entry of the settings file is damaged while openctrl runs, a change by voice puts in its first value without a word.
- [ ] A name set in the information window of the Mac's file manager is reported as done, but the file keeps its name.
- [x] `openctrl.exe --help` and `--permissions` show nothing in a terminal on Windows. Built after the description of the system,
  and not tried on Windows yet. New on both systems: `--version`, and `--help` is no longer called unknown.

## What a coding agent would notice

- [x] If the MCP server is off, the message names a switch that does not exist. It is called "MCP server for coding agents".
- [x] The tool `see` offers a picture, but none ever comes, and the answer does not say so.
- [x] Two messages speak of the step `done`, which coding agents do not have.
- [x] More than 50 choices for a question are cut off without a word.
- [x] After a no, the message names only the switch, although a new start of the agent brings the question back, too. It stays like
  this on purpose: no agent should hear how it can ask again after a no.

## In the code

- [x] The settings `terminal` and `remember` do nothing. They are out until what they switch is built.
- [x] `docs/design/core.md` still describes the finished card with an Undo button, a log of activity, a command handed over from a
  terminal, and steps that got other names. It now begins with a table of what is not built yet, and points to the pages about the
  finished program.
- [x] Tests on the screen of a Mac that let another window come to the front while openctrl types asked for no letter at all in that
  window. The design promises less: the one key that is already on its way, with up to 20 letters, cannot be called back. They failed
  about as often as they passed, also with the code of 0.1.0. Now they check exactly that promise. In no run did more than one key
  arrive.
- [x] An app that hardly answers is reported as gone, not as slow. The window could not be read completely in time, and what is
  missing looked like a change. Now the step says so, and the AI may try it again, because nothing was sent. Seen with a pretended
  app only. The two tests above try it with a real one.
- [x] The test that listens to an app failed once in two runs at the release of 0.1.0. It passed at the release of 0.2.0.
- [ ] A test of the window asks how many displays the real computer has, so it fails where there are two:
  `whoever_has_one_display_hears_that_there_is_no_other`. It should get a pretended one.
- [ ] Signing the Mac app failed once at the release of 0.2.0, before anything went to Apple: "unable to build chain to self-signed
  root". The second try worked without any change, and at 0.3.0 the first one did. Probably the file with our certificate lacks the one between it and Apple's
  root, so that the computer has to load that from Apple each time. Not proven yet. If it is so, `scripts/sign-macos.sh` should
  bring that public certificate along.
- [x] CI hands on a stray `._` file beside the installer for the Mac, and `publish.sh` stopped there. Now it leaves the file out.
  Tried with a stand-in for the release page. The job `publish` itself has not run with it yet, because `GH_TOKEN` is missing.

## After that

The wake word is built, see [wake-word.md](wake-word.md). Real people still have to try it. Then: connecting more agents to the
MCP server with one click, and Linux. How simple orders get faster was decided by a test, see
[instant-orders.md](instant-orders.md).
