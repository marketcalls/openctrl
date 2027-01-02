# Presentations

Date: 2027-01-01. Status: built but for point 7. Tried with a played AI in the presentation app of one Mac, in no other app, and not on
Windows yet. The look of the slides is drawn and waits for the owner. It stands in one small file with plain numbers,
`crates/openctrl-core/src/slides/look.rs`, so it can still change.

**Goal:** "Make a presentation with eight slides about water pollution" ends with a finished presentation, open in the presentation app,
where every title, point and note can be changed. Nobody was asked anything and nobody touched the keyboard or the mouse. The same by
voice and for a coding agent, on Windows and on a Mac.

## What one can say

| They say | What happens |
|---|---|
| "Make a presentation about X", in any language | The AI writes the slides in that language, openctrl makes the file and opens it |
| "Make it with sixty slides" | It comes in portions of ten. The bar says how far it is, and the app opens once, at the end |
| "Add a slide about Y" | One slide more, at a fitting place. All others stay as they were |
| "Make the heading on slide 3 larger" | Only that heading changes |
| "Put this picture on slide 2" | The picture last made or opened in openctrl, cut to fit and never stretched |
| "Put this video on slide 2" | The AI pastes it in the presentation app. openctrl itself writes no videos into the file |
| "Undo that" | The version before comes back. A new presentation goes into the trash, and "do it again" brings it back |
| "Save it as a PDF" | The AI uses the window of the presentation app |

## How it works

1. The AI gives only the content: titles, points, columns, one big number, a table, a picture, notes. Three steps do it all:
   `make_slides`, `change_slides` and `read_slides`.
2. openctrl writes a real file of the kind `.pptx` into Documents. There is no clicking through the app, no script and no macro.
   That is fast, and it works the same with every presentation app.
3. It asks the system which app shows such files, and opens the file there.

**The layout is no choice of the AI.** openctrl takes the one that fits what is on the slide. That is one decision less and one
mistake less.

**Text that is too long** first becomes a little smaller, at most two sizes, and then goes onto a second slide with the same title.
A table can go down to about 12 points, because people compare its rows, and its columns are as wide as their texts need it. openctrl
measures the letters itself, because the apps do not do it until somebody clicks into the text. Nothing stands outside a slide, and
nothing is lost.

**Numbers of slides** in a list of changes are always those from before the list. So "take out 1 and 2, and put a new one behind 5"
means the same in any order, and nobody has to count along. All changes of a list are made, or none.

**What openctrl keeps:** the content of the last 20 presentations, in its own folder on this computer. Without it, "add a slide" an
hour later would not work. If somebody has worked on the file in the meantime, it stays as it is, and the new version comes beside it
under another name. An app that only saves the same slides in its own way has not worked on it: openctrl compares everything that can be
seen, and takes whatever it does not know for work of the person. A file with another name in the same folder is still the same one.

| On one slide | At most |
|---|---|
| Title, line below it, each point | 200 letters |
| Points | 8 |
| Columns, each with a title and points | 2 or 3 |
| One big number, with a text beside it | 20 letters, 200 letters |
| Table, with its first row as the head | 8 rows and 6 columns, 100 letters in a cell |
| Notes | 3,000 letters |

One step brings at most 10 slides, and one presentation has at most 200. That counts what stands in the file, so also the slides that
came from dividing a long one. A portion that would go beyond it is not written. The AI hears how many there are now, and that it
should write less on each or end there. What was written before stays.

**When it counts as made:** the file is written and the presentation app shows it. Nobody has to click through the app for that. Only a
window with the name of the file counts. If the app shows something else, such as another presentation or a window for signing in, the AI
hears what stands there and has to look. If it could not be opened, the person hears in one sentence where it is, and nothing says that
it is open.

## What stays closed

- No file is written over that somebody else made or changed. After "don't save over the old one" none of openctrl is either, and the
  new version comes beside it.
