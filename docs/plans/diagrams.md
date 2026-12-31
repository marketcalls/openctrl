# Diagrams that are thought out

Date: 2026-12-31. Status: in work. The owner asked for it: "draw the architecture of a trading system" should be thought through and
then built in their drawing tool, also in one that they host themselves.

**Goal:** a person names a system, and a clean diagram with the right parts stands in their drawing tool. They can move and change
every box, because these are real shapes and not lines.

## Why not with the `draw` step

There the AI has to work out where every line goes. It is good at knowing which parts a system has and what flows between them,
and bad at placing twenty boxes so that nothing overlaps. So the work is divided: the AI thinks, and openctrl places.

## How it works

1. **The AI says what there is:** the parts, each with a name, perhaps a short note, a kind and a group, and the lines between
   them, each with what flows there. One step, `diagram`.
2. **openctrl lays it out.** The parts stand in columns in the order in which things flow. Each group has a strip of its own, so
   the frames around the groups never overlap. Lines run only in the free space between the columns, so none of them goes through
   a box. What flows back runs below everything.
3. **It arrives as shapes.** The common drawing tool for the browser takes shapes from the clipboard as a text in its own open
   format, and so does every copy of it that somebody hosts. openctrl knows the tool by its buttons, not by its address. What was
   in the clipboard comes back afterwards.
4. **Anywhere else it is drawn** with the same layout as lines and words, as with the `draw` step.
5. **The AI looks at it once** and changes what is wrong or missing.

## Safety

- The same rules as for `draw`: only into an area to draw in, never over something that came up there, not without an order of the
  person if the area may be a map or a game, and never twice by itself.
- What is there already stays. The new shapes come beside it, and the undo key of the tool takes them back in one step.
- The text for the clipboard is made by openctrl from names and numbers. Nothing of what the AI writes can become a link, a
  picture or a script in it.

## Order of work

- [ ] The layout, with tests: no box on another, no line through a box, frames apart, lines end at the right box, loops, one part
      alone, sixty parts, long names, names in Indian scripts.
- [ ] The text in the tool's format, with a test that reads it back.
- [ ] The step for the AI, its rules, the documentation of the steps.
- [ ] Putting it in on a Mac and on Windows.
- [ ] On a real screen in the hosted tool and in a self-hosted copy, in a new empty drawing, with a real AI.

## Limits

- At most 40 parts and 80 lines in one diagram. More than that nobody reads.
- The first version makes boxes, diamonds, frames, lines and words. No pictures of machines, clouds or people.
