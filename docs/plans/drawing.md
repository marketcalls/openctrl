# Drawing

Date: 2026-12-29. Status: built and tested with a pretend computer. No real AI has drawn with it yet. The owner asked
for it: openctrl should draw, in drawing apps and on drawing sites.

**Goal:** a person says "draw a house with a red roof", and openctrl draws it in the app that is open, or in the one they name.

## How it works

1. **An area to draw in.** Every large area with nothing in it that can be read or pressed is in the list of controls, with its
   size. If a toolbar lies over a part of it, only the free part counts.
2. **One step for a whole drawing.** The AI chooses the tool and the color by pressing the buttons of the app, as a person would.
   Then `draw` takes the area and the lines, written as the path of an SVG picture. AI models know that form well, and it has
   curves and arcs, so a circle needs one short line instead of fifty points.
   No control shows what is drawn. So a finished drawing counts as a change, or the AI would think that nothing came of it and
   draw it again.
3. **The lines are drawn as with a mouse:** press, move, let go. Slowly enough that the app sees the curve, about 1,000 points
   a second. That is a first guess and gets measured.

With a shape tool, a line from one corner to the other gives the shape.

On the Mac the movements go to the app alone, so the person keeps their pointer. Windows has no way to do that, so there the
pointer moves by itself while openctrl draws. To point at something without pressing it, the pointer moves on the Mac, too, and
stays there: apps and pages show their menus and hints only for the pointer itself.

## Safety

- It draws only in such an area, never over a button, and never outside of the area that the AI saw. If something came up over a
  part that the drawing needs, such as the colors of a tool, nothing of it is drawn. Before each line openctrl also asks the
  system what is at its first and last point.
- Stop and the focus are checked before every single movement. The mouse button is let go whatever happens.
- A field for a signature always asks. A drawn signature can be as good as one on paper.
- If the person did not ask for a drawing, openctrl asks once before it draws in an app. The area may be a map, a chart or a game,
  and nobody can tell from outside.
- What is drawn is never repeated by itself, and a drawing is not learned as a saved task.

## Not in this part

- Pictures for the AI. They came later, see [pictures.md](pictures.md). So "color the cat" is not tried yet.
- Moving things onto each other on the Mac, and pointing at something. Both came later and use the same movements. Not yet tried
  on a real screen. What the system itself moves, such as a file from one window to another, needs the real pointer, so there
  openctrl gives up and says so.
- Pressure of a pen.

## Done when

- [x] Tests with a fake desktop: a drawing arrives with all its lines; nothing is drawn over a button, outside of the area or after
      Stop; the button is let go; a signature asks.
- [x] On a real Mac, the test app gets the same lines that were asked for, and the pointer stays where it is.
- [x] The same on a real Windows screen.
- [x] On a real Mac, openctrl draws a house with ten corners and a round sun on a drawing site in a browser. The lines came from a
      test and not from an AI. It took 3.5 seconds.
- [ ] A real AI draws a house on a drawing site and in a drawing app of the system, on both systems.
