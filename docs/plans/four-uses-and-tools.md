# Four uses, one list of tools, and undo everywhere

Date: 2027-01-01. Status: proposed, for the owner to read before any code. It rests on reading the code and the running branches.
Nothing of it was built or tried.

**Goal:** each of these works by itself, and somebody who wants only one of them does not have to care about the others.

1. Work the computer without hands, by voice.
2. Let a coding agent work the computer over MCP.
3. Take and edit pictures.
4. Record and edit videos.

openctrl stays one app with one bar and one MCP server.

## The idea

Voice, mouse, openctrl's own AI and a coding agent all give the same orders. Behind them there is one road: the same safety rules,
the same Stop, the same code. A tool of the MCP server only turns its input into these orders, so nothing is built twice.

## The tools

Today there are three. One tool for each order would be about 60, and agents choose worse the longer a list is. So each thing gets its
own tools for getting, looking, changing and using.

| Tool | What an agent does with it | Stage |
|---|---|---|
| `see` | Look at the app in front, its windows and controls, also with a picture | A, exists without the picture |
| `do_steps` | Everything in apps: press, type, drag, menus, windows, loudness, and put pictures into apps | A, exists |
| `wait` | Wait for a download, an answer in a chat, or a long job | A |
| `ask_user` | Ask something that only the person knows | exists |
| `tell_user` | Show the person a short word | A |
| `history` | See what was done, and what can be taken back | A |
| `undo`, `redo` | Take back its own steps, or do them again | A |
| `picture_take` | Take a window, an app, a display, an area, a control or a long page, or open a file | B |
| `picture_look` | Look again or closer, with marks, words and places | B |
| `picture_edit` | All tools and effects of the editor, in one list of orders | B |
| `picture_use` | Save, copy, copy the words, open it for the person | B |
| `library_find`, `library_change` | Find earlier pictures and videos, give them words, delete, bring back | B |
| `video_record` | Record a window, an app, a display or an area while it works | C |
| `video_look` | Look at moments, cuts, waits and marks | C |
| `video_edit` | Trim, cut out, cut the waits, loudness, camera, pointer, hide | C |
| `video_use` | Save as MP4 or GIF, copy, one moment as a picture | C |
| `listen` | Get the words that an app plays, never in a call, at most ten minutes | C, if the owner wants it |
| `settings` | The settings that do no harm | later, with settings by voice |

## Rules for agents

- **No questions from openctrl.** An agent takes pictures and records the screen at once. The agent's own program may still ask on its
  side. The page about MCP gets the line that ends this.
- **What is closed stays closed:** banks, wallets, password managers, sign-in codes, permission windows, pages for security and
  passwords, apps that the person has hidden, openctrl's own windows, and the app in which the agent runs. This counts for
  looking, pictures, recordings, files and the library.
- **Private things are covered** in every picture that an agent gets, and in the files that it saves. An agent cannot uncover what
  somebody else has hidden, also not with undo.
- **A recording shows its sign all the time,** with the name of the agent. It ends and is kept at Stop, when the agent's program is
  gone, or when the switch for MCP is turned off.
- **Microphone and camera are off** until the person turns them on for agents, in the settings or by voice. A sentence that the
  computer itself plays does not count.
- **Stop ends everything that agents do,** also between two calls.
- **Answers are honest.** If one order of a list does not fit, nothing is changed, and the answer says which one and why.

An agent with a command line of its own can do things past openctrl. No tool and no rule here changes that, and the guide says so.

## Undo and redo

One list of what was done: a number, who did it, when, one sentence, and the way back.

| The person says | What happens |
|---|---|
| "undo that", and again | The newest step goes back, then the one before it |
| "undo the last three", "undo number 4" | Several, or this one if nothing newer stands on it |
| "undo what Claude did" | All steps of this agent, as one |
| "redo that" | The step comes again. What was sent or paid is never done a second time |
| "what did you do?" | The list, without an AI, and for each step whether it can be taken back |
| "undo" alone | The open editor, or the undo of the app in front, as today |

- **Exactly:** loudness, dark look, the place of a window, the text of a field, a checkbox, an app or a tab that was opened, pictures,
  videos, saved files.
- **Roughly:** a closed tab or app opens again, but what was not saved is gone.
- **Never:** what was sent, paid, posted or printed. openctrl says so and does not pretend.
- Before each step back it looks whether everything is still as openctrl left it. If somebody has changed it since, it changes nothing
  there and says so.
- The list is only in memory, 200 steps at most, and never holds what stood in a password field. Pictures and videos keep their
  steps beside them, so undo works after closing them, too.

## What the other uses need

- **By voice:** the first start can be worked by voice, listening for the name can be switched on by voice, and "what can you do?"
  has an answer. Some things need a hand once, because the system wants it: its permissions and an API key. The guide says so
  before.
- **Only pictures or videos:** permissions are asked for when something needs them and not before. The menu has "Take a picture",
  "Record a video" and "My pictures". A file can be opened or dropped in.
- **While a video plays:** openctrl has to hear "cut here", so its player goes silent as soon as somebody speaks.

## Order of work

| Stage | What | After |
|---|---|---|
| A | The list of what was done, undo and redo by voice, the tools for the computer | the editor for pictures is merged |
| B | The tools for pictures and the library, one copy of a picture for person and agent, undo after closing | A |
| C | Long jobs, recording by agents, the tools for videos | recording and saving work on both systems |
| D | The first start, the menu, the page about MCP | the owner has seen the screens |

Each stage can be used by itself. The largest open piece is not a tool but the windows for recording and cutting, which a person
needs with or without MCP. Their screens are approved.

## Done when

- [ ] Claude Code and Codex mark a button and hide an address in a picture, and record and cut a short video, on macOS and Windows,
      without one question from openctrl.
- [ ] Every order of both editors is either in a tool or in a list with the reason why not. A test compares them.
- [ ] No tool gives an agent a closed app, an uncovered key or the microphone. There is a test for each tool and each rule.
- [ ] "Undo the last three" brings back loudness, a window and a text exactly, and leaves alone what the person has changed since.
- [ ] Each of the four uses was tried from its first minute by somebody who did not build it.
- [ ] The pages about the tools, MCP, commands and privacy say what is true, in the same commits.