- After the AI has read a page, a mail or a chat, it makes a new presentation only if the words of the person ask for one or may mean
  one, or if this task has made one already. It changes one that is there only if they speak of that one. A coding agent always may,
  because its person decides there.
- An app that openctrl has to stay out of stays closed. Then the person hears where the file is.
- There is no macro, no formula, no link to outside and no name of the person in the file.
- "Stop" counts before each portion, before closing and before opening. What is saved until then is told.
- What was hidden from the AI is put in when the file is written, and hidden again when the AI reads the slides.

## Order of work

- [x] **1. Types and steps.** What a slide is, the limits, the changes, the three steps, and `wants_slides`, which tells whether
      the person ordered a presentation.
- [x] **2. The writer.** The crate `openctrl-slides` makes the file and measures the text: eight layouts, three sets of colors, and
      the right font, language and side for every script. Its tests and the published description of the format find no fault.
      Measured on a Mac, in a finished build: 200 slides with four points each take less than a tenth of a second. 200 that are as
      full as the steps allow take 0.3 seconds with points, about one with columns and about two with tables. A build for development
      needs five to eight times as long. "Stop" counts between two slides. Seen in the app of a Mac on 2027-01-02, in every look and
      in four languages. That showed three faults, which are repaired.
- [x] **3. Running it** in a task and for coding agents, with every answer that the AI gets. `write_file` refuses such files.
      `taken` on a slide that was divided is only for the writer, and the AI does not get to see it. Before a change, openctrl closes
      the window that shows the file, by the same rules as everything else. Coding agents are told of the steps. Tried with a pretend
      computer only.
- [x] **4. The app.** openctrl asks the system which apps open such files. What only previews them, asks for an app or sends them to the
      internet first does not count. The file goes to exactly the chosen app. Without any app the folder opens, with the file selected.
      A file that an app shows at this moment stays as it is, and the new one comes beside it. Tried with the app of a Mac. Not tried
      on Windows yet.
- [x] **5. Wiring.** The app writes the file, keeps the content of the last 20 and gives the steps to every task and every coding agent.
      "Undo that" and "do it again" take one whole command back and do it again, also after a coding agent did it, and one more each
      time. They leave a file alone that somebody has worked on. Switched on since 2027-01-02, and tried with pretend apps and with the
      one of a Mac.
- [x] **6. No questions.** How many slides, which style and "does this look good?" stay with the AI, in both modes. An outline in
      the answer is not the work, and neither are ten slides of sixty. The AI is sent back like for a story, twice at most for each
      portion.
- [ ] **7. Typing into slides on Windows**, for presentations that openctrl did not make. Only after a look at the real app.
- [x] **8. The pages** for users and agents, the row in the coverage list, a whole job in the benchmark (`make-presentation`). The
      [guide](../guide/presentations.md) has the sentences, and a test checks that each of them counts as an order. Another one plays
      the whole way, by voice and over MCP, and reads the finished file. The job in the benchmark was not run yet.

## Left out for now

Charts that can be edited, points below points, animations, sound and video, own templates, pictures from the web or made by an AI,
and steering the app from inside. Text documents and spreadsheets as files need a plan of their own.

## To try on a real Windows

The app is not on the computer of the checks, so only the owner's computer can tell. The tests for it are in part 7 of
[the list](../audit/windows/tests-for-0.4.0.md#part-7-presentations).

- Does it open the file without a message about repairing it? English, Hindi, Arabic and Tamil, and one with forty slides.
- Are all letters there, and does anything run out of a slide? Can everything be edited and saved?
- What comes on top at the first start, such as a window for signing in, and how long does that start take?
- What happens when openctrl writes the file again while it is open, and when Documents lies in the cloud?
- What does a computer without such an app show?
- As what does the app announce a title box? That decides point 7.
- At the end: the whole order by voice in English, Hindi and Tamil, then over MCP, then the changes, then undo.
