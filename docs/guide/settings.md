# Settings

**Open them** with "Settings…" in the menu of the icon, or in the bar with Command + comma (Mac) or Ctrl + comma (Windows). There
are eight pages: General, Your AI, MCP, Speech, Saved tasks, Safety, Privacy, Updates. **Every change counts at once.** There is no
button to save.

This page lists every switch, menu and button in the order of the window. "At first" is the value after a new installation. "In the
file" is the name in [the settings file](../reference/settings-file.md), for those who want to look or change it there.

## The window

| What | How |
|---|---|
| Go to a page | Click its name on the left |
| Go from control to control | Tab, and Shift + Tab back |
| Press a button or a switch | Space or Return while it is marked |
| Leave a page inside a page, such as "Permissions" | Esc, or the arrow beside the title |
| Close the window | Command + W (Mac), Ctrl + W (Windows) |

If a change cannot be written to the file, a notice says "That was not saved" with the reason, and the change does not count.

Some of it also works by voice or in the bar: "use Claude Code", "which AI are you using", "set the effort to high", "safe mode". If
the page is open, it shows at once what you changed like that. openctrl never touches its own windows. So nothing that an AI reads
on the screen changes anything there, and no coding agent can do it through openctrl.

## All settings at a glance

| Page | Setting | At first | In the file |
|---|---|---|---|
| General | Open at login | off | not in the file, the system keeps it |
| | Open the bar | Option + Space, Alt + Space | `shortcut` |
| | Keep the bar visible | off | `keep_visible` |
| | Appearance | Like the system | `appearance` |
| Your AI | Service and Model | none | `ai`, `ais_before` |
| | API key | none | not in the file, the key store of the system keeps it |
| | Effort | Automatic | `thinks` |
| | Daily limit | No limit | `daily_limit` |
| | How it decides | AI only | `decides` |
| | Decisions from | the first one with a key | `decisions_from` |
| | Key for decisions | none | not in the file, the key store of the system keeps it |
| MCP | MCP server for coding agents | off | `agents` |
| | Encrypted mail and messaging apps, for coding agents | none allowed | `messengers` |
| Speech | What understands speech | This computer | `speech.by` |
| | Language | that of the system, or with Sarvam "Whatever you speak" | `speech.language`, `speech.service_language` |
| | Listen while the bar is open | on | `speech.hands_free` |
| | Listen for its name | off | `speech.wakes` |
| | Start when you let go | on | `speech.start_at_once` |
| | Speak into any text field | Right Command, Right Ctrl | `speech.key`, `speech.only_bar` |
| | Microphone | Like the system | `speech.microphone` |
| | Sites you say often | none | `speech.sites` |
| Saved tasks | Do them again without the AI | on | `learn` |
| Safety | When it asks you | YOLO mode | `asks` |
| | Apps and sites openctrl stays out of | none added | `hidden` |
| Privacy | Hide openctrl while you share your screen (Windows) | on | `hides_from_others` |
| Updates | Check once a day | on | `check_for_updates` |

## General

### Open at login (switch, off at first)

openctrl starts when you sign in to the computer, and "waits in the menu bar until you call it." On Windows it says "next to the
clock".

- macOS keeps this in its login items, and Windows in its list of startup apps. So you can also change it there.
- On a Mac it works only for the installed app.

### Open the bar (menu)

The keys that open the bar from any app.

| macOS | Windows | |
|---|---|---|
| ⌥ Space (Option + Space) | Alt + Space | at first |
| ⌃⌥ Space (Control + Option + Space) | Ctrl + Alt + Space | |
| ⌥⇧ Space (Shift + Option + Space) | Alt + Shift + Space | |
| ⇧⌘ Space (Shift + Command + Space) | Ctrl + Shift + Space | |

Holding the same keys listens until you let go. If another app has the keys, it says "Another app uses {name}. Choose different
keys." and the old ones stay.

### Stop (cannot be changed)

