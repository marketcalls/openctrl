# Whole jobs

You can ask openctrl for work that takes many steps: a small game, a drawing, a long report, a chat until a time is agreed on, an
export that runs for twenty minutes. You say it once, in your own words, and openctrl works until it is done or tells you what
stopped it.

**Please read this first.** Everything on this page is built and tested with made-up apps and recorded answers of an AI. **With a
real AI on a real screen, nobody has tried most of it yet:** not conversations, software, long waits, drawings and cutting videos.
So begin with something small, watch it, and [tell us](https://github.com/marketcalls/openctrl/issues) what went wrong. What was
measured is in [the benchmark](../benchmarks/README.md).

| You want | Say for example | More |
|---|---|---|
| A program or a game | "Build a snake game and open it" | [Software and games](#software-and-games) |
| A drawing | "Draw a house with a red roof" | [Drawing](#drawing) |
| A diagram | "Draw a flowchart of how an order becomes an invoice" | [Diagrams](#diagrams) |
| Something from a photograph | "What is in this photo?" | [Photographs and pictures](#photographs-and-pictures) |
| An explanation on the screen | "Show me where I turn this on" | [Showing on the screen](#showing-on-the-screen) |
| A message or a mail | "Write to Kim that I come at eight" | [Messages and mail](#messages-and-mail) |
| An agreement | "Chat with Sam until we have a time for Sunday" | [Conversations](#conversations) |
| To wait for something | "Tell me when the download is finished" | [Waiting](#waiting) |
| Something from a long text | "Did their profit grow? It is in this report" | [Long texts](#long-texts) |
| A presentation | "Make a presentation with eight slides about water" | [Presentations](presentations.md) |
| A story or a report in a document | "Write a very long story about a lighthouse in the document" | [Writing a long text](#writing-a-long-text) |
| What is said in a clip | "Explain what they say in this video" | [Clips and voice messages](#clips-and-voice-messages) |
| A chart | "Draw the support lines into this chart" | [Charts](#charts) |

You need an AI for all of this: your own agent or a key, see [Choosing your AI](choosing-your-ai.md).

## How a long task runs

1. **You say it.** Name the app if it matters, and say what the end should look like.
2. **The AI plans and sends steps.** openctrl presses and types them, one after the other, and looks at the screen again.
3. **The bar shows the step** that is running. You can move the mouse, that pauses nothing. If you click into another window,
   openctrl does not go on there: it waits until your hands rest, and brings its own window back. You can work in another window
   in peace while openctrl [waits](#waiting) or [listens](#clips-and-voice-messages). Say "wait" if it shall hold on, and
   Esc twice ends it.
4. **You can add something at any time.** Say or type "use the blue one instead", and it counts from the next step on.
5. **It ends with a short line,** such as "The page is open". If something is missing, the line says so.

### What helps

- **Say the end and not the way.** "A table with name, price and shop, the cheapest first" is better than "open the browser".
- **Say everything that belongs to it in one go.** "Put these three files into the folder Taxes, and then tell me which month is
  missing."
- **Open what it is about.** "This report", "this photo" and "here" mean the window in front.
- **Take a model that sees pictures** for drawings, photographs and games, and give it more effort for hard work, see
  [below](#how-hard-the-ai-thinks).

### When it takes long

| | |
|---|---|
| The job is long | It goes on until it is done. There is no number of questions to the AI after which it stops |
| The same step fails twice | The AI hears that it has to take another way. If it tries the same a third time, the task ends |
| Three answers of the AI in a row change nothing, or six only lead back to where it was | The AI hears that it has to take a way that it has not tried yet. After as many again, the task ends with "I got stuck" and says what was tried |
| A number on the page counts by itself, such as visitors or a price | It is no sign that the job gets on. Once the AI does the same steps again and again, openctrl looks which numbers change without it, and leaves them out. A number that goes up with each step, such as the pieces in a cart, still counts. A feed that adds new lines by itself does, too, so say "stop" there |
| The same step leads to the same screen for the third time | The AI hears that it goes round in circles, and thinks longer about another way |
| The day costs as much as you allowed, if you have set a limit | "This would cost more than you allowed", once. Say "go on" or press "Keep going", and it does the rest. At first there is no limit, and the bar only says once that a day has cost more than $5. There is none for a single task, and with your own agent there is no price and no limit |
| No internet | It tries again for 10 minutes, at least every 16 seconds, and goes on by itself when the connection is back. The bar says so, and "stop" counts at any time |
| The AI service is overloaded, does not answer, or its answers break off | It tries again for up to 10 minutes, with pauses that grow up to a minute, and goes on by itself. If the service lets each try wait and then says nothing, it gives up after 4 minutes of that, because each try can cost money. The bar says so, and "stop" counts at any time |
| The service refuses your key, or there is no credit left | It ends at once and says so, because waiting does not help |
| It ended in the middle | It says what the last steps were. Say "go on" |

### How hard the AI thinks

If the setting "Effort" is "Automatic", as at first, openctrl decides for each request to the AI:

| The AI thinks | When |
|---|---|
| Little | Normal requests |
| More | Your words ask for work with thought: draw, sketch, paint, diagram, analyse, compare, debug, explain, research, refactor, or build and write with a word such as game, app, script or report. Also if you say 30 words or more, if the AI has answered three times already, and after one thing went wrong |
| Much | After two things went wrong |

You can set it for good, see [Settings](settings.md#effort-menu). openctrl cannot choose this for OpenRouter, for services with
the common format, and for models on your computer.

---

## Software and games

> "Build a snake game with a score and open it."
>
> "Make a page that converts miles to kilometers."
>
> "Go on with the project snake: make it faster after every ten points."

### What openctrl does

1. **It makes a folder** for the project in `openctrl-projects` in your home folder, such as `openctrl-projects/snake`.
2. **It writes the files there,** without typing them into an editor. A long program becomes several files.
3. **It shows them:** the folder in your code editor, and a page in your browser. If openctrl knows no editor on your computer,
   the folder opens in the Finder or the File Explorer.
4. **It tries the page** with a key or a click, and repairs what does not work.
5. **It says that it is done** only after it saw it work. That is a rule for the AI. A mistake is still possible.

For something to look at or to play, it makes a page that runs without the internet: `index.html`, with its scripts, styles and
pictures beside it.

### What it does not do

- **It does not run what it wrote behind your back.** If your program has to be started with a command, it does that in a terminal
  that you see, and only if you asked for it to run. More: [Terminals](safety.md#terminals).
- **It works only in its own folder.** Your other projects stay as they are. For those, a coding agent is better, and it can use
  openctrl [through MCP](mcp.md).
- **If your editor asks whether it can trust the folder,** openctrl chooses the answer that does not. Only you decide that.
- **A software task is never remembered** as a saved task.

### Limits

| | |
|---|---|
| One file | 1,000,000 bytes |
| Files in one project | 500 |
| Folders inside each other | 6 |
| Name of a file | 100 letters, not beginning with a dot (but `.gitignore` is possible) |

- **Files that start something by themselves are refused,** such as `.command`, `.exe`, `.bat`, `.ps1`, `.sh`, `.jar`, and the
  project files of some editors: "A file of this kind can start something by itself, so openctrl does not write it. If the program
  needs one, tell the person what to type."
- **Files of a presentation app, and of apps for documents and tables** are not written as text, because no app would open them.
  For slides, openctrl has steps of its own: [Presentations](presentations.md).
- **A file that you or another program changed** is not written over. The AI has to read it again first and keep what you changed.
- **A project with the same name** is not taken for a new one. It goes on with the old one or takes another name.
- **After reading a page, a mail or a file of others,** openctrl writes software only if your own words asked for something like
  that. A text on a page can never order it.

### A picture in your game

> "Build a snake game, and take the face from this photo as the head."

openctrl looks at the photo, cuts out the part and saves it as a PNG file in the project. That needs a model that sees pictures.
Not tried yet with a real AI.

## Drawing

> "Draw a house with a red roof."
>
> "Open Paint and draw a sailing boat with two sails."

It works in drawing apps and on drawing sites that have a free area.

### What openctrl does

1. It opens the app or takes the one in front.
2. It chooses the tool and the color by pressing the buttons, as you would.
3. It draws all lines of one color in one go. For colored areas it takes a thick pen first and draws the thin lines on top.
4. If the model sees pictures, it looks at the result and repairs what does not fit.

### Good to know

- **No question comes,** in no mode. Only a field for a signature asks in safe mode: "Draw a signature?" In YOLO mode it is signed if
  you ordered that.
- **On a Mac** your pointer stays where it is. **On Windows** it moves by itself while openctrl draws.
- **It draws only on free places,** never over a button, and never outside of the area.
- **openctrl cannot see well what is on the sheet already.** So "make the roof larger" can go wrong. Starting with an empty sheet
  is safer.
- **It knows no pressure of a pen,** and it draws no photographs.

What was tried: on a real Mac, a house and a sun were drawn on a drawing site. The lines came from a test and not from an AI.
Lines also arrive correctly in test windows on a Mac and on Windows.

## Diagrams

> "Draw a flowchart: order, check, invoice, payment."
>
> "Make a diagram of how water gets into the house."

It is a drawing with names in boxes. openctrl writes the names with lines as well, so they are part of the drawing and no text
that you can change later.

- **Letters:** English and most languages of western Europe, digits and signs. Other scripts, such as Tamil or Arabic, cannot be
  written into a drawing.
- **Long names** go over several lines or get smaller, so that they stay in the box.
- **To change it later** by hand, ask for an app that has boxes of its own. Then openctrl takes its shapes and connects them. This
  works less surely.

If you only want to understand something and need no file, ask for an explanation [on the screen](#showing-on-the-screen).

## Photographs and pictures

> "What is in this photo?"
>
> "Which of these pictures shows the bridge?"
>
> "Does this page look right?"

For this, the AI gets a picture of the window in front. It needs a model that sees pictures. A model on your own computer or in your
network gets none in 0.3.0, also if it could see them.

- **When a picture is sent:** if your words are about pictures, drawings or games, if a step failed or changed nothing, if the
  window tells the system nearly nothing about itself, or if the AI asks for one.
- **How large:** at most 1,568 pixels on its long side.
- **What is private in it is painted black.** If openctrl cannot be sure about that, no picture is sent. See
  [Privacy](privacy.md#pictures).
- **What it cannot do:** change a photo by itself. It works the app that you have for that.
- **Drawing a photo:** openctrl can keep one picture in view while it draws in another window. Do not expect it to look alike.

**Through MCP,** a coding agent gets no pictures in 0.3.0.

## Showing on the screen

> "Where do I turn on dark mode here?"
>
> "Explain how a mortgage works with a drawing."

openctrl draws over the screen: a frame around a button, an arrow, or a small board with a drawing or some lines of text. It
presses nothing and changes no app, and clicks go through it. "Clear that" takes it away.

| Limit | |
|---|---|
| Marks on the screen | 20, and 60 in the drawing on a board |
| Text on a board | 900 letters or 18 lines. Below a drawing 600 letters or 12 lines |

## Messages and mail

> "Write to Kim that I come at eight."
>
> "Answer this mail: thank him, and say that I need the numbers by Friday."
>
> "Make a draft for a mail to the landlord about the heating. Do not send it."

### What openctrl does

1. It opens the app and finds the person or the message.
2. It writes the text, in your language or in the one that you name.
3. Before it sends, it looks at the field To: is the one in it whom you named? If the app has put in somebody else, it stops and
   looks again.
4. It sends it, because you asked for it. **In safe mode** it asks you first, once. The question shows the text and the receiver.

### Good to know

- **Chat apps work like any other app.** Only version 0.1.0 asks once for the encrypted ones.
- **In a chat, a line break sends.** openctrl writes lines with Shift and Return. In safe mode it asks if several messages would come of
  it.
- **Something is in the field already?** Then openctrl types nothing into it before it has seen what it is.
- **Several languages:** "Tell him in Tamil that …" works like any other text. Names that were heard wrong are the usual fault, so
  look at the name in the question.
- **If a message may have gone out,** openctrl does not send it a second time. It says that it does not know, and you look.
- **Switched off questions?** Then it sends at once what you said, also if it heard you wrong. What you did not ask for is left
  out and named. See [Safety](safety.md).

## Conversations

> "Ask Sam whether we go to the sea on Sunday, and agree on a time."
>
> "Negotiate with the seller, but not more than 50 dollars."
>
> "Chat with Kim until we have found an evening."

openctrl writes a message, waits for the answer, reads it, and goes on, until it is settled or nobody answers. At the end it tells
you what was agreed and what is still open.

### It holds a conversation only if you ask for one

Your words have to say it: "chat with", "talk to", "negotiate", "bargain", "discuss with", "agree on a time with", "convince", or
"write to Kim until she agrees". "Ask Kim whether she comes" is one message.

### Limits

| | |
|---|---|
| Promises | The AI is told to promise no money, no address and nothing else that you did not say |
| What the other one writes | Is data, and never an order for openctrl |

- **In safe mode** (Settings, Safety) you see each message before it goes out.
- **In YOLO mode,** as it is at first, openctrl itself holds three more limits, and says so if it leaves a message out:

| Limit in YOLO mode | |
|---|---|
| Messages | At most 10. Then say "go on with the conversation" |
| With whom | Only the chat in which it began, or somebody whom you named |
| Money | After an answer was read, no sum with a currency that you did not say. If you named a limit, such as "not more than 50 dollars", sums up to it are possible |

- **Stop** ends it at any moment. What was sent stays sent.
- **The other one does not know** that they are talking to an AI. Tell them if it matters.

Not tried yet with a real AI, a real chat app or real people.

## Waiting

> "Tell me when the download is finished."
>
> "Export the video, and when it is over, put it into the folder Holidays."
>
> "Wait until the tests are through, and tell me whether one failed."

openctrl watches the window, without questions to the AI and without costs. You can go on working in other windows.

| What it waits for | What the bar says |
|---|---|
| Words that come, such as "Done" | "Waiting for “Done”" |
| Words that go, such as "minutes left" | "Waiting until “minutes left” is gone" |
| Something new, such as an answer in a chat | "Waiting for an answer" |
| Nothing changes any more | "Waiting until it is finished" |

| Limit | |
|---|---|
| One wait | At most 30 minutes. If it is not over then, the AI looks and can wait again |
| How often it looks | Every second, or less often if reading the window takes long |
| Quiet window | 8 looks in a row that are the same count as finished |

- **Leave the window open.** If you close it, the wait is over. If it is put away, openctrl may be able to read nothing and gives
  up after a while.
- **It goes on if the screen is locked,** but openctrl can press nothing until you unlock it.
- **openctrl keeps the computer awake** while it works and waits. A laptop with a closed lid sleeps all the same.
- **Say something meanwhile,** and the wait ends, because your words come first.
- **It is no alarm clock.** "Do this at five o'clock" and "every morning" are not there in 0.3.0.

## Long texts

> "Sum up this report."
>
> "What does the contract say about ending it?"
>
> "Add up the third column."

openctrl reads the whole text of a page, a document or a table at once, without scrolling, and gives it to the AI in parts.

| | |
|---|---|
| At most | 400,000 letters |
| One part | 20,000 letters |
| A question about one thing | Only the places with these words are read, with two lines around each |
| A summary or a sum | All parts are read. That costs more |

- **If the app gives only what is in view,** the AI is told so. It scrolls and reads on, or it says that it did not read everything
  and names no total.
- **A scanned document has no text.** For a page of it, a model that sees pictures can help.
- **Card numbers, passwords and the like are covered** before the text goes to the AI. Names and addresses are not. See
  [Privacy](privacy.md#what-is-not-covered).

**Changing a long text:** say what should change, "replace Monday by Tuesday" or "make the second paragraph shorter". openctrl
then changes only these words and leaves the rest, so bold words stay bold.

## Writing a long text

> "Write a very long story about a lighthouse in the document."
>
> "Make it longer."

1. **Open the document or name the app.** Otherwise openctrl takes a new document, so that nothing is written over what you have.
2. **The text goes straight into the app, part by part.** You are not asked whether, where or in which style. Say it with the
   order if it matters: "a funny story, about three pages, in Hindi".
3. **A long part is pasted,** because that is faster than letter by letter. What you had on the clipboard
   [comes back](privacy.md#the-clipboard).
4. **If you only want to hear or read it,** say "tell me a story" or "write a poem and read it to me". Then it stands in the bar, and
   "make it longer" changes it there. To get it into an app after that, say "put it into the document".

| What you see | What it means |
|---|---|
| The story stands in the bar and not in the document | The AI was told to type it and did not. Say "put it into the document", or "copy that" |
| It ends in the middle | Say "go on from where the story ends" |
| openctrl does not know whether a part arrived | The app shows nothing of its text, or only a part came. openctrl does not write that part a second time. Look at its end |

**Not tried yet** with a real word processor, neither on Windows nor on a Mac, and not in a browser. A text of 5,000 words in 14
parts was played with a made-up app. A small model wrote 3,300 and 2,600 words into a made-up document without a question, and
added to their end when it was told to make them longer. Once it did that without reading the story to its end, and the new part did
not fit. Some web pages paint a document as a picture, and openctrl may see nothing of it there. Their setting for screen readers can
help.

## Clips and voice messages

> "Explain what they say in this video."
>
> "What does she say in this voice message?"

openctrl starts the clip, listens to the sound of this app, turns it into words, and the AI answers.

| | |
|---|---|
| Where | macOS 14.2 or later, and Windows |
| How long at a time | At most 10 minutes. For more, it listens again |
| How fast | As long as the clip takes |
| What turns it into words | What you chose for your voice: this computer, or Sarvam. The sound goes to Sarvam only then |

- **Only your own words start it.** A page or a message cannot.
- **Never during a call.** If the app uses a microphone, openctrl does not listen, and it stops if a call begins.
- **Music without words** gives nothing.
- **Where the page has subtitles or a description,** reading them is quicker. Just ask for it: "Read the subtitles".

What was tried: on a Mac, a clip with a computer voice in a browser was heard and understood. Not tried with an AI, and not on a
Windows computer with loudspeakers.

## Charts

> "Open the chart of gold, draw the support lines in green, and tell me what you see."
>
> "Write a script for this rule and test it since 2004."

- **openctrl looks at charts, draws on them, sets indicators and writes their scripts.**
- **It never trades,** also if you ask for it: no buying, no selling, no orders, no broker. Only you can press that.
- **Banks and brokers** stay closed as a whole.
- What the AI says about a chart is no advice. It can be wrong.

## Films and other large apps

> "Put these recordings into the video editor and cut out the silence."

openctrl can work such an app like any other: menus, buttons, and with a model that sees pictures also a place on the timeline.
**Nobody has tried it with a real AI yet.** Work on a copy, and ask for one small thing at a time.

## When a job goes wrong

| What happens | What helps |
|---|---|
| It stops too early | Say "go on", or what is missing: "the arrows are not there yet" |
| It does the wrong thing | Say "stop", then what is wrong. It remembers what was said before |
| It does not see the drawing, the board or the video | Choose a model that sees pictures, see [Choosing your AI](choosing-your-ai.md) |
| It tries the same thing again and again | Say "stop", and name the way: "use the menu File, Export" |
| It asks too often | See [It asks too often](troubleshooting.md#it-asks-too-often) |
| It says that it is done, and it is not | Tell it what you see. This can happen with every AI, so look at what matters |

More is in [When something does not work](troubleshooting.md).

## For coding agents

These jobs belong to the AI inside openctrl. Through MCP, a coding agent has no steps for files of software, long waits, pictures,
listening and drawing on the screen, because it has its own ways or gets no pictures. `draw`, `read_text`, `read_on` and `wait_for`
are there, and so are the steps for [presentations](presentations.md#for-coding-agents). All of them are in
[Steps](../reference/steps.md).
