# Saved tasks

**The short answer:** if the same words worked twice in the same way, openctrl does the task by itself the third time. No AI, no
cost, and nothing leaves your computer. It checks each step, and if anything looks different, the AI takes over. You find these
tasks in the settings under "Saved tasks", and you can delete each of them there.

Many tasks are never saved, because they mean something else each time: "answer the newest message". That is on purpose.

## An example

| You say | What happens |
|---|---|
| "Rename draft-notes.txt to meeting-notes.txt" | The AI finds the way. openctrl remembers it once |
| The same words again, on another day | The AI does it again. If it took the same way, the task is saved |
| The same words a third time | openctrl does it without the AI: "Done, the same way as before." |

If there is nothing left to do, it says: "Everything is already the way you want it."

You do not have to do anything for this. There is no button for saving, and you cannot record a task by hand.

## When a task is saved

All of this has to be true:

1. **The same words, twice.** Letter by letter, with the same capitals and punctuation. "Turn on Wi-Fi" and "turn on wi-fi" are two
   tasks. Only spaces before and after do not count. If you speak, what openctrl understood counts.
2. **The same way, twice.** The same steps on the same controls in the same order. If the second way was different, it counts as the
   first one again.
3. **Both went well.** No step failed, no end was in doubt, and openctrl saw each step take effect.
4. **You asked for it.** Not a coding agent, and not in words that were translated.
5. **The words say everything.** See below.
6. **Every step is one that can be repeated.** See below.
7. The switch "Do them again without the AI" is on. It is at first.

A task has 30 steps at most.

## Which words can be saved

The words have to begin with an order, such as open, close, turn on, create, rename, move, delete, send, write, set, press, search.
"Please" and "can you" before it do not matter.

After that, nothing may stand there that means something else next time:

| Kind of word | Such as |
|---|---|
| Pointing | this, that, it, them, here, there, same, other, selected |
| Time | now, today, tomorrow, latest, recent, unread, Monday, "the new …", but not "a new …" |
| Which of several | first, last, next, top, all, every, each, few, best, cheapest |
| What was before | again, also, instead, continue, undo, the answer, the result |
| Conditions and questions | if, when, until, what, which, who, where, how, find, look |

| Can be saved | Never saved | Because of |
|---|---|---|
| "please turn on Wi-Fi" | "Turn it on" | it |
| "Delete the draft called Old offer" | "Delete the draft" | No name: which one? |
| "send "See you at 5" to Sam" | "Send it to Sam" | it |
| "Open example.org/drafts and press New" | "Open the first file" | first |
| "Create a new note called plan" | "Answer the newest message" | newest |
| "Rename draft-notes.txt to meeting-notes.txt" | "Close all windows" | all |

This also counts inside names and texts: "send "See you tomorrow" to Sam" is not saved, and neither is "open last-offer.txt".

**Why so strict?** A saved task runs without anybody thinking about it. "Delete this file" would delete another file the next time.

**What it means for you:** say the names, then a task can be saved. "Rename offer.pdf to offer-spring.pdf" instead of "rename this".

It is no promise. In [the measurement](../benchmarks/0.1.0.md), renaming a file was remembered with two of three AIs. Moving two
files and making three folders were not remembered.

## Which steps can be saved

What a step touches has to be named in your words: the file, the row, the person, the text that is typed, the number for the volume,
the address, and the app if it is closed. These do not have to be named: an app that is only opened, the field that a text goes
into, and usual buttons on the way, such as "OK" or "New".

| Can be repeated | Never |
|---|---|
| Open an app, go to a window, open an address | Reading a text and answering from it |
| Click, double-click, right-click, point at something | Clicks and drags at a place in a picture, drawing |
| Fill in a field, type a text that stands in your words | Typing a text that the AI wrote |
| Choose from a menu | Find and replace, selecting a text |
| Drag one named thing onto another | Moving and arranging windows |
| Scroll, wait for something to appear | Louder and quieter without a number |
| Return, Tab, Esc, Space, Delete, shortcuts with a letter or a digit | Paste, undo, redo, and copying and cutting with keys |
| Sound on or off, dark or light, volume and brightness in percent | Arrow keys, a single letter as a key |
| | Play, pause, next track, screenshots, force to quit |

**Never saved, whatever the words say:**

