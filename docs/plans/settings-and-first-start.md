# Settings and first start

Date: 2026-12-28. Status: built and part of 0.1.0. What is open below was not ticked at the time, or needs a try by
hand. The page "Activity" is not built. The owner approved the screens and said not to wait for a review of this plan.

**Goal:** a person can set up openctrl without help, and change what it may do. Part of step 7 of [core.md](../design/core.md).

**How:** `openctrl-core/src/settings.rs` says what can be set, `openctrl/src/home.rs` keeps it in a file, and `openctrl-ui` shows it.
The windows ask everything through one trait, `Home`, so they are tested without a system.

- [x] Settings in a file that only the person can read. A damaged entry does not take the others with it, and what a newer version wrote
      survives going back to an older one.
- [x] The window with General, Safety and Privacy. Everything works without a mouse.
- [x] The keys that open the bar can be chosen. If another app has them, openctrl says so and keeps the ones that work.
- [ ] By hand on both systems: open at login, light and dark while it is open, a second display, a screen reader.
- [ ] Which apps count as encrypted mail and messaging comes from the safety rules. Until then the list is empty.
- [ ] Your AI: provider, model, key, daily limit, coding agents. Needs the AI connection.
- [x] First start: choose the AI, connect, allow three things, try a command.
- [x] Seeing the screen counts only after a new start on a Mac. So after a click on Allow, the button becomes "Open openctrl
      again", in the welcome and in Settings. It carries on where the person was, also without an AI. It waits for nobody: while a
      task runs, or something typed would be lost, it says so and does nothing.
- [x] Whoever opens openctrl in the window of the downloaded file reads that it is not installed yet, before anything is set up.
      The page has a button that shows the file in the Finder. Then openctrl quits, or the one in Applications could not start.
- [x] Whoever opens a new version while an older one runs reads that, and how to quit it. Before, only the bar of the old one
      came up.
- [ ] By hand on a Mac: does the system start the second one at all, or does it only bring back the one that runs?
- [ ] By hand on a Mac: open it from the disk image, before and after it was dragged to Applications.
- [ ] By hand on a Mac: allow the screen, choose "Later" in the question of the system, and click "Open openctrl again".
- [ ] Updates, with the way back to the version before.
- [ ] Saved tasks and Activity, together with learned tasks.
