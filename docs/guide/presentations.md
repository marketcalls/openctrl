# Presentations

Say what the presentation is about. openctrl writes the slides, saves them as a real file, and opens it in your presentation app. You
are asked nothing on the way, and you can change every word afterwards, by voice or in the app.

**Please read this first.** This is new after 0.3.0. It was tested with made-up apps and recorded answers of an AI, and what stands in
the files was read and compared. On one Mac it was also tried in the presentation app of the Mac, without a real AI: slides of every
kind in English, Hindi, Tamil and Arabic, a change, and "undo that". **In any other presentation app, and on Windows, nobody has tried it
yet.** So look at the first ones with care, and [tell us](https://github.com/marketcalls/openctrl/issues) what went wrong.

You need an AI for it: your own agent or a key, see [Choosing your AI](choosing-your-ai.md). Any presentation app will do that opens
files with the ending `.pptx`.

## Make one

| You say | What happens |
|---|---|
| "Make a presentation with eight slides about water pollution" | Eight slides with titles, points, a table or a big number, and notes for you as the speaker |
| "Make a PPT about our garden" | The same. Without a number, the AI decides how many slides fit |
| "पानी के प्रदूषण पर आठ स्लाइड की एक प्रेजेंटेशन बनाओ" | The slides come in the language that you speak |
| "தண்ணீர் மாசு பத்தி ஒரு ppt பண்ணு" | The same in Tamil |
| "Make a presentation in Hindi about the rivers of India" | Any language that you name |
| "Make a dark presentation about the stars" | There are three looks: white with blue, black with yellow, and cream with green |
| "Make a presentation with sixty slides about the history of the city" | The slides come ten at a time. The bar says how far it is, and the app opens once, at the end |
| "Make a presentation from this page" | The AI reads the window in front first |
| "Make a presentation about tea, but don't open it" | It is only saved, and openctrl tells you where |
| "Make a presentation about tea and send it to Mara" | Both. If it cannot be sent, you hear that |

- **You can say the name of your presentation app** instead of the word "presentation", also in Hindi and Tamil. openctrl knows the
  names of the apps that are on this computer and open such files.
- **Say everything that matters in one go:** for whom it is, how long the talk is, what must be on it. openctrl does not ask you about
  any of it.
- **The only questions that are left** are for what nobody else can know, for example what it is about if you have not said that.
- **You can change your mind while it is made:** "no, make it about rivers instead". What was there of the first one stays in Documents
  and is not opened, and openctrl tells you that.
- **"Stop"** ends it at any moment. What is written by then stays, and openctrl tells you where it is.

## Change it

The presentation in front of you is meant if openctrl made it, and otherwise the one that was made last. For any other one, say its
name. This also works hours or days later.

Say it as it comes: "slide 3 is too long", "more pictures, please" and "इसे तमिल में कर दो" are understood as well.

| You say | What happens |
|---|---|
| "Add a slide about wells" | One slide more at a fitting place. All others stay as they were |
| "Take out slide 4" | It is gone |
| "Move slide 2 to the end" | It stands at the end |
| "Make the title on slide 3 shorter" | Only this title changes |
| "Make the text on slide 5 larger" | There are three sizes: smaller, normal and larger |
| "Put this picture on slide 2", "add a slide with my last picture" | The picture that you made or opened last in openctrl, with everything that you have put on it or hidden in it. It is cut to fit and never stretched |
| "इसे प्रेजेंटेशन में डालो", "இந்த படத்தை ப்ரெசென்டேஷன்ல போடு" | The same picture or video that is in front of you, on a slide of its own. Also in Hindi and Tamil with "slide 2" |
| "Take a picture of this window and put it on slide 2" | Both in one go |
| "Translate the presentation into Tamil" | The AI writes every slide anew |
| "Shorten the presentation, and don't save over the old one", "keep the old one", "save it under a new name" | You have two files then |

openctrl closes the window of the presentation, changes the file and opens it again.

**A video gets onto a slide, too.** openctrl writes only pictures into the file. So open the presentation in its app, and say "put it on
slide 2" when the video is open in openctrl or has just been recorded. Your AI pastes it there, like into a chat. It is in the file
once you save that in the app, and then the file counts as one that you have worked on.

**If you have worked on it yourself in the meantime,** your file stays as it is, and the new one comes beside it under another name.
openctrl tells you that. What you changed by hand is only in your own file then. If your app or your cloud has only saved the same slides
once more, that counts as no work of yours. When openctrl is not sure, it takes it for yours.

**The presentation app of the Mac never writes into this file.** It keeps what you change in a document of its own, and asks you about
that when you close the window. As long as the window is open, openctrl notices your work, leaves it there and puts the new presentation
beside it. Once the window is closed, openctrl only knows its own file, and the next change goes into that, without your work. So if you
have changed slides by hand there, go on in that app, or tell openctrl what you have changed.

## Take it back

| You say | What happens |
|---|---|
| "Undo that", "take that back", "इसे वापस लो", "அதை திரும்ப எடு" | A new presentation goes into the trash. A changed one is as it was before |
| "Do it again", "I want it back", "इसे वापस लाओ", "திரும்ப கொண்டு வா" | It is there again |

- **Both need no AI,** and count for what openctrl did up to 5 minutes ago. "Undo" alone is the key of the app in front.
- **Say "undo that" once more,** and the command before it is taken back as well. It goes back one presentation or change each time, until
  something else was done before. "Do it again" brings them back one by one.
- **You can ask something in between.** "Do it again" counts until something else is done.
- **A picture that openctrl has saved in between** is one of these steps. So is what you did last in the editor or in the window for
  cutting, also if that window is still in front: "undo that" is about the last thing, wherever it was done.
- **What a coding agent made** can be taken back in the same way. If it did something else after that, such as clicking somewhere, that
  stays, and openctrl tells you so.

## Where the file is

In **Documents**, under the name of the presentation. If there is a file with this name already, the new one gets a number behind it.

- **A Mac asks once** whether openctrl may use the Documents folder. Only you can answer that, so make a small first presentation
  while you are there. If you do not allow it, the file goes into Downloads or your home folder.
- **Without a presentation app** the folder opens with the file selected, and openctrl tells you where it is. You can send the file to
  a computer that has one.
- **If you type at the moment when it is finished,** it opens at your next pause of half a second. If you make none for 5 seconds, it
  stays closed, and openctrl tells you where it is. So your sentence does not land on a slide. It is the same after "undo that".
- **For a PDF,** say "save it as a PDF". The AI uses the window of your app for that.
- **You can give the file another name.** openctrl still knows it, as long as it stays in the same folder. In another folder it does not.
- **openctrl keeps the content of the last 20** in its own folder on this computer, so that it can change them later. If you delete the
  file, this goes one to two hours later, while openctrl runs. If the whole folder is away, such as on a stick, openctrl waits 30 days for
  it. More: [Privacy](privacy.md).

## What it does not do

- **No questions, in no mode.** Nothing is sent, paid or deleted here. So openctrl does not ask, also if you have switched on "Ask
  before paying, deleting and sending".
- **No charts that can be edited, no animations, no sound, no video and no templates of your own.** Numbers come as a table or as one
  big number. You can add the rest in your app.
- **No pictures from the internet.** Only those that you have made or opened in openctrl.
- **Presentations that openctrl did not make** can only be changed in their app, click by click. That is slower and works less surely.
- **It does not check what the AI writes.** Look at numbers and names before you show them to somebody.

| Limit | |
|---|---|
| Slides in one presentation | 200 |
| Points on a slide | 8 |
| Columns | 3 |
| Table | 8 rows and 6 columns |
| Notes for a slide | 3,000 letters |

Text that is too long for a slide first becomes a little smaller. If that is not enough, it goes on on a second slide with the same
title, and nothing is lost.

## When something goes wrong

| What you see or hear | What helps |
|---|---|
| "No app on this computer shows presentations" | Install one, or open the file somewhere else |
| "The presentation could not be opened in …" | Open the file yourself. Perhaps you told openctrl to stay out of this app |
| "You were typing, so I left the presentation closed" | It is finished. Ask your AI to open it, or open the file that openctrl names |
| "The system does not let me write into your documents" | Mac: allow it under Privacy & Security, "Files and Folders". Windows: "Controlled folder access" in Windows Security |
| openctrl can change a presentation "only until openctrl ends" | Its own folder took nothing, mostly because the disk is full. Make room. The file itself is complete |
| A window for signing in or about news of the app lies on it | Say "close this window". openctrl signs in nowhere |
| The AI did something else in the app | Say "stop", and then "make a presentation about …" with the word "presentation" in it |
| "… is in Documents, with 10 slides", and nothing opened | A coding agent announced more slides and sent none for 2 minutes. Ask it to go on, or open the file yourself |
| "Add a slide" changed another presentation | Bring the right one to the front, or say its name: "add a slide about wells to Clean water" |

All sentences of openctrl stand in [Messages](../reference/messages.md).

## For coding agents

A coding agent can do the same through [MCP](mcp.md): `make_slides`, `change_slides` and `read_slides` are steps of the tool
`do_steps`. What it has to send stands in [Steps](../reference/steps.md#make_slides). It gets none of your pictures, so "put this
picture on slide 2" works only for what you say to openctrl.