- Anything that was [covered for the AI](privacy.md#what-is-covered), such as a password, a card number or a code
- Texts typed into a field called password, passcode, PIN, code, secret or key
- Tasks in which openctrl asked you which one you meant
- Tasks about what is said in a video or a clip
- A step on something that was selected and that you did not name
- A step on a control that openctrl cannot tell from another one, such as two buttons without a name

## How a saved task checks itself

Before **each** step openctrl looks at the window:

- Is it the same app, the same window, the same page?
- Is there exactly one control with this role, this name and this row?
- Is it in the state it was in then, such as a switch that is off?
- Is the same thing selected?

After the step it looks whether the same thing happened as before. At the end it checks the result as well. It waits up to 4 seconds
for a window that is slower today.

| What it finds | What it does |
|---|---|
| Everything as before | Goes on |
| A row in another place | Finds it by what stands in it. A file is found by its name alone, also if its date is another one |
| A switch that is on already | Leaves it, if you wanted it on. If you said "press", it presses |
| Another window, another button, an unexpected dialog | Does nothing there. The AI takes over |
| Two controls that fit | Does not guess. The AI takes over |
| You clicked into another window meanwhile | Does not go on there. Waits until your hands rest, and brings its own window back |

When the AI takes over, it hears which steps have run, so that it does not do them again. If no AI is set up, the card says "This
needs an AI".

### Safety is the same as always

- Every step goes through [the same rules](safety.md) as a step of the AI, with what is on the screen today.
- In safe mode, a step that sends, pays, deletes or changes access asks every time, also from memory. "send "See you at 5" to Sam"
  can be saved, and the yes of last time counts for nothing. In YOLO mode it asks nothing, as always there.
- Esc twice stops, and "wait" holds it. Moving the mouse does neither.
- A password manager, a bank or a hidden app stays closed, also if you hid it after the task was saved.

## Looking at them and forgetting them

Settings, "Saved tasks":

| What stands there | What it means |
|---|---|
| "Do them again without the AI" | The switch for all of this. On at first |
| "Only on this computer", "3 tasks are saved." | How many there are |
| "Delete all" | Forgets everything, also what worked only once |
| Your words, "3 steps. Last used yesterday." | One task. "Delete" beside it forgets this one |
| "Nothing is saved yet. Only tasks that are the same every time will be, such as turning on a switch." | The list is empty |

If you switch it off, nothing is repeated and nothing new is saved. The tasks that are there stay, until you delete them.

**openctrl forgets a task by itself,**

- if you stop it
- if you say no to one of its steps
- if you correct it or add something while it runs
- if you say "no", "wrong" or "undo that" within 5 minutes after it
- if it no longer fits after its first step, and the AI had to finish it
- if it is the one that was not used for the longest time, and more than 100 are there

Then the AI does it the next time, and it can be saved again. If a task does not even fit at its first step, for example because
another window is open, the AI does it this time and the task stays saved.

## When a task is not saved although it could be

- **Compare the words.** A comma more or a capital letter is another task. Speaking gives small differences more easily than typing.
- **The AI took another way** the second time. It needs two equal ones, one after the other.
- **openctrl could not see that a step worked,** for example in apps that show little of their contents.
- **A word points at something.** See the list above.

Which tasks of the measurement ran from memory and which did not is in [the benchmark](../benchmarks/0.1.0.md).

If a saved task does something that it should not, delete it, and tell us about it:
<https://github.com/marketcalls/openctrl/issues>.

## For the technically minded

The file is `learned.json`, in `~/Library/Application Support/openctrl` on a Mac and in `%APPDATA%\openctrl` on Windows. It is one
line of JSON. Here it is spread out, with one step:

```json
{
  "version": 1,
  "once": [],
  "saved": [
    {
      "words": "Turn on the light",
      "used": 1798675200,
      "way": {
        "steps": [
          {
            "deed": { "press": { "role": "switch", "name": "Light" } },
            "asked": false,
            "foreign": false,
            "aim": 4321,
            "before": { "window": 1234, "selected": null, "own": 5678 },
            "after": { "window": 1234, "own": 9012, "came": [], "went": [] }
          }
        ],
        "states": [[1234, 5678]]
      }
    }
  ]
}
```

This shows the shape, not a file that works: the numbers are made up, and the real ones are longer.

| Key | Meaning |
|---|---|
| `once` | Worked once so far. 100 at most |
| `saved` | Worked twice, and is repeated. 100 at most |
| `words` | Your words, as you said or typed them |
| `used` | When it was last used, in seconds since 1970 |
| `deed` | What is done. It holds the names of controls and the texts that you gave |
| `asked` | Whether it needed a yes. Then it asks every time |
| `foreign` | Whether a text from somebody else had been read before. Then the stricter rules count |
| `aim`, `before`, `after`, `states` | What the step reached and how the window looked, as numbers made from it, not as text |

- **The file is not written by hand.** Without the right numbers a task fits no window. What was changed by hand goes through the
  same rules again when it is read.
- If the file comes from another version or cannot be read, openctrl starts with an empty memory. With the next change it moves the
  old file to `learned-kept.json`.
- "Delete all" deletes `learned-kept.json`, too.
- The switch is `learn` in `settings.json`: [The settings file](../reference/settings-file.md).
- The rules for what can be saved: `crates/openctrl-core/src/learned.rs` and the folder `learned/`. The repeating:
  `learned/play.rs`.