Shows `esc esc`: "From any app. This one can’t be changed." See [How to stop](first-five-minutes.md#how-to-stop).

### Keep the bar visible (switch, off at first)

"Otherwise it goes away 6 seconds after the work is done." A longer text stays longer: one second more for every 15
characters beyond the first 40, and at most 60 seconds. The bar also stays while the pointer is over it or holds it, and while it
listens.

### Appearance (menu)

"Like the system" (at first), "Light" or "Dark". It is about the windows of openctrl, not about the whole system. For that, say
"dark mode".

### Permissions (macOS only)

Says "All are allowed.", "1 of 3 is missing." or "2 of 3 are missing." The button "Show" leads to the three rows "Control other
apps", "Notice Esc and the mouse" and "See the screen", each with "Allow" or a green "Allowed". openctrl looks again every second.
What each is for: [The permissions on a Mac](install-and-update.md#the-permissions-on-a-mac).

Windows needs none, so the row is missing there.

## Your AI

At first no AI is chosen. openctrl then does simple commands only. Which one fits you: [Choosing your AI](choosing-your-ai.md).

### Service (menu)

"The company or the program whose AI you want to use." The menu has, in this order:

1. The four agents: Claude Code, Codex, Antigravity, OpenCode. Those that are on your computer come first. They need no key.
2. The services: OpenRouter, Anthropic, OpenAI, Google Gemini, xAI, DeepSeek, Mistral, Groq, Together.
3. The programs that run a model on your own computer: Ollama, LM Studio, llama.cpp.
4. "Another service".

| You chose | The text below says |
|---|---|
| Claude Code, Codex | "openctrl thinks with it, on the plan that you have. No API key is needed." |
| Antigravity | "openctrl lets it do your tasks, on the plan that you have. No API key is needed. Google keeps what it is sent, also from your screen, and may improve its products with it, unless you switch that off in Antigravity." |
| OpenCode | "openctrl lets it do your tasks, with the services that you connected there. No API key is needed here. Some of its free models learn from what they are sent, also from your screen." |
| A service or a program for models | "It should work, but nobody tested it with this version yet." |
| Ollama, LM Studio, llama.cpp | Also: "Set its “context length” to 32,000 or more. With less it forgets a part of what you asked for." |
| "Another service" | "openctrl knows 84 more by name, so type a part of it. Any other works by its address, if it understands the common format of OpenAI." |

**"Another service"** opens the field "Name or address". Type a part of a name, and up to four that fit appear with "Use". Or type
the address, such as `https://ai.example/v1`, and press Return.

| The field says | Why |
|---|---|
| "This is not an address. It should look like https://ai.example/v1." | It is neither a known name nor an address |
| "An address outside of this computer has to begin with https://." | Without `https`, others in the network could read your key and your words. `http` works only for `localhost` and this computer |
| "There is more than an address in it. The key belongs in its own field." | It holds a user name, a password, a `?` or a `#` |

### Sign-in (only for an agent)

| It says | What to do |
|---|---|
| "You are signed in to {name}. That stays there, and openctrl never sees it." | Nothing |
| "{name} is not on this computer. Install it and sign in there. I notice it by myself." | Install the agent. On Windows, install it in Windows and not only in WSL |
| "Nobody is signed in to {name} yet. Its own page opens in your browser, and I notice it by myself." | Click "Sign in". Only Codex has this button |
| "Nobody is signed in to {name} yet. Open it once and sign in there. I notice it by myself." | Open the agent and sign in |

openctrl looks again every 4 seconds, and after a quarter of an hour once a minute.

### API key (only for a service)

"You get one on the website of {name}." Paste the key into the field and click "Connect". openctrl asks the service at once.

- If the key works: "Works. It is kept in the key store of your Mac, and nowhere else." On Windows: "of Windows".
- If not: "{name} did not accept this key." The key is not kept, and an older one that worked stays.
- "Change" lets you enter another key. "Remove" deletes the key, and then no AI is chosen.
- "{name} needs none." appears for a program on your own computer.

Other answers: "{name} no longer accepts your key.", "There is no internet connection.", "The answer of {name} broke off. Please try
again."

### Model (menu)

The menu shows a few that openctrl suggests, and one of them is chosen already. If you chose another one, that stands on top. The
last entry, "Another model", opens the field "Name of the model", which finds up to four that fit in the whole list of the service.

The text says what is known about it: whether it can see pictures and use tools, and what a million tokens cost. A token is a piece
of a word, and services charge for them. "Part of your plan." appears for an agent.

| Warning | What it means for you |
|---|---|
| "Can’t use tools, so it will often fail." | Choose another model |
| "Gets no pictures, so it often gets lost in apps that describe themselves badly." | Choose another one if you can |
| "The service does not say whether it can see pictures and use tools." | Try it with something small |
| "This service does not list its models, so enter the name of one." | Look for the name on the website of the service |
| "There is no model yet. Get one in that program and choose the service again, or enter a name." | Get a model in that program first |

If you go back to an AI that you used before, openctrl takes the model that you had there, if it is still offered. "Use Codex" in
the bar, typed or spoken, does the same.

### Effort (menu)

How long the AI thinks before each answer.

| | |
|---|---|
| "Automatic" (at first) | "openctrl decides: little for a few presses, more when a task is hard." |
| "Low", "Medium", "High", "Extra high", "Max" | "How long the AI thinks before every step. More makes it slower, and uses more of your plan or money." |

With OpenRouter, services with the common format and models on your own computer, it says "This AI doesn’t let openctrl choose how
long it thinks."

### Daily limit (menu)

"$1.00", "$2.00", "$5.00", "$10.00", "$20.00", "$50.00" or "No limit" (at first). With a limit, openctrl stops before a day costs more, and
tells you. Without one it never stops for the costs, and says once in the bar that a day has cost more than $5.00.

| It says | When |
|---|---|
| "$0.42 used today. openctrl tells you before going over." | openctrl knows the price of this model. The sum is an estimate from a price list |
| "$0.42 used today. There is no limit. openctrl tells you once it is more than $5.00." | There is no limit |
| "openctrl does not know what this AI costs, so it can’t tell you before a day gets expensive. Please look at your account with the service." | There is no price for it |
| "This AI tells what it costs only when it has finished. openctrl counts that and tells you before the next request, but a day can get more expensive than you allowed." | OpenCode |
| "The plan that you have with this AI pays, so there is no price here and no limit to hold. When the plan has reached its own limit, openctrl says so." | Claude Code, Codex, Antigravity |

### How it decides (one of five)

"Simple orders like “open the calculator” need no AI, whatever you choose here." For everything else there are two groups with five
ways. A click on one counts from the next task on.

| Group | Way | It says |
|---|---|---|
| AI only, "Default" | "AI only" (at first) | "Your AI decides everything else, with fewer requests." |
| | "AI only, as before" | "The way of version 0.3. It asks your AI more often." |
| AI + Decisions, "Recommended, needs a key" | "Decisions first" | "Fastest in our test. Your AI is asked when they are not sure." |
| | "AI and decisions together" | "Both begin at once. The first sure answer counts." |
| | "Sort first" | "Each order is sorted, then goes to one of the two." |

"In our test" means [our own speed test](../plans/instant-orders.md) on a pretend computer, not yet in real apps. Decisions help only
in windows whose buttons have English names. In others your AI decides alone.

What each of them means, and how to choose one by voice: [Choosing your AI](choosing-your-ai.md#who-decides).

### Decisions from (menu, only with "AI + Decisions")

"Gets your order and button names, no pictures." The menu has "Gemini", "OpenAI", "Gemini over OpenRouter", "OpenAI over OpenRouter"
and "Jev over OpenRouter". Beside each one stands "Your key is here" or "Add a key". Any of them goes with any AI.

As long as you choose none, it is the first one that there is a key for, or else Gemini. If you choose one without a key, your AI
decides alone. openctrl takes no other one instead. To let openctrl choose again, say "take the decisions from any of them".

### Key for decisions (only with "AI + Decisions")

Without a key, a field appears, such as "Google key", and says "You get one on the website of Google. Until then, your AI decides
alone." Paste the key and click "Connect", or press Return. openctrl puts one tiny question of made-up words to the
company at once, which costs far less than a cent. Only a key that works is kept.

| It says | What it means |
|---|---|
| "Ends in 4kT9 and stays in your Mac’s key store." On Windows: "in the key store of Windows" | The key is there. Of a very short one it does not show the end |
| "Asking Google." | openctrl is trying the key |
| "Google does not take this key." | It is not kept, and an older one that worked stays. Paste it again, all of it |
| "This is no Google key." or "What you copied is no key that I can use." | openctrl has sent it to nobody. By its beginning it belongs to another company, or it is no key at all |
| "Your key is kept. Add credit, and it works." | The company knows the key, and there was none before |
| In red below "Ends in 4kT9", such as "The credit at Google Gemini is used up, or a limit is reached." | The key is there, and the decisions do not come at the moment. What openctrl does then, and for how long: [Messages](../reference/messages.md#if-the-decisions-do-not-come) |
| "There is no internet connection." | The key could not be tried, so it is not kept. Paste it again later |
| "Until the key store opens, your AI decides alone." | The system did not give openctrl the key. The reason stands below it. Click "Try again" |

- **A key that you use for your AI counts here, too**, if it is from the same company, and the other way round. There is only one for
  each company. The sign-in of a coding agent is never used.
- **"Change"** lets you enter another key. "The one from before is used until a new one works." "Connect" with an empty field goes back.
- **To remove it**, choose the company under "Service" and click "Remove" beside "API key". Then no AI is chosen, so choose yours again.

## MCP

MCP is a common way in which AI programs use other programs. Here, your coding agent can work the apps on your screen through
openctrl. How to connect one, step by step: [MCP](mcp.md).

### MCP server for coding agents (switch, off at first)

"Your agent, or any other program of yours, can then work your apps and start programs. In YOLO mode it also sends, pays and
deletes there without a question to you. To stop it, say “stop”, or press Esc twice while it works. What you chose under “Your AI”
works without it."

In [safe mode](#when-it-asks-you-two-choices-yolo-mode-at-first), the second sentence is: "In safe mode openctrl asks you before it
sends, pays, deletes or changes access there, but can’t limit what the agent does with its own tools."

Switching it off counts at once, also in the middle of what an agent does: a step that has begun ends, and the rest is left out. If
you stopped an agent and changed your mind, switch it off and on, or say yes when the agent
[calls the next time](mcp.md#after-a-stop).

When it is on, these rows appear:

| Row | Button | What is copied |
|---|---|---|
| The name of an agent, with "Used openctrl last." | none | Stands first, once an agent has used openctrl since openctrl was started |
| "Claude Code" | "Copy MCP command" | `claude mcp add --scope user openctrl -- '<path of openctrl-agent>'` |
| "Codex" | "Copy MCP command" | `codex mcp add openctrl -- '<path of openctrl-agent>'` |
| "Any other app with MCP" | "Copy MCP setup" | The JSON below |

```json
{
  "mcpServers": {
    "openctrl": {
      "command": "/Applications/openctrl.app/Contents/MacOS/openctrl-agent",
      "args": []
    }
  }
}
```

On Windows, the path is that of `openctrl-agent.exe` in `%LOCALAPPDATA%\Programs\openctrl`, written out in full, and the commands
have double quotes around it.

### Encrypted mail and messaging apps

"openctrl uses them for you like any other app. Coding agents may use none." There is nothing to switch on for yourself.

This row stands on the page only while the MCP server is on. Up to version 0.3.0 it was on the page "Safety".

The button "Allow one" is about coding agents that use openctrl over MCP. It leads to a page with two lists, "Apps" (those on this
computer) and "Websites" (11 sites), with a switch for each. All are off at first: "What you ask for works in all of them. A coding
agent that uses openctrl over MCP can read and use only what you allow here. In YOLO mode it sends there without a question to you."
In safe mode it ends with "In safe mode openctrl asks you before it sends there."

In version 0.1.0 the list counts for you, too, and openctrl asks before it uses such an app for the first time.

## Speech

How to speak, with many examples: [Speaking](speaking.md).

At the top, the page says where your voice goes:

| | |
|---|---|
| "Your voice never leaves this computer" | "openctrl turns it into text right here, and listens only while you hold the key, the bar shows that it listens, or a recording runs. What openctrl cannot do by itself goes to your AI as text, while you still speak." |
| "What you say goes to Sarvam" | "openctrl sends your voice there only while you hold the key or the bar shows that it listens, and the sound of a clip if you ask what is said in it. It cannot hide anything in a voice, as it does in text. By default Sarvam keeps it for 30 days and trains its AI with it. You can turn that off in your account there." |

### What understands speech (menu)

| | |
|---|---|
| "This computer" (at first) | "It is private, costs nothing and works without the internet." |
| "Sarvam, for Indian languages" | "For Indian languages and English, also mixed. It charges you for each minute." You need an account and a key there |

### Language (menu)

**With "This computer":** "Like the system: {name}" comes first, if openctrl knows the language of your system. Then come 70
languages. openctrl does not notice by itself which one you speak, so choose the one that you will use.

| | Languages |
|---|---|
| English | English, English (India), English (United Kingdom) |
| India | Assamese, Bengali, Gujarati, Hindi, Kannada, Malayalam, Marathi, Odia, Punjabi, Tamil, Telugu, Urdu |
| A to D | Afrikaans, Albanian, Amharic, Arabic, Armenian, Belarusian, Bosnian, Bulgarian, Burmese, Cantonese, Chinese (Mandarin), Croatian, Czech, Danish, Dutch |
| E to J | Estonian, Finnish, French, French (Canada), Georgian, German, Greek, Hebrew, Hungarian, Icelandic, Indonesian, Italian, Japanese |
| K to N | Kazakh, Khmer, Korean, Kyrgyz, Latvian, Lithuanian, Macedonian, Malay, Mongolian, Norwegian |
| P to S | Persian, Polish, Portuguese (Brazil), Portuguese (Portugal), Romanian, Russian, Serbian, Sinhala, Slovak, Slovenian, Spanish (Spain), Spanish (Americas), Swedish |
| T to V | Turkish, Turkmen, Ukrainian, Vietnamese |

"Short commands without AI work in English only" for most of these. In Hindi, Marathi, Bengali, Gujarati and Punjabi, "open",
"close" and "stop" work without an AI, too.

**With Sarvam:** "Whatever you speak" (at first) notices the language by itself, also when you mix it with English. Or choose one of
Assamese, Bengali, Bodo, Dogri, English, Gujarati, Hindi, Kannada, Kashmiri, Konkani, Maithili, Malayalam, Manipuri, Marathi,
Nepali, Odia, Punjabi, Sanskrit, Santali, Sindhi, Tamil, Telugu, Urdu.

"What you say is sent twice, once for your own words and once for what they mean in English. That costs double." With "English", it
is sent once.

### On this computer (only with "This computer")

A speech model is a file that turns sound into text. One for English, Spanish, Italian and Portuguese comes with openctrl. For the
others there is one to load.

| It says | Button |
|---|---|
| "Ready, also without the internet. It came with openctrl." | none |
| "{n} MB to load once, for {language} …" | "Download". The text names the other languages that the same file understands |
| "{n} % is here.", then "Almost ready." | "Stop" |
| "{x} of {y} MB are here." | "Go on" loads the rest |
| "Ready, also without the internet." | "Delete" deletes everything that was loaded, but not what came with openctrl |
| "Ready, also without the internet. What you loaded besides is here, too." | The same "Delete". What you loaded is for another language than the one chosen now |
| "It came with openctrl. Allow what is missing below." or "It is loaded. Allow what is missing below." | On a Mac without the permission to notice the key |
| "openctrl does not know the language of your system. Choose another one above." | none |
| A reason why it did not work | "Try again" |

### A larger model

"464 MB to load once. Try it if openctrl often misunderstands you." The size depends on the language: 464 MB for English, 475 MB for
the others that have one. The row appears only for a language that a larger model understands.

Once it is loaded, it is used instead of the small one until you delete it. Two things then get lost: the larger one is not helped
by the names of your apps, nor by the sense for whether a sentence has ended.

### API key (only with Sarvam)

"You get one on the website of Sarvam." Paste it and click "Connect". Then it says "It is kept in the key store of your Mac, and
nowhere else." (on Windows "of Windows") and has the button "Remove".

| Message | |
|---|---|
| "Sarvam does not take this key." | Check that you copied all of it |
| "The credit of this account is used up." | Buy more on its website |
| "Sarvam gets too many requests from this account at the moment. Please try again in a minute." | |
| "openctrl can’t reach Sarvam. Please check your internet connection." | |
| "Sarvam has a problem at the moment. Please try again." | |

A new key is used with your next sentence, also while openctrl works on something. Without a key that works, your computer understands
what it can, see [Speaking](speaking.md#if-sarvam-does-not-work).

### Use the microphone, Notice the key (only if missing)

- "Use the microphone": "The system lets openctrl hear you only after you allow it." The button "Allow" makes the system ask, or
  opens the right page of its settings.
- "Notice the key", on a Mac: "Without this, openctrl can’t tell that you hold the key." It is the permission Input Monitoring.

### Listen while the bar is open (switch, on at first)

"Just talk, and a pause starts what you said. It stops when you close the bar, type, or say nothing for a minute." The row appears
once speech is ready.

While a [recording](videos.md#while-it-records) runs, this switch also lets openctrl hear "stop recording" with the bar closed.

As long as nothing was loaded and the microphone was never allowed, the bar does not listen by itself. Click the microphone in the
bar once, and the system asks you.

### Listen for its name (switch, off at first)

"Say “Hey openctrl”, and the bar opens. The microphone stays on for that. What is said without the name is forgotten at once, and
never leaves this computer." The row appears once speech is ready and the English model that comes with openctrl is there.

If openctrl was never allowed to use the microphone, the system asks you when you switch this on. While it is on, the sentence at
the end of the page says that openctrl listens "for its name all the time". When the microphone goes off all the same, and what it
means for a headset: [Speaking](speaking.md#its-name). While openctrl cannot understand commands, such as without a model for your
language, it does not wait for its name either.

### Give a command

Shows the keys of the bar: "Hold the keys, speak and let go."

### Start when you let go (switch, on at first)

What you said while you held the keys starts at once. "Otherwise your words wait in the bar for Return."

### Speak into any text field (menu)

"Hold the key. This only types what you say." The words go into the field with the caret, in any app, and are not a command.

| macOS | Windows |
|---|---|
| Right Command (at first) | Right Ctrl (at first) |
| Right Option | Ctrl + Alt + Space |
| Right Control | Ctrl + Shift + Space |
| Off | Off |

A hold counts from a quarter of a second, and two minutes at most. If you choose the same keys as for the bar, they belong to the
bar, and this does nothing.

### Microphone (menu)

"Like the system" (at first), or one by its name. "The one you chose (not connected)" means that openctrl uses another one until
yours is back.

With "Like the system" and a wireless headset, openctrl prefers the microphone of the computer: "Uses “{name}”, so that the music in
your headset stays good. To speak into the headset, choose it here." If there is no other one, it says "Your music sounds worse
while openctrl listens."

### Sites you say often

"Add those that are heard wrong." The button "Change" leads to a list: "If you say a name that sounds almost like one of these, this
one opens." Enter a site such as `example.com` and press Return. Anything else gives "That is not the address of a site." "Remove"
takes one out.

## Saved tasks

What openctrl remembers and how to use it: [Saved tasks](saved-tasks.md).

| Control | What it does |
|---|---|
| "Do them again without the AI" (switch, on at first) | "What worked twice for the same words is done at once the next time, and costs nothing." If it is off, nothing new is saved, and what is saved is not used. It stays in the list |
| "Only on this computer", with "3 tasks are saved." | "Delete all" deletes all of them at once |
| Each task: your words, "2 steps. Last used today." | "Delete" deletes this one |

If there is none: "Nothing is saved yet. Only tasks that are the same every time will be, such as turning on a switch."

## Safety

What openctrl never does, whatever you set here: [Safety](safety.md).

### When it asks you (two choices, YOLO mode at first)

| | |
|---|---|
| YOLO mode, with the word "Default" | "Never. It does what you say, from start to end." |
| Safe mode | "Before it sends, pays, deletes or changes access." |

- **YOLO mode** counts for everybody who has chosen nothing. openctrl does what you said without a question and without a stop. At
  the end it says what it did.
- **Safe mode** stops once, before the last step, and only if that step sends, pays, deletes or changes who may see or use
  something. Everything else goes on as in YOLO mode. The question says what, to whom and how much, and the button says what it
  does, such as "Pay" and "Don’t pay". Answer with your voice, with a click, or with the key that stands on the button. "No" leaves
  out this one step.

Below it stands: "It counts for coding agents, too. Or say “YOLO mode” or “safe mode”." Only you can change it.
Through openctrl, no [coding agent](mcp.md#does-openctrl-ask-you) can, and no text on the screen.

Up to version 0.3.0 this was a switch with the name "Ask before paying, deleting and sending". If you had switched it on, safe mode
is chosen.

Below "In both modes" stand two lists that count in either case.

### Apps openctrl stays out of

"Password managers and wallets, always." If you added some, also "You added 2 more." The button "Change" leads to a list with the
field "Add an app". Type a part of the name, and up to four apps of your computer appear with "Add". Return adds the first one. "No
app on this computer has that name." means what it says. "Remove" takes out one that you added. The ones that are always in the list
cannot be taken out.

openctrl does not open, read or work in such an app.

### Sites openctrl stays out of

"Banks, investing, payments and crypto, always." Works like the list of apps, with a field for an address such as `example.com`. A
site counts with everything below it: `example.com` also covers `mail.example.com`.

## Privacy

What leaves your computer, and what does not: [Privacy](privacy.md).

- **"What openctrl sees goes only to the AI you chose":** "Now that is {name}. Keys, tokens, ID and card numbers are masked first.
  openctrl collects no usage data." Without an AI: "You have not chosen one yet."
- **"Hide openctrl while you share your screen"** (switch, only on Windows, on at first): "It is missing in your own screenshots and
  recordings, too." Off: "Others can read what you ask and what openctrl answers." In the [pictures](pictures.md) and
  [videos](videos.md) that openctrl itself takes, it is never, whatever this switch says.
- **"Others can see openctrl"** (only on a Mac, no switch): "While you share the whole screen, they read what you ask and what
  openctrl answers. Share one window instead." On a Mac, only some apps respect the wish of a window not to be shared, so openctrl
  does not promise it.

## Updates

How an update is checked: [Update inside the app](install-and-update.md#update-inside-the-app).

| Control | What it does |
|---|---|
| "openctrl 0.3.0" with "Check now" | Looks at once: "Looking for a newer version.", then "This is the newest version." or the news |
| "Check once a day" (switch, on at first) | "Sends nothing about you or your computer." |
| "openctrl {version} is ready" | Appears if there is one, with its notes and the buttons "Update and reopen" and "Not now" |
| "More on the download page" | Appears if the notes are longer than what fits here |
| "openctrl was not updated" | With the reason, and "Open the download page" |

## What is not here

- **No setting for the stop keys.** They always work the same way.
- **No setting that lets openctrl into banks or password managers.**
- **No choice of a voice.** openctrl does not speak.
- **No way to take the settings to another computer with a click.** You can copy [the settings file](../reference/settings-file.md).
  The keys do not come along.
