# Feature coverage: what openctrl does, and when

Date: 2026-12-28. The owner asked for a complete feature set on macOS, Windows and Linux. [Decided]

**What complete means:** every row below works on **all three systems** and has a passing test or benchmark task. Rows marked
"Mac only" or "Windows only" depend on something the others do not have. On Linux, a few rows are limited on Wayland, see
[the core design](core.md). The list is checked again before each release.

**Stages:** 1 Core on the Mac · 2 Core on Windows, and with it release 0.1.0 · 3 Core on Linux · 4 Voice · 5 Full desktop
features · 6 More connections · 7 Launch. A row in stage 1 reaches Windows in stage 2 and Linux in stage 3. From stage 4 on, all
three are built together.

## Asking and answering

| Feature | Stage |
|---|---|
| Typed commands, history with up and down arrows, example prompts | 1 |
| Add to or correct a task while it runs, or ask something: the answer shows at once and the task goes on. By voice this is built; by typing not yet | 1 |
| Answers about what is on screen, next to what they are about | 1 |
| Streaming reply cards: Markdown, copy, recall last reply, hover to pause; long replies scroll at reading speed. Built: a long reply gets more of the screen, and "scroll down" or "more" moves it | 1 |
| Remembers the conversation; start afresh at any time; history can be turned off. Built: the next command knows the last twelve of the last hour, and "forget that" begins anew; nothing of it is written to the disk | 1 |
| Understands "this" and "here": what is under the pointer, the selected text or the selected files | 1 |
| Personal memory: say "remember that ..." to add; open, clear or turn off | 5 |
| Personality, and what to call the user | 5 |

## Acting

| Feature | Stage |
|---|---|
| Open and close apps and sites, reusing an open tab. "Force quit" for an app that hangs (built) | 1 |
| Press, double-click, right-click, hover, drag, scroll, type, shortcuts, menus; select several files or rows (built) | 1 |
| Draw in drawing apps and on drawing sites, with the tools and colors that are there: lines, areas filled with color, and names in the boxes of a diagram, in Latin letters | 1 |
| See what no list of controls says, such as a photo, a drawing, a game or a timeline, and click, double-click, right-click or drag in it; keep a photo in view to draw it. Built with a fake desktop, never tried with a real AI | 1 |
| Write a program, a page or a small game in a folder of its own, open it in the code editor and in the browser, look at it and repair it; go on with it later; save a part of the picture of the screen into it. Built with a fake desktop, never tried with a real AI | 1 |
| Make a presentation of up to 200 slides from one sentence, as a file that opens in the presentation app; add, change, move and take out slides later; "undo that" and "do it again". By voice and over MCP, without a question. Tried in the presentation app of a Mac with a played AI, in no other one and not on Windows yet | 1 |
| Set fields, checkboxes, dropdowns; replace the selected text. Notices when a field cuts or changes the text, also later, and fills in codes with one box for each digit. Sets the date and time fields of a Mac (built with a fake desktop, never tried on a real page) | 1 |
| List, focus, tile, minimize and hide windows; full screen on and off (built); show the desktop; switch back; list, switch and close tabs | 1 |
| Volume, brightness, media keys, dark mode, open system settings. The volume also takes a number, the brightness only on Windows (built) | 1 |
| Screenshot of the whole screen, saved where the system saves its own, without openctrl in it; "open the screenshot" shows the last one | 1 |
| Screenshot of one app's window, by the name of the app or the one in front, with nothing else in it | 1 |
| Read text on screen (OCR), click text found by OCR, zoom for detail. Built: the words in a picture for the AI, and a click on them | 1 |
| Clipboard, never items marked secret by a password manager; copy a whole passage, off-screen parts too | 1 |
| Safe line breaks in chat apps (Shift + Enter) | 1 |
| Chat with somebody until something is agreed: wait for each answer without AI cost, answer it, stop after ten messages (built, not tried in a real chat app) | 1 |
| Code of several lines arrives in an editor as it was written, over the clipboard, which gets back what was there (built, not tried in a real editor) | 1 |
| Undo, several steps back. Today "undo that" goes to the AI, which takes back what the command before has made; a button and more than one command are not built yet | 1 |
| Everyday commands run at once on the computer, with no AI, key or cost (built, also in the words that people use, in English and nine languages of India; not tried on Windows yet) | 1 |
| Works out plain sums at once and exactly, without an AI, also in Hindi and Tamil with digits (built) | 1 |
| Browser commands: back, forward, reload, reopen tab, page zoom, private window, copy link | 1 |
| When several controls match, numbers them on screen and asks which one | 1 |
| Its own pointer on screen shows where it is about to press | 1 |
| After finishing, looks at the result once more if there is a sign that something was missed (built) | 1 |
| Very long tasks pause, say what is left and offer Continue | 1 |
| Several displays: sees and acts on the one in use; moves a window or the bar to the other one, puts two windows side by side on one, and tells the AI on which side the others are (built) | 1 |
| Works in the person's terminal, also in the one of a code editor: types a command, presses Return, waits, reads the end, and hands a request to the coding agent that runs there (built) | 1 |
| Find in page; web videos: jump forward and back, captions, full screen | 5 |
| Open the folders that everybody has, such as Downloads and the trash, by voice and without AI (built) | 1 |
| Find, read, move and reveal files; create folders; open and save dialogs | 5 |
| Shell commands and system scripts, always behind the safety rules; long ones keep running while work goes on | 5 |
| Calendar events, reminders and contacts on all three systems; the system's own shortcuts (Mac only) | 5 |
| Web search and fetching a page | 5 |
| Looking back at the last seconds of the screen | 5 |
| Background mode: works without taking the pointer where it can, and puts it back after a click | 5 |
| Spreadsheets: go to any cell, select ranges, rows and columns, fill many cells | 5 |
| Reads PDF, text, spreadsheet and slide files without opening them, and finds the answer in long ones | 5 |
| Optional: ask what was just said in a call or video, from the last 90 seconds of computer sound | 5 |

