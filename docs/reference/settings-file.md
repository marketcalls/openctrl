# The settings file

openctrl keeps its settings in one JSON file. JSON is a common text format with names and values.

| System | File |
|---|---|
| macOS | `~/Library/Application Support/openctrl/settings.json` |
| Windows | `%APPDATA%\openctrl\settings.json` |

**To change it by hand: quit openctrl, edit the file, start openctrl again.** Almost everything in it can also
be set in the [settings window](../guide/settings.md). The table says "none" where the window has nothing for a key. The file holds
no API key.

## Rules for reading and writing

- The text is UTF-8 and strict JSON: no comments, and no comma after the last entry.
- A key that is missing has its first value. So `{}` is a complete file, and so is no file at all.
- openctrl writes all keys, in the order of the table below, with two spaces for each level.
- It writes a new file `settings.new` first and then puts it in the place of the old one, so there is always a complete file.
- On a Mac, the folder has the rights 0700 and the file 0600: only your account can read them.
- Every change in the settings window starts from the file as it is at that moment. So a change made by voice in between is not
  lost.

## All keys

"First value" is what counts if the key is missing.

| Key | Type and allowed values | First value | What it does | In the window |
|---|---|---|---|---|
| `first_start_done` | true or false | `false` | `false` shows the first start when openctrl opens | none |
| `ai_asked` | true or false | `false` | The first start has asked for an AI already, and goes on after that | none |
| `shortcut` | `"alt_space"`, `"control_alt_space"`, `"shift_alt_space"`, `"main_shift_space"` | `"alt_space"` | The keys that open the bar. "alt" is Option on a Mac. "main" is Command on a Mac and Ctrl on Windows | General, Open the bar |
| `keep_visible` | true or false | `false` | The bar stays when the work is done | General, Keep the bar visible |
| `appearance` | `"like_system"`, `"light"`, `"dark"` | `"like_system"` | The look of the windows of openctrl | General, Appearance |
| `ai` | null, or an [AI](#an-ai) | `null` | The AI that openctrl uses. `null` means none | Your AI, Service and Model |
| `ais_before` | A list of [AIs](#an-ai) | `[]` | The ones before it, the last one first. Going back to one with "use NAME" in the bar or in the settings window takes its model from here. At most 8 are kept, one for each service | none |
| `thinks` | null, `"little"`, `"more"`, `"much"`, `"very_much"`, `"most"` | `null` | How long the AI thinks. `null` means that openctrl decides | Your AI, Effort |
| `decides` | `"ai_only"`, `"ai_only_as_before"`, `"decisions_first"`, `"together"`, `"sort_first"` | `"ai_only"` | [How openctrl decides](#how-openctrl-decides) what comes next | Your AI, How it decides |
| `decisions_from` | null, `"gemini"`, `"openai"`, `"gemini_over_openrouter"`, `"openai_over_openrouter"`, `"jev_over_openrouter"` | `null` | Where the decision model is asked. `null` means the first one that there is a key for | Your AI, Decisions from |
| `daily_limit` | null, or a whole number of cents from 0 to 4294967295 | `null` | Before a day costs more, openctrl stops and says so, once for each task. `1000` is $10.00. `null` means no limit | Your AI, Daily limit |
| `daily_limit_is_own` | true or false | `false` | Versions until 0.3.0 wrote `500` for everybody. So `500` counts only if this is `true`, and openctrl always writes `true`. Any other limit counts in both cases | none |
| `asks` | true or false | `false` (`true` in 0.1.0) | The mode: `false` is YOLO mode, in which openctrl asks nothing. `true` is safe mode, in which it asks before it sends, pays, deletes or changes access. For the person and for coding agents. If only 0.1.0 has written the file, `true` was no choice and counts as `false` until the file is written again. Such a file has `terminal` before `hidden`. If a later version has written it, too, `true` stays | Safety |
| `hides_from_others` | true or false | `true` | Hides openctrl on a shared screen. It has an effect on Windows only | Privacy, Hide openctrl while you share your screen |
| `agents` | true or false | `false` | Coding agents, and every other program under the same account, may work through openctrl. If `asks` is off, without a question | MCP, MCP server for coding agents |
| `hidden` | A list of [apps and sites](#apps-and-sites) | `[]` | What openctrl stays out of, besides those that it always stays out of | Safety, Apps and Sites openctrl stays out of |
| `messengers` | A list of [apps and sites](#apps-and-sites) | `[]` | Encrypted mail and messaging apps that a coding agent may use. In 0.1.0 also the ones that openctrl itself may use | MCP, Encrypted mail and messaging apps |
| `learn` | true or false | `true` | Saves tasks that worked, and does them again without the AI | Saved tasks, Do them again without the AI |
| `check_for_updates` | true or false | `true` | Looks for a new version once a day | Updates, Check once a day |
| `speech` | An object, see below | see below | How you speak to openctrl | Speech |
| `presets` | A list of [ways of taking pictures](#a-way-of-taking-pictures) | `[]` | Ways of taking pictures and videos that have a name, such as "my report picture". At most 50 | none |

The words for `thinks` and what the window calls them:

| File | Window |
|---|---|
| `null` | Automatic |
| `"little"` | Low |
| `"more"` | Medium |
| `"much"` | High |
| `"very_much"` | Extra high |
| `"most"` | Max |

### How openctrl decides

Plain orders such as "open the calculator" need no AI, whatever stands here. For everything else there are five ways:

| File | Name | What it is |
|---|---|---|
| `"ai_only"` | AI only | The AI decides everything. It knows that openctrl waits after each step and checks the last one, so it is asked less often |
| `"ai_only_as_before"` | AI only, as before | The way of version 0.3: the AI is not told that, and is asked more often |
| `"decisions_first"` | Decisions first | A decision model picks each press. The AI gets what is unsure, what is held back and what is more than a press |
| `"together"` | AI and decisions together | Both begin at the same moment. The first sure answer counts |
| `"sort_first"` | Sort first | The decision model says who gets the order, and then that one does it |

The last three need a key for a decision model. Without one, the AI decides alone. `decisions_from` says from where:

| File | Name | Whose key |
|---|---|---|
| `"gemini"` | Gemini | Google |
| `"openai"` | OpenAI | OpenAI |
| `"gemini_over_openrouter"` | Gemini over OpenRouter | OpenRouter |
| `"openai_over_openrouter"` | OpenAI over OpenRouter | OpenRouter |
| `"jev_over_openrouter"` | Jev over OpenRouter | OpenRouter |

- With `null`, Gemini comes before OpenAI and OpenAI before Jev. Each one is asked at its own company first, and over OpenRouter only
  if there is no key for that.
- If you chose one and there is no key for it, the AI decides alone. openctrl does not take another one instead, because that company
  would get your order.

### Inside `speech`

| Key | Type and allowed values | First value | What it does |
|---|---|---|---|
| `by` | `"this_computer"`, `"sarvam"` | `"this_computer"` | What turns speech into text |
| `key` | null, `"right_command"`, `"right_alt"`, `"right_control"`, or `{"shortcut": "control_alt_space"}` with any value of `shortcut` | `null` | Held to speak into a text field. `null` means Right Command on a Mac and Right Ctrl on Windows |
| `only_bar` | true or false | `false` | `true` switches speaking into text fields off. That is "Off" in the window. `key` stays as it was |
| `start_at_once` | true or false | `true` | What you said to the bar with held keys starts when you let go. Otherwise it waits for Return |
| `hands_free` | true or false | `true` | The bar listens as soon as it opens |
| `wakes` | true or false | `false` | The name of openctrl opens the bar. The microphone is on all the time then |
| `microphone` | null, or the id that the system gives a microphone | `null` | `null` means the one of the system. If the one with this id is not connected, openctrl uses another one |
| `language` | null, or a [language code](#language-codes) | `null` | For speech on this computer. `null` means the language of the system |
| `service_language` | null, or a [language code](#language-codes) | `null` | For Sarvam. `null` means that it notices the language by itself |
| `sites` | A list of sites such as `"example.com"` | `[]` | A name that sounds almost like one of these opens it |

The window offers `right_command`, `right_alt` and `right_control` on a Mac, and `right_control`, `control_alt_space` and
`main_shift_space` on Windows. If `key` holds the same keys as `shortcut`, only the bar gets them.

### An AI

| Key | Type | What it is |
|---|---|---|
| `provider` | Text | The name of the service or agent, exactly as in the menu "Service", with the same capital letters |
| `address` | Text, or missing | Only for a service that openctrl does not know by name. Without it, `provider` has to be a name that openctrl knows |
| `model` | Text | The name that the service itself uses for the model |

The names in the menu are `Claude Code`, `Codex`, `Antigravity`, `OpenCode`, `OpenRouter`, `Anthropic`, `OpenAI`, `Google Gemini`,
`xAI`, `DeepSeek`, `Mistral`, `Groq`, `Together`, `Ollama`, `LM Studio` and `llama.cpp`. The further names that openctrl knows are
in the file `third-party/models.dev/models.tsv` of the source code: on the lines that begin with `= `, from there to the first tab.
`OpenCode` without an address is always the agent. The service of the same name is called `OpenCode with a key`.

```json
{"provider": "Claude Code", "model": "sonnet"}
```

```json
{"provider": "Anthropic", "model": "claude-sonnet-5-6"}
```

```json
{"provider": "ai.example", "address": "https://ai.example/v1", "model": "small"}
```

- An address has to begin with `https://`. `http://` is allowed only for `localhost` and other addresses of the same computer. It
  holds no user name, no password, no `?` and no `#`.
- With an `address`, `provider` is only the name that you see. Even `"Codex"` is then a service, not the agent.
- **The API key is not here.** If the key store has no key for that address, openctrl says so when a task starts. Enter it in the
  window, under "Your AI".

### Apps and sites

`hidden` and `messengers` hold apps and sites in one list. Capital letters make no difference.

| Entry | Covers |
|---|---|
| macOS: the bundle id of an app, such as `"com.example.notes"` | That app, and ids that go on with `.`, `-` or `!`, such as `com.example.notes.helper` |
| Windows: the file name of a program, such as `"notes.exe"` | Every program with that file name |
| Windows: the package family name of an app from the store, such as `"example.notes_8wekyb3d8bbwe"` | All apps of that package. With `!app` at the end, only that one |
| A site, such as `"example.com"` | That host with and without `www.`, and every host below it, such as `mail.example.com` |

To find the id of an app:

- macOS, in Terminal: `osascript -e 'id of app "Calculator"'` prints `com.apple.calculator`.
- Windows: Task Manager, "Details", shows the file names. For apps from the store, this shows the family name in PowerShell:
  `Get-AppxPackage *calculator* | Select PackageFamilyName`

An app or site that openctrl always stays out of cannot be opened with `messengers`. That works only for the encrypted mail and
messaging apps. See [Safety](../guide/safety.md).

### A way of taking pictures

Each entry of `presets` has a `name`, as you say it but without "my", and a `way`. What is missing in the way has its first value.

| Key | Type and allowed values | First value | What it does |
|---|---|---|---|
| `what` | `"area"`, `"window"`, `"screen"`, `"long_page"`, `"words"`, `"video_of_area"`, `"video_of_window"`, `"video_of_screen"`, `"only_sound"` | `"area"` | What is taken |
| `pointer` | true or false | `false` | The pointer is in the picture. Not for only sound |
| `wait_seconds` | A whole number | `0` | How long openctrl waits before it takes it |
| `then` | `"edit"`, `"copy"`, `"save"` | `"edit"` | What happens right after that |
| `saved_as` | null, `"png"`, `"jpeg"`, `"pdf"` | `null` | How it is saved. `null` means as always |
| `my_voice` | true or false | `false` | Only for a video and for only sound: what you say is in it |
| `computer_sound` | true or false | `false` | Only for a video and for only sound: what the computer plays is in it |
| `camera` | true or false | `false` | Only for a video: the picture of the camera is in it |

### Language codes

For `speech.language`:

`en-US` `en-IN` `en-GB` `hi-IN` `as-IN` `bn-IN` `gu-IN` `kn-IN` `ml-IN` `mr-IN` `or-IN` `pa-IN` `ta-IN` `te-IN` `ur-IN` `af-ZA`
`sq-AL` `am-ET` `ar-AR` `hy-AM` `be-BY` `bs-BA` `bg-BG` `my-MM` `yue-HK` `zh-CN` `hr-HR` `cs-CZ` `da-DK` `nl-NL` `et-EE` `fi-FI`
`fr-FR` `fr-CA` `ka-GE` `de-DE` `el-GR` `he-IL` `hu-HU` `is-IS` `id-ID` `it-IT` `ja-JP` `kk-KZ` `km-KH` `ko-KR` `ky-KG` `lv-LV`
`lt-LT` `mk-MK` `ms-MY` `mn-MN` `nb-NO` `fa-IR` `pl-PL` `pt-BR` `pt-PT` `ro-RO` `ru-RU` `sr-RS` `si-LK` `sk-SK` `sl-SI` `es-ES`
`es-US` `sv-SE` `tr-TR` `tk-TM` `uk-UA` `vi-VN`

For `speech.service_language`:

`en-IN` `hi-IN` `as-IN` `bn-IN` `brx-IN` `doi-IN` `gu-IN` `kn-IN` `ks-IN` `kok-IN` `mai-IN` `ml-IN` `mni-IN` `mr-IN` `ne-IN` `or-IN`
`pa-IN` `sa-IN` `sat-IN` `sd-IN` `ta-IN` `te-IN` `ur-IN`

What each is called: [Settings, Language](../guide/settings.md#language-menu).

A code of another country counts as the nearest one here, such as `de-AT` as `de-DE`. With a code in `language` that openctrl does
not know, it does not understand speech until you choose another one. A code in `service_language` that it does not know counts as
`null`.

## A complete example

Every key is here. The file of a new installation has the first values from the table instead.

```json
{
  "first_start_done": true,
  "ai_asked": true,
  "shortcut": "control_alt_space",
  "keep_visible": false,
  "appearance": "dark",
  "ai": {
    "provider": "Claude Code",
    "model": "sonnet"
  },
  "ais_before": [
    {
      "provider": "ai.example",
      "address": "https://ai.example/v1",
      "model": "small"
    }
  ],
  "thinks": null,
  "decides": "ai_only",
  "decisions_from": null,
  "daily_limit": 1000,
  "daily_limit_is_own": true,
  "asks": true,
  "hides_from_others": true,
  "agents": true,
  "hidden": [
    "com.example.diary",
    "example.org"
  ],
  "messengers": [],
  "learn": true,
  "check_for_updates": true,
  "speech": {
    "by": "this_computer",
    "key": "right_alt",
    "only_bar": false,
    "start_at_once": true,
    "hands_free": true,
    "wakes": false,
    "microphone": null,
    "language": "en-GB",
    "service_language": null,
    "sites": [
      "example.com"
    ]
  },
  "presets": [
    {
      "name": "report picture",
      "way": {
        "what": "window",
        "pointer": false,
        "wait_seconds": 3,
        "then": "copy",
        "saved_as": null,
        "my_voice": false,
        "computer_sound": false,
        "camera": false
      }
    }
  ]
}
```

What it says: Control + Option + Space opens the bar. openctrl is dark and uses Claude Code. A day may cost $10.00 before it asks,
which counts only if the AI has a price. Coding agents may connect. openctrl stays out of one more app and one more site. Holding
Right Option writes what you say into a text field, in British English. "Take my report picture" takes the window after 3 seconds
and copies it.

A small file is enough, too. This one changes two things and leaves everything else at its first value:

```json
{"appearance": "dark", "check_for_updates": false}
```

It also shows the first start again, because `first_start_done` is missing.

## Unknown and damaged content

| In the file | What openctrl does |
|---|---|
| A key that openctrl does not know, at the top level | Keeps it and writes it back at the end. So a newer version finds its keys again after you went back to an older one |
| An unknown key inside `speech` or an AI | Ignores it. It is gone after the next change |
| A wrong value, such as `"appearance": 7` | That key has its first value again. All other keys stay |
| A wrong value inside `speech` | All of `speech` has its first values again |
| One wrong entry in `ais_before` | The whole list is empty again |
| An entry in `hidden` or `messengers` that is no text | The other entries stay, but the list counts as damaged |
| An entry in `presets` with a wrong value | The same. The entry is gone, the others stay |
| No JSON at all, an empty file, or a list instead of an object | Everything has its first value again |

**What happens then,** when openctrl starts or its settings are read for the window:

1. The damaged file is copied to `settings-damaged.json` in the same folder. An older copy there is replaced.
2. The repaired file is written.
3. openctrl says once: "Some of your settings were damaged and have their first value again." If `hidden` or everything was damaged,
   it adds: "Please check under Safety which apps and sites openctrl stays out of."

To repair it by hand: quit openctrl, correct the text in `settings-damaged.json`, save it as `settings.json`, and start openctrl
again.

**If the file cannot be opened at all,** openctrl tries four times, 100 ms apart. Then it says "Your settings could not be read, so
the first ones apply. Please check under Safety which apps and sites openctrl stays out of." and the reason in brackets. With the
next change in the window, the old file is renamed to `settings-damaged.json`.

**If an entry gets damaged while openctrl runs,** a change by voice is refused: "Your settings could not be saved: “daily_limit”
in the file is damaged. Start openctrl again, and it gets its first value." A change in the window counts. The damaged entry has
its first value then, and the old file is copied to `settings-damaged.json` as well.

**A task does not start** while the file cannot be read, or while `hidden` or everything in it is damaged. The bar says "I can’t
read your settings", "They say which apps and sites I must stay out of. Please start openctrl again."

## When a change by hand counts

It is best to quit openctrl first. If it runs, this is when it notices a change in the file:

| Key | Counts |
|---|---|
| `ai`, `thinks`, `decides`, `decisions_from`, `daily_limit`, `asks`, `hidden`, `messengers`, `learn` | From the next task on, and from the next call of a coding agent on |
| `agents` | At the next call of a coding agent |
| `speech.by`, `speech.language`, `speech.service_language`, `speech.microphone`, `speech.sites` | When it listens the next time |
| `speech.key`, `speech.only_bar`, `speech.wakes` | Within a minute |
| `shortcut`, `keep_visible`, `appearance`, `hides_from_others`, `check_for_updates`, `speech.start_at_once`, `speech.hands_free` | When a task or a command ends, or the settings window is opened |
| `first_start_done`, `ai_asked` | After a new start |
| `presets` | The next time that one of them is asked for |

## What is not in this file

| What | Where it is |
|---|---|
| API keys | macOS: Keychain Access, entries `openctrl`. Windows: Credential Manager, entries that begin with `openctrl` |
| Open at login | The system keeps it |
| Saved tasks | `learned.json` in the same folder |
| What today has cost | `spent-today.json` in the same folder |
| Permissions on a Mac | The system keeps them |
| Speech models | See [Where openctrl keeps its files](../guide/install-and-update.md#where-openctrl-keeps-its-files) |

## In the source code

| What | File |
|---|---|
| The keys, their types and first values | `crates/openctrl-core/src/settings.rs`, `Settings` and `Speech` |
| Reading, repairing and writing the file | `crates/openctrl/src/home.rs` |
| The folder | `crates/openctrl/src/system.rs` |
| The ways to decide and where a decision model is asked | `crates/openctrl-core/src/decisions.rs`, `Deciding` and `DecisionsFrom` |
| The keys to hold | `crates/openctrl-core/src/hold.rs`, `HoldKey` |
| The ways of taking pictures | `crates/openctrl-core/src/preset.rs`, `Preset` and `Way` |
| How an entry of `hidden` is compared | `crates/openctrl-core/src/safety/places.rs`, `is_app` and `is_site` |

How to add a setting: [Extending openctrl](../developers/extending.md).
