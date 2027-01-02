# Changelog

What changed for the people who use openctrl, the newest version first. Every release has its entry here; the release script
refuses a version without one. The [notes](releases/) of a version explain more, and the app shows them before it updates.

## Not released yet

- **openctrl makes presentations.** Say "make a PPT with eight slides about water pollution", in English, Hindi, Tamil or
  another language, and a finished file opens in your presentation app. Before, the AI clicked its way through the app, asked
  how you would like to proceed, and often had nothing to show at the end. Now it only thinks of what stands on the slides, and
  openctrl writes the file. Nobody is asked how many slides, which style or whether it looks good, in both modes. The name of
  your app works instead of the word "presentation". "Add a slide about wells", "make the title on slide 3 shorter" and "put
  this picture on slide 2" change it, also days later. "Undo that" takes it back, one command each time, and "do it again"
  brings it back. If you have worked on the file yourself, it stays as it is, and the new one comes beside it. Coding agents can
  do the same over MCP. Tried with made-up apps and recorded answers, not yet with a real presentation app.
  [More](guide/presentations.md)
- **Moving the mouse pauses nothing any more.** openctrl goes on working, also if you click or turn the wheel. Esc twice and "stop"
  still stop at once, and "wait" holds it until you say "go on". Before, a movement of 24 points stopped the work and waited for
  "Resume". On Windows that came again and again.
- **Your hand at the mouse shall lead no click astray.** Every click carries its own place. Before openctrl drags, draws or points at
  something, and on Windows before each click, it waits until the mouse has been still for a moment, 2 seconds at most for one step.
  Not tried on Windows yet.
- **A click into another window does not end the work.** openctrl does not go on there. It waits until your hands have rested for
  a second, brings its own window back and goes on with the step that was not done. The same after Cmd+Tab, Alt+Tab, the Dock and
  the task bar. If you write there without a pause, it does not take the window from you, and the AI decides after 10 seconds.
  Before, the work stopped there or began anew. The picture of a long page and "insert it" do the same. It also comes back after
  you answered a question from another window, and if you went to a second window of the same app. And it never takes your window
  for a sign that something was sent. What you click while a coding agent thinks between two calls counts as well, for 2 minutes.
  Tried with a made-up desktop only, not yet on a real screen.
- **If you press something yourself in the window that openctrl works in,** it looks again before it writes or sends anything there.
  So nothing goes out twice, or to somebody else whose chat you have just opened. "Insert it" looks as well, and does not paste the
  picture if something else is open there.
- **No question any more about what you have ordered already.** The AI could still ask "Paste it into the
  document?", "How would you like to proceed?" or "Which style?". Now only a question for something that you alone know gets to you,
  such as which of two people called Sam you mean, a code that was sent to your phone, or since when the heating in your letter has
  been broken. For everything else the AI hears that it has to decide itself and go on. Before a story is begun, it may not even ask
  for the season or the name of the hero: nobody has to know how a story goes on. This also holds in Hindi, Tamil and, with the
  common words, in other languages of India. openctrl judges by the words, so in rare wordings it can take one for the other.
- **A text that you order goes into the app.** If the AI writes your story into its answer, or ends before it has typed anything,
  in whatever words, openctrl tells it that nothing is in the document yet, and it goes on. An AI that asks after every part
  whether it may continue hears each time that it has to. The same if you say "now also write a poem below it" while it works. If
  it types nothing even then, you get the text in the bar, and nothing is lost. Whoever only asks for a story or an explanation
  still gets it in the bar, also with "write a poem and read it to me", and "make it longer" after that changes it there.
- **"Don't save over the old one" loses nothing.** openctrl took it for "don't save". If an app then asked about the changes, it
  could press "Don't Save", and the new work was gone. Now it keeps both.
- **openctrl starts no program inside a document on its own.** A button such as "Enable Content" or "Enable Macros" counted as
  harmless, although it lets programs run that somebody else may have put there. Now openctrl presses it only if you say so, such as
  "enable the macros". It knows such buttons in 16 more languages. In safe mode, it asks. "Enable Editing" starts nothing
  and stays free. A coding agent decides that itself in YOLO mode, like everything else.