## Pictures, videos and sound

Built for 0.4.0 on macOS and Windows, and tested with made-up pictures and sound. On one Mac, tests have recorded the real screen and
the sound of the computer. On Windows, recording, cutting and saving videos pass their tests on two servers. Not tried with a real
microphone or camera yet. Linux follows with its own stage. Every tool and setting stands in [the design](pictures-and-videos.md), and
what is missing in [the plan](../plans/pictures-and-videos.md#still-open).

| Feature | Stage |
|---|---|
| Take a picture of an area, of a control by its name, or of a long page that scrolls; after some seconds; with or without the pointer; presets with a name (built, presets by voice only) | 5 |
| Take the words out of a picture or an area, into the clipboard (built) | 5 |
| An editor with 20 tools, among them arrow, text, bubble, steps, marker and hide, each by voice and with the mouse. Every mark stays changeable (built) | 5 |
| 12 effects for the whole picture; size, turning, order, lining up and groups; own styles with a name (built) | 5 |
| Copy, print, and save as PNG, JPEG or PDF. What was blacked out is in no byte of it (built, JPEG and PDF by voice only) | 5 |
| Find pictures and videos again by day, by app, by own words and by the words in the picture (built) | 5 |
| Record the screen, a window or an area with the own voice, the sound of the computer, the camera and the pointer; countdown, pause, and a sign all the time; hidden apps left out. Also only sound (built) | 5 |
| Edit videos and their sound: trim, cut out, loudness of each sound, one moment as a picture, save as MP4 or moving GIF (built) | 5 |

## Teaching, watching, repeating

| Feature | Stage |
|---|---|
| Learned tasks, repeated without AI | 1 |
| Drawing on screen: circle, box, arrow, line and words on what is there, and a board for a chart, a diagram or a few lines of text. "Clear that" takes it away. Built and tested with a fake desktop, not tried on a real screen or with a real AI | 5 |
| Drawing on screen, more: highlight, underline; add to, move or keep a drawing | 5 |
| Step-by-step help that points at each control in turn | 5 |
| Tell me when something on screen finishes; then do a follow-up command | 5 |
| Scheduled tasks and reminders | 5 |
| Skills: describe, show once, or write; run, rename and delete by saying so; optional start by itself; editor in settings | 5 |
| A phrase of the user's own starts a saved set of steps | 5 |

## Voice

| Feature | Stage |
|---|---|
| A name that wakes it, "Hey openctrl", off at first; looked for on the computer only, and not while it is locked, dark or in a call (built, tried with computer voices only) | 4 |
| Another wake word from a list or the user's own; streaming recognition on the computer; optional more accurate voice pack | 4 |
| Speech detection and end-of-sentence detection, so that nobody has to hold a key; can be turned off (built). With the built-in model, openctrl also hears whether a voice sounds finished: then it begins sooner, and otherwise it waits longer (built, tried with computer voices only) | 1 |
| Knows the names of the installed apps and of the sites the person says often, with the built-in model and only for commands (built, tried with computer voices only) | 1 |
| Acting before the user finishes | 4 |
| Keeps listening for a set time; "sleep"; ignores talk meant for others, and can be asked why it did not react | 4 |
| "Stop" is still heard while a task runs and the speech service does not work, for whatever reason; if it is not heard, the bar says so (built) | 1 |
| This computer understands what it can as long as the speech service does not work, and the service is used again by itself (built, not tried with a real refusal) | 1 |
| Stop, wait, go on and close the bar by voice, in English and eleven Indian languages (built); confirm, cancel and choose by voice, with a number for what sends, pays or deletes (built); more languages | 1, 4 |
| Spoken replies: choice of natural voices with preview and speed, or off; talking over a reply; echo removal | 4 |
| Hold a key to speak a command or to dictate into the current field, recognized on the computer; the words appear while the user speaks | 1 |
| Understands English right after installing, without a download, a key or the internet; about 70 languages after loading one small file, with twelve Indian ones; a larger model as a choice (built, tried with computer voices only) | 1 |
| Choice of microphone and language for it; Settings names the microphone that it uses instead of a headset (built) | 1 |
| Voice scrolling, also steady until the user speaks | 4 |
| Can be set to obey only one person's voice; add recordings, set up again, delete | 4 |
| Optional cloud transcription for all speech, with the user's own key, for 22 Indian languages and English, which it notices by itself; commands in any of them are understood through their English; never while a password field is active (built) | 1 |
| The same only for unclear speech | 4 |
| Keeps wireless headphones at full quality; pauses when locked or asleep; recovers when a device drops. Built for the Mac and Windows: while the computer is locked nobody is heard and a task waits, afterwards both go on, and the display stays on while openctrl listens or works, until nobody has said a word or come back from a pause for 5 minutes | 4 |
| Sound cues | 4 |
| "Show numbers" on everything clickable, press and drag by number; "show grid" for places without a name; menus of the menu bar by name and number (built) | 1, 4 |
| Clicks by name, keys, common shortcuts and typed words by voice, without AI; asks whether the next sentence belongs to the text; "mute" in a call means the own microphone; never does it in a window that came up while the person spoke; "try again" repeats what did not work; what is said while it types or an app opens is done after that (built) | 1 |
| Dictation into a named field; removes fillers, applies corrections | 4 |
| Edit text by command: change, delete, insert, capitalize and select the words that are named, and nothing else; take back what was typed last or what is selected; signs, new line or paragraph; spell a word letter by letter (built, by voice without AI, in English) | 1, 4 |
| Sites that the person says often, in a list of their own: a name that sounds almost like one of them opens that one (built) | 1 |
| Misheard names open the app, site, tab or link that sounds closest; asks when unsure | 4 |
| While media plays, only short commands such as stop, pause and louder count, and a yes with its number; during a call only stop (built) | 1 |
| The same with the wake word for everything else, and with headphones as in silence | 4 |
| Shortcuts to talk (twice to type), to turn listening fully on or off, and to mute only the microphone | 4 |
| Hover afterwards to see what was heard | 4 |
| Begins before the sentence is over: opens the app or site that is named first, and the AI already thinks at a short pause; nothing is pressed, typed or sent before the end (built) | 1 |
| New actions wait while the user speaks during a task | 4 |
| Watches a window for up to 30 minutes, such as a download, an export or another AI, without AI cost and while the person works elsewhere (built, not tried on a real download) | 1 |
| Reads a long text on the screen in parts, or only the places with certain words, without scrolling (built, not tried with a real AI) | 1 |
| Listens to what the app in front plays, up to 10 minutes at a time, and explains, sums up or writes down what is said there; only if the person asks for it, never to the microphone and never to a call (built; on a Mac a browser with a computer voice was heard and understood; not tried with an AI, nor on a Windows computer with speakers) | 1 |

## AI models and cost

| Feature | Stage |
|---|---|
| Thinks with the user's own Claude Code or Codex, on the plan they have, without a key or a tool server: finds it by itself, says what is missing, and keeps its own tools off (built; Claude Code did a whole task on a real screen, Codex only simple requests) | 1 |
| Lets the user's own Antigravity or OpenCode carry out a task, with openctrl as its only tool (built; Antigravity did made-up tasks correctly and needs 2 to 16 seconds for a reply, mostly more than 8, OpenCode was tried only with a made-up AI) | 1 |
| Changes the AI by voice: "use Claude Code", "use Codex" or any other service in the list, and "which AI are you using?" gets an answer (built; not tried with a real voice) | 1 |
| Decides in one of five ways that the person chooses, in the settings or by voice, with any AI: "AI only" (the standard), "AI only, as before", and with a key for a decision model "Decisions first", "AI and decisions together" and "Sort first". A change counts from the next order on, also in the middle of a task (built, played as whole stories with a pretend AI and a pretend service; not tried in the real app or on Windows yet) | 1 |
| Takes the decisions from Gemini, OpenAI, or Gemini, OpenAI and Jev over OpenRouter, whichever there is a key for: "take the decisions from Jev", "use the key I copied", "what are you using?"; goes on to the next source or to the AI alone if one fails or nobody can reach it, and says so once (built with pretend services; the sources themselves were tried over OpenRouter only; a Mac asks before openctrl reads the clipboard, and whether "click Allow Paste" answers that without a hand is not tried) | 1 |
| Changes between YOLO mode and safe mode by voice, in English and the languages of India, also while a task runs or a coding agent works: "stop asking me", "ask me before you send anything", "which mode is on?" (built; not tried with a real voice, and nobody who speaks the languages of India has checked the words) | 1 |
| Any model at any provider with the user's own key: 12 services in the menu, about 80 more by typing a part of the name, with some 3,000 models and their prices, the newest first; any other service or local model server by its address; quick pick that keeps no data, where the provider offers it | 1 |
| Checks whether the chosen model can see pictures and use tools, and says so if not | 1 |
| Searchable model list with prices | 1 |
| Daily spending limit and cost display; stops once for a task when the day is over the limit; says so if a model's price is unknown | 1 |
| Retries when a provider is overloaded, then offers another one the user has set up | 1 |
| Connect by pasting a key, checked at once, or by signing in where the company offers that to open-source apps | 1 |
| Page of downloaded models: size on disk, download, delete | 4 |
| The AI thinks longer for hard tasks and after a step that did not work (built, gain not measured) | 1 |
| Five levels of effort to choose from, or automatic, in the settings and by voice (built, gain not measured) | 1 |
| Stronger model for hard or stuck steps; fast modes | 5 |
| Help for local models: finds running servers, lists their models, adjusts click positions, numbered marks | 6 |
| Local click model | 6 |
| Optional small helper model: filters side talk, finds buttons faster, spots hidden instructions | 6 |

## Safety and privacy

| Feature | Stage |
|---|---|
| In safe mode: one question before sending, paying, deleting or submitting, also behind a plain "OK"; hard blocks; "always allow" only for lookups | 1 |
| Knows the common buttons for this, one-time codes and passwords also in about 25 other languages (built, not checked by native speakers) | 1 |
| YOLO mode, from the first start: works without any yes or no, and what nobody asked for is left out. Whoever wants to be asked says "safe mode" (built, not tried on Windows yet) | 1 |
| The AI asks only for what the person alone knows; it decides itself whether, where and how (built, not tried on Windows yet) | 1 |
| A long text that was ordered goes into the document part by part (built, tried with made-up apps only) | 1 |
| Writes the prompt for another AI that the person named, and sends it (built, not tried on a real site) | 1 |
| Say or type what to change in a message before it goes out | 1 |
| Stop with Esc twice; "wait" pauses; Resume; a hand at the mouse pauses nothing, and each press carries its own place; whoever clicks into another window gets nothing typed there, and openctrl brings its own back once their hands rest, also while a long page scrolls and before a picture goes into an app (built, not tried on Windows yet) | 1 |
| Password managers, authenticators, crypto wallets, blocked apps and password fields kept out; encrypted mail and messaging apps open to the user, and to a coding agent only after the user allows them | 1 |
| Bank, investment, payment, crypto and password manager sites kept out; user's own hidden sites | 1 |
| Works with charts: looks, draws lines, sets indicators, writes scripts there; never buys, sells or touches an order, also if asked (built, not tried on a real site) | 1 |
| Keys, tokens, ID and card numbers masked in screenshots (found with OCR), in text sent to the AI, in logs and history | 1 |
| Left out of its own screenshots; hidden from other people's screen sharing (Windows only), with a switch (built) | 1 |
| Software that openctrl writes stays in one folder, no file in it starts by itself, and nothing that somebody else changed is written over unseen (built) | 1 |
| Keys only in the system's own key store | 1 |
| Ignores orders hidden in pages, messages and files; after reading them, opening a site, sending, sharing, changing settings or typing elsewhere needs the user's own words for it | 1 |
| A question highlights the button it is about and can be answered with fixed keys while it has the focus, never by a program | 1 |
| Ask about a permission question before answering; the answer appears below it while it waits | 1 |
| A no skips only that step, and the same is not asked again; "stop" ends the task | 1 |
| Extra warning when a message holds private details or will be public | 1 |
| Never answers the system's own permission and password questions; leaves them to the user | 1 |
| Commands and scripts explained in plain words before approval, with the command itself one click away; a switch turns them off | 5 |
| Two modes: YOLO mode asks nothing and is the standard, safe mode asks only before it sends, pays, deletes or changes access; what is never done is the same in both | 1 |

## Connections

| Feature | Stage |
|---|---|
| Local tool server (MCP), so the user's coding agent can control the computer: many steps per call, a page of its own in the settings with copy-ready setup, also for any other app with MCP, questions of the agent shown in openctrl; asks before a step of it only in safe mode, and whether it may go on only after a stop, and both can be answered aloud (built, not tried with a real agent) | 1 |
| Hand over one command from a terminal: machine-readable output, turn and time limits, exit codes; steps that need a yes are asked in the app or refused (not built yet) | 1 |
| Browser extension: uses pages through their real controls; shows its status; stays out of private windows unless allowed | 6 |
| Optional: reads pages and opens links in background tabs through the browser's debugging port, with a small preview | 6 |
| Uses other tool servers (MCP) that the user adds | 6 |

## The app itself

| Feature | Stage |
|---|---|
| Menu bar or tray icon with status and model switch; settings; start at login; choice of shortcuts | 1 |
| Setup and permission help, with a button that opens openctrl again if a permission needs that, and a page for whoever has not installed it yet (built); keyless demo | 1, finished in 7 |
| Works with screen readers; follows the system's reduced motion setting | 1 |
| Problem report without personal content; activity log (not built yet) | 1 |
| Small floating bar: current step, typing, Stop, Resume; can stay visible and be moved (built). Undo in it: not yet | 1 |
| Errors in plain words, with one button that leads to the fix | 1 |
| After a fault of its own, openctrl starts again and brings the bar back to whoever spoke to it (built) | 1 |
| Checks for a new version, by hand or once a day, and updates with one click; signed, never while busy; a broken update goes back to the old version; the bar comes back and listens to whoever spoke to it before | 1 |
| Open the app's own settings, close its windows and move the bar by voice (built) | 1 |
| At the end of an order, by voice or click: bring back the window in which it ended, and the list of what was done (built, not tried on a real screen yet) | 1 |
| Change the app's own settings by command: the AI and its effort (built), spoken replies, background mode | 5 |
| Search inside settings | 5 |
| Updates can also install by themselves, if the user turns that on | 7 |
| Installers for all three systems, signed on macOS and Windows; ARM versions too | 7 |
| Repair button for permissions that stop working after an update (Mac only) | 7 |
| About page: version, report a problem, credits and licenses | 7 |
