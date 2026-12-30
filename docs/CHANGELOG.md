# Changelog

What changed for the people who use openctrl, the newest version first. Every release has its entry here; the release script
refuses a version without one. The [notes](releases/) of a version explain more, and the app shows them before it updates.

## Not released yet

- The [documentation](README.md): a guide for everybody, a reference to look things up, and pages for developers and coding
  agents.
- Next: the full [benchmark](benchmarks/README.md), and repairs of what it shows.

## 0.1.0 (2026-12-31)

The first release, for Macs with Apple Silicon (macOS 14 or later) and for Windows 10 and 11.
[Notes](releases/0.1.0.md) · [What was measured, and what was not](benchmarks/0.1.0.md)

**What it can do**

- Does what you ask in the bar, in the apps you already use. Option + Space opens it on a Mac, Alt + Space on Windows.
- Thinks with your own Claude Code, Codex, Antigravity or OpenCode, with your API key for about 90 services by name, or with a
  model on your own computer.
- Is also an MCP server, so that a coding agent can work your apps through the same safety rules.
- Understands speech on your computer: English, Spanish, Italian and Portuguese at once, other languages after a download. Mixed
  Indian languages work with your own key for a speech service.
- Begins while you still speak. Nothing is pressed, typed or sent before the end of the sentence.
- Does simple commands without AI, such as "open Calculator", "click Save", "press enter" and "take a screenshot".
- Remembers tasks that worked, and repeats them without AI.
- Writes programs, pages and small games into a folder of their own, and opens them in your code editor and browser.
- Draws in drawing apps, and draws on the screen to show you something.
- Reads long texts to their end, waits up to half an hour, holds a conversation until something is agreed, and listens to a clip,
  if you ask for exactly that.
- Looks for a new version, says what is new in it, and updates itself inside the app.

**What keeps you safe**

- Every click, key and text goes through rules that look at the real control on the screen, whoever is in charge.
- Asks before it pays, deletes, or sends something it wrote. You can switch the questions off.
- Stays out of banks, password managers and terminals, and never trades. Private chat apps stay closed until you allow them.
- Covers passwords, keys and card numbers that it recognizes before anything goes to an AI.
- Stops when you press Esc twice, pauses when you move the mouse, and waits before it goes on.

**What you should know**

- It was released without the full benchmark. How often it does the right thing is not measured yet.
- The installer for Windows has no signature that Windows knows, so Windows warns.
- Not in it yet: a wake word, spoken replies, noticing the spoken language by itself, and Linux.