- **A long document no longer stops the work.** The AI gets only the beginning of a text of more than 2,000 letters. So every further
  part of a long story looked as if nothing had changed, and after three of them the task ended. Now a part that the app has taken
  counts as done, and the AI hears that only the beginning is shown. An AI that pressed Return between two paragraphs was told that
  a form may have been refused, and wrote one more part after each "done". In a document, Return now only breaks the line.
- **Long texts go in by part, not by letter.** More than 1,000 letters with line breaks are pasted in one piece, and what you had
  on the clipboard comes back, also after several parts in an app that never says whether they arrived. Before, openctrl typed them
  letter by letter, which took long, and every line break was a press of Return. openctrl also looks whether the end of the text has
  arrived. If only half of it is there, it says so and does not write it twice. "Stop" ends that look at once. Tried with made-up
  apps, not yet with a word processor on Windows or a Mac.
- **A gap in the internet does not end a long job.** openctrl tries again for 10 minutes instead of one and goes on by itself
  when the connection is back. The bar says what it waits for.
- **A password field no longer stops the work for good.** On a Mac, openctrl waits while you type a password, because nobody could
  stop it with Esc then. It said only "Your turn", and did not go on until you told it to. Now the bar says "Password field in"
  and the name of the app, and the work goes on by itself when you have left the field. A coding agent hears the reason if that
  takes too long.
- **A Codex that is too old says so.** openctrl now asks you to update it. Before, the card only said "failed to load configuration".
- **"Open" finds an app without the year or the version in its name.** Before, a number in the middle of the name had to be said,
  too. If two years of the same app are there, openctrl asks which one.
- **Two modes: YOLO and safe.** YOLO mode is the standard, and it is what openctrl did without questions: it does what you say
  from start to end. Safe mode takes the place of "Ask before paying, deleting and sending". Whoever had switched that on has
  safe mode now. **If you come from 0.1.0,** which asked everybody from the start, you have YOLO mode after this update: say "safe
  mode" if you want to be asked. Safe mode asks once, before openctrl sends something, pays, deletes, or changes who may see or do something, and about nothing
  else. Before, it also asked about a loud volume, a button without a name, an unknown word or what it did not understand. The
  question says what will happen, to whom and how much, and its button has the verb, also if the button on the screen is in Hindi,
  Tamil or another language that openctrl knows. "Go to checkout" and a "Share" that only opens a dialog are not the last step, so
  nobody is asked there. [More](guide/safety.md#yolo-mode-and-safe-mode)
- **Safe mode knows many more commands and addresses.** In a terminal it also asks before a mail goes out that you said word for
  word, and before a command that deletes on a server or in a container, empties a file, deploys, pays, opens a file or the
  firewall to others, signs in, or runs something straight from the internet. It asks before openctrl opens an address that signs
  you out, deletes, cancels or orders something. Commands of every day are not asked about. YOLO mode stays as it was. Not tried
  on Windows yet. [More](guide/safety.md#what-safe-mode-asks)
- **No AI can switch the questions off behind your back.** openctrl's own settings are closed for every AI and every agent, in both
  modes: in a terminal, in an editor, in a file window and in a dialog that saves. Before, one line in a terminal was enough if it
  wrote the path in an unusual way. The same counts for ending or uninstalling openctrl from there. Reading the settings is allowed
  now. A script that somebody wrote elsewhere can still do it. Not tried on Windows yet. [More](guide/safety.md#terminals)
- **"Show it" at the end of an order.** Nothing waits for you in YOLO mode, so you can work elsewhere meanwhile. At the end, the bar
  says what was done and in how many steps. "Show it", said or clicked, brings back the window in which the order ended, also after
  a coding agent. "Show steps" opens the list. Both are understood in Hindi and Tamil, too.
- **Words are not lost any more when something ends while you speak.** If you held the key to speak and the end of something before
  came in the middle of your sentence, the bar showed that end and forgot what you had said.
- **You change the mode by voice:** "YOLO mode", "safe mode", "stop asking me", "ask me before you send anything", and "which mode is
  on?". Also in the languages of India, and while a task runs or a coding agent works. Only you can do that, never an AI, an agent,
  a page or a file. [All sentences](reference/commands.md#yolo-mode-and-safe-mode)
- **You answer these questions without a hand.** The microphone goes on with the question, and "yes" or "no" is enough, also
  while a coding agent works. Before, a yes needed a number, and for an agent a click. "Okay" and "right" are not taken for a
  yes, because people say them to each other. While your computer plays sound, the number on the card is still needed. Return
  now answers the red buttons, too. You can repeat what shall happen: "yes, order it", "हाँ, भेज दो", "ஆமா, அனுப்பு".
- **"… and send it" at the end of a letter in Hindi is heard.** "मारा को मेल लिखो कि हम शुक्रवार को मिलेंगे, और भेज दो" wrote the mail and
  left out the sending, because everything after "कि" counted as the letter.
- **A no ends nothing.** openctrl leaves out that one step, goes on with the rest and says at the end what it left out. Before,
  the second no ended the whole task, and stopped a coding agent.
- **No question any more whether a coding agent may begin,** in both modes: not before its first step, and not after an hour's
  pause. The switch "MCP server for coding agents" is your yes. In YOLO mode, which is how openctrl begins, it is not asked
  about what it sends, pays or deletes either. Before, agents were asked about in any case. **Know what it means:** openctrl
  cannot know what you asked your agent for, so what the agent sends is done. Banks, password managers, terminals and everything
  else that openctrl never touches stay closed. The same button is not pressed twice while nothing has changed on the screen,
  and the same payment is not made again for a day. openctrl saves no picture of the whole screen for an agent, because it shows
  what is closed to it. [More](guide/mcp.md#does-openctrl-ask-you)
- **A long job goes on until it is done.** Before, openctrl stopped after 30 questions to the AI, or 120, and wanted to hear "go on".
  Now it ends by itself only if it gets nowhere. Then the AI first has to take a way that it has not tried yet. If that leads
  nowhere either, openctrl says so, and says what it tried. Before, a step that failed twice was the end at once.
- **No stop any more because a single order costs more than $1.** Only the limit for a day is left, which you set yourself, $5 at first.
  openctrl says once that it is reached, and after "go on" it does the rest. Before, it stopped again after each further dollar.
- **"Write it" or "Do it" is not asked any more** after a dictated text. A sentence that sounds like an order is done,
  everything else is written, and "scratch that" takes it back.
- **A clock on the page is no reason to do something twice.** Beside "Your tickets are held for 09:58", openctrl took the same button
  for another one each second. Now it counts as the same, for you and for agents.
- **A coding agent that gave up hears what ran,** also if it left while openctrl was reading the screen for the answer.
- **The guide tells the two kinds of questions apart:** those of openctrl, and those with which your agent asks whether it may use a
  tool. openctrl cannot switch off the second kind. [How to do that](guide/mcp.md#questions-that-come-from-your-agent)
- **Let an agent go on by voice.** After you stopped an agent, openctrl asks whether it may go on, in both modes. You can now
  say "yes" or "let it go on" instead of clicking. While your computer plays sound, it takes the number on the card. The bar listens
  for your answer by itself, as long as the question is there. And if you said no and change your mind, just tell your agent to try
  again.
- **"Stop" reaches every coding agent.** With two of them, a stop or a no to one of them hid the other, so "stop" found nothing.
  And a stop during the work of one no longer stops a second one of the same name.
- **Switching off the MCP server ends what an agent is doing.** Before, a call that ran was still finished.
- **An agent that calls while openctrl starts** hears that it is too early. Before, that counted as a stop.
- **A stopped agent stays stopped,** also if it is started again.
- **A coding agent can ask you again after a question that you missed.** Before, the one after it was not shown, and the next one
  ended with "openctrl could not go on."
- **Stop stays a stop for a coding agent.** One that gave up right after your Stop, or that you stopped in the last moment of a call,
  could simply begin again. Now openctrl asks you first whether it may go on.
- **On Windows, the bar can be pulled to another place with the mouse, also to another display.** Before, it stayed where it was. It
  also no longer leaves while the pointer is over its right or lower part, on a display where Windows shows everything larger.
- **After you have pulled the bar or clicked beside its text, you can type on.** Before, the letters went nowhere until you clicked
  into the text. On a Mac, too.
- Next: the full [benchmark](benchmarks/README.md), and repairs of what it shows.

## 0.3.0 (2027-01-01)

Repairs for Windows. On a Mac, hardly anything changes.
[Notes](releases/0.3.0.md) · [What was measured, and what was not](benchmarks/0.3.0.md)

- **On Windows, a song no longer gives commands in its quiet moments.** openctrl now listens to every program on every speaker, and
  knows for up to 3 seconds after the last sound that something plays. Before, it only measured the standard speaker at one instant.
- **"Pause the music" on Windows pauses what plays.** Before, it pressed a key that could start another player instead.
- **On Windows, openctrl reads and fills the cells of a spreadsheet app,** as it does on a Mac. Before, it saw only the names of the
  cells and could not type there.
- **"Open a new terminal" in a code editor finds the command on Windows, too,** also if the editor writes the shortcut behind the
  name.
- **On Windows, nothing is left out any more because openctrl looked at the settings or the calculator.** What stands there
  comes from the computer and not from somebody else.
- **Messages go out in chat apps on Windows that are made of web pages.** openctrl took the hint in the empty field, such as "Type a
  message", for text that was missing afterwards. It then said that nobody knows whether the letters arrived, and stopped.
- **On Windows, an entry of a list is opened and not only selected,** such as a chat or a song. Files are still only selected.
- **Menus and lists to choose from on web pages inside of apps can be seen and pressed on Windows.**
- **Dates and times on web pages can be read and set on Windows,** such as the day of a flight: "2027-01-15 14:00", or only the
  day or only the time.
- **Old fields for searching on web pages,** which lie in a list to choose from, can be filled on Windows.
- **On Windows, openctrl types and sends messages in a chat app that paints its page itself.** Before, it stopped before the first
  letter, and an invisible window could stay in front and take the clicks of the person. Such apps do not say where the keyboard is.
  So openctrl presses no single keys there and types no passwords or dates, and says so.
- **"Full screen" on Windows also works in the player, the picture viewer and the terminal of Windows.**
- **On Windows, a click at a point no longer fails because the window was just painting itself.** openctrl looks at the place again
  before it says that something has changed there. What really lies over it is still never clicked.
- **On Windows, a control that did not take a number is no longer reported as done.**
- **A coding agent that was installed on Windows while openctrl was running is found without a restart.** The settings also say that
  one inside WSL does not count.
- **A large web page that has just opened is no longer taken for an empty one on Windows.** openctrl looks a second time if the page
  was too busy to answer.
- **openctrl reads and writes the file in a code editor on Windows** if the editor is made of web pages. Some show their text only
  once a setting is on, and the [guide](guide/troubleshooting.md) says how.
- **openctrl listens on Windows while the live captions run or the screen is filmed** with the tools of Windows. Before, it took both
  for a call.
- **Shortcuts with signs such as `,` and `/` work on Windows with keyboards without Latin letters,** such as some for Hindi or Tamil.

## 0.2.0 (2026-12-31)

It does what you say without asking first, and it works in chat apps and terminals.
[Notes](releases/0.2.0.md) · [What was measured, and what was not](benchmarks/0.2.0.md)

- **No more questions.** openctrl does what you say without asking for a yes, from the first start. What you did not ask for is
  left out. Whoever wants the questions switches them on under Settings, Safety. **If you come from 0.1.0,** they stay as they
  are: switch "Ask before paying, deleting and sending" off there.
- **Chat apps are open to you** like any other app. openctrl no longer asks "Allow …?", no longer calls them private, and you can
  speak into them. Only a coding agent that uses openctrl over MCP still needs your permission for each one, in Settings, Safety.
- **Terminals are open to you**, on Macs and on Windows, also the one in a code editor. openctrl types the command, presses
  Return, waits until it has finished and tells you what came. "Check pull request 12 and tell me if CI is green" can go to a
  command or to the coding agent that you use there. It also opens one by itself if a command does your request best. What
  deletes, publishes or ends something happens only if you asked for it, and passwords stay yours. You can speak into a terminal,
  too. See [Terminals](guide/safety.md#terminals).
- **Searching in a chat app on a Mac works** where the app calls its search field only a text. Before, openctrl saw the field and
  refused to type into it.
- **"Open a new terminal" in a code editor** works on a Mac with every keyboard. Some apps write the shortcut behind the name in
  their menu, and openctrl then did not find the command. It also finds signs that a keyboard gives only for shortcuts, such as the
  one beside 1 on an Indian keyboard.
- **"Play a popular Tamil song"** opens a video site and plays one, also if you were on a website before and name no site.
- **Everyday requests get further.** 1,000 of them were tried on a pretend computer, and what went wrong most often is repaired
  first. openctrl no longer holds back a search in a shop, on a map or on a travel site, or a command that only looks, because it
  had seen your own desktop before. It answers in your language and letters up to the last word, says nothing twice, and asks
  nothing more after a question that you did not answer: it does what is most likely, and says what it took for granted.
  Before it asks which one you mean, it looks in the calendar, the mails and the contacts. A letter or a list goes into a document
  of its own, and words that were heard wrong, such as "the wife i" for the Wi-Fi, are understood more often. If the same step
  leads to the same screen for the third time, it notices that it goes round in circles and looks for another way.
- **"Open my downloads" works at once and without AI**, and so do the documents, the trash and, with the word "folder", the desktop,
  pictures, music, videos and your home folder. Before, only the AI could do it, and it sometimes said that the folder was open when
  it was only selected.
- **More orders in Indian languages count**, written in their own letters or in English ones: "laptop band kar do", "trash khali
  karo", "isko theek karo", and a message in the middle of the sentence, such as "Kim kitta naalaikku varen nu sollu".
- **A message ordered in an Indian language is sent, and not only typed.** openctrl knew too few words for "send" and "ask", and
  left the message in the field. Now it goes out if it consists of what you just said, whatever word you used for sending. "Ravi
  ku call podu", "list se sugar nikal do" and "schedule this mail for Monday" work, too.
- "Close this window" and "turn off the wifi" can never shut down the computer. A file called "Report" or "Delete me" is only a
  file, so openctrl opens and selects it like any other. It also opens the downloads, the history and the settings of a browser.
- **Bluetooth, Focus, Accessibility and Network** in the settings of a Mac are open to openctrl, so "connect my headphones" and
  "make the text bigger" get there. The pages about privacy with the same names stay closed.
- "Don't delete, publish or restart anything" counts for all of these. Before, the "don't" reached only the first one.
- **Prompts for another AI go out.** "Draw a logo using" and the name of an AI writes the prompt there and sends it. Before,
  openctrl asked "Send this message?", or left it out with the questions off.
- **"Hey openctrl"** opens the bar, and what you say in the same breath is the first command. Switch it on under Settings, Speech,
  "Listen for its name". It is off at first, because the microphone then stays on. Only your computer looks for the name, and what
  is said without it is forgotten. Your keyboard stays in the app in which you type, and the bar leaves again after 10 seconds
  without a word. See [Speaking](guide/speaking.md#its-name).
- Settings: going back to an AI takes the model that you used there, not its first one. If you change the AI or the effort by voice,
  the open window shows it at once.
- Settings: a model on your own computer is no longer shown as one that gets pictures. The row about the limit says how it is with
  OpenCode. OpenCode as a service with a key has its own name in the list, so that it can be chosen.
- A shortcut that you write into the settings file counts without a new start. If something in the file is damaged, a change by
  voice is refused with the reason, and a change in the window keeps the old file beside the new one.
- Updates: a full disk and a fault of the download page are called what they are. The bar says when a new version waits for a task.
- `openctrl --help` and `openctrl --version` answer, on Windows also in the terminal in which you type them.
- An app that is only slow is called slow. Before, openctrl could say that a button was gone, or ask whether a step had worked that
  it never began.
- In the hands-free bar, a missing permission is named in full.
- MCP: an agent hears that nobody answered a question, instead of a no that nobody gave. `see` no longer offers a picture that never
  comes, too many choices are refused instead of cut off, and the messages name the right switch.

## 0.1.0 (2026-12-31)

The first release, for Macs with Apple Silicon (macOS 14 or later) and for Windows 10 and 11. Windows came first, and the Mac
version a few hours later under the same number, once Apple had checked it.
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
- Comes with a [documentation](README.md): a guide for everybody, a reference to look things up, and pages for developers and
  coding agents.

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
