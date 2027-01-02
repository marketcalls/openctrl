# Install and update

**macOS:** open the `.dmg` file, drag openctrl to Applications, open it there, and allow three things that it asks for.
**Windows:** run the setup. Windows does not know openctrl yet, so it warns: choose "More info", then "Run anyway".
**Update:** openctrl looks for a new version once a day. It installs one only after you click "Update and reopen".

Both downloads are on <https://github.com/marketcalls/openctrl/releases>.

## What you need

| | macOS | Windows |
|---|---|---|
| System | macOS 14 or later | Windows 10 or 11, 64 bit |
| Processor | Apple Silicon. There is no package for Intel | 64 bit |
| Rights of an administrator | Only if your account may not write to Applications | No. It installs for you alone |
| Internet | To download it, for an AI on the internet, and for updates | The same |
| An AI | Not for simple commands. See [Choosing your AI](choosing-your-ai.md) | The same |

There is no app for Linux yet.

## The files of a release

| File | For |
|---|---|
| `openctrl-0.3.0-macos-arm64.dmg` | Installing on a Mac |
| `openctrl-0.3.0-windows-x64-setup.exe` | Installing on Windows |
| `openctrl-update-0.3.0-macos-arm64.tar.gz` | Only for the update inside the app |
| `openctrl-update-0.3.0-windows-x64.tar.gz` | Only for the update inside the app |
| `openctrl-latest` | The signed list that installed apps read to find a new version |
| `SHA256SUMS.txt` | The checksums of the files, to check a download by hand |

## Install on a Mac

1. Download `openctrl-0.3.0-macos-arm64.dmg` and open it. A window shows openctrl and a link to Applications.
2. Drag openctrl onto Applications.
3. Open Applications, and open openctrl **there**. The system asks once whether you want to open an app from the internet.
4. The window "Welcome to openctrl" opens. [First five minutes](first-five-minutes.md) goes through it step by step.
5. Eject the disk image and delete the `.dmg` file.

The app is signed, and Apple has checked it. So macOS opens it without a detour through the system settings.

There is no icon in the Dock. openctrl is in the menu bar.

**"openctrl is not installed yet"** appears if you open it from the disk image, or before you have moved it out of the downloads.
It says "Drag it to Applications and open it there." From the disk image, there is a button "Show it in the Finder". From the
downloads there is only "Quit", because macOS does not tell the app where it lies. openctrl does not run from there, because
everything that you set up around it would lead nowhere after the next start of the computer.

## The permissions on a Mac

macOS lets no app control others without your yes. openctrl asks for three things in the first start. The microphone comes only when
you want to speak, and the camera only when you want it in a video. You see the three later under Settings, General, "Permissions",
"Show".

| In openctrl | In System Settings, Privacy & Security | Why | Without it |
|---|---|---|---|
| "Control other apps" | Accessibility | "So it can press buttons and type for you." | It can still open apps and sites, but it cannot click, type or read a window |
| "Notice Esc and the mouse" | Input Monitoring | "So you can stop it at any moment, and speak while you hold a key." | No task with an AI and no saved task starts, because you could not stop it. Short commands still work. Speaking with a held key does not |
| "See the screen" | Screen Recording, on newer systems Screen & System Audio Recording | "So it can find things. openctrl has to be opened again after this one." | It has no picture of the screen, and it takes no screenshots, pictures or videos |
| "Use the microphone", on the page Speech | Microphone | "The system lets openctrl hear you only after you allow it." | You can type, but not speak |
| No row. macOS asks when you record with the camera for the first time, from 0.4.0 | Camera | "openctrl turns the camera on only while you record a video with it. The video stays on this computer." | Videos are recorded without you in the corner, and openctrl says why |

How to allow one:

1. Click "Allow" in the row. For "Control other apps", macOS shows a question with a button that leads to the right page. For the
   other two, openctrl opens the page itself.
2. Switch on "openctrl" in that list. macOS may ask for your password.
3. Go back to openctrl. It looks again every second, and the row then says "Allowed".

**"See the screen" counts only after a new start.** After you clicked "Allow", the button in that row becomes "Open openctrl again".
Click it when the switch is on. openctrl closes, opens and shows you the permissions again. If it cannot do that at the moment, it
says "openctrl did not open again" and why:

| Reason | What to do |
|---|---|
| "A task still runs. Stop it or wait for its end, then click again." | Press Esc twice, or wait |
| "A new version is being installed. openctrl opens again by itself then." | Nothing |
| "You still use the bar. Send or delete what stands there, then click again." | Empty the bar |
| "Something that you typed in the settings is not saved yet. Save or delete it, then click again." | Look for a key or an address in a field |
| "What you typed about your AI is not saved yet. Go back and save or delete it, then click again." | The same, in the first start |
| "The system did not start it. Please quit openctrl in the menu bar, and open it yourself." | Do that |

More questions can come from macOS later:

- **Microphone:** "openctrl listens only while you hold the speech key, while its bar shows that it listens, and while a recording
  runs. Your words are recognized on this computer unless you choose a service for that, and their sound is not kept. Only a
  recording that you start yourself is kept, on this computer." Version 0.3.0 says it shorter, because it records nothing.
- **Camera:** see the table.
- **The Desktop folder:** "openctrl saves the screenshots there that you ask for." This comes with your first screenshot, if your
  Mac saves screenshots on the Desktop.
- **The Documents folder:** "openctrl saves the presentations there that you ask for." This comes with your first presentation. If you say
  no, it goes into Downloads or your home folder.
- **Control of another app:** "openctrl uses this only when you ask for something that needs it, such as dark mode." The text is in
  the app, but nothing in 0.3.0 should bring this question up: dark mode works without it.

You can take back every permission in System Settings at any time.

**In Terminal** you can see whether everything works. This prints `[yes]` or `[no]` for each of the three, whether the stop keys
arrive, and whether the app in front can be controlled. It also asks the system for what is missing. See
[Command line](../reference/command-line.md).

```
/Applications/openctrl.app/Contents/MacOS/openctrl --permissions
```

Started from Terminal, macOS may look at the permissions of Terminal instead of those of openctrl. The settings window is the surer
place to look.

## Install on Windows

1. Download `openctrl-0.3.0-windows-x64-setup.exe`. The browser may say that the file is not commonly downloaded. Choose "Keep".
2. Before you go on, you can [check the file](#check-a-download).
3. Open the file. A blue window says "Windows protected your PC". Click "More info", then "Run anyway".
4. Go through the setup. It asks for no folder and no rights of an administrator.
5. The last page says "openctrl is installed. Its icon is next to the clock, and it is in the Start menu." Leave "Open openctrl"
   ticked and finish.
6. The window "Welcome to openctrl" opens. [First five minutes](first-five-minutes.md) goes through it step by step.

**Why Windows warns:** the setup has no signature that Windows knows. That says nothing about what is in the file, only that Windows
cannot tell who made it. The checksum below tells whether the file is the one from the release page.

**Where Smart App Control is on,** Windows may refuse the setup completely, without the button "Run anyway". Then openctrl 0.3.0
cannot be installed on that computer as it is.

**The folder** is always `%LOCALAPPDATA%\Programs\openctrl`. The setup does not let you choose another one, because updates inside
the app work only there, and removing openctrl empties that folder.

**If openctrl runs already,** the setup shows that, and closes it when you agree.

**Permissions:** Windows has no switches for what openctrl does, so the first start has no such step. Two limits stay:

- openctrl cannot see or press anything in a window that runs as administrator, and it does not notice Esc while such a window is in
  front.
- Windows has one switch for the microphone: Windows settings, Privacy & security (Windows 10: Privacy), Microphone. If it is off,
  the page Speech in the settings of openctrl shows the row "Use the microphone".

## Check a download

The file `SHA256SUMS.txt` on the release page has one line for each file: its checksum, two spaces, and its name. A checksum is a
number that is computed from every byte of a file. If one byte differs, the checksum is a different one.

**macOS,** in Terminal:

```
cd ~/Downloads
shasum -a 256 openctrl-0.3.0-macos-arm64.dmg
```

**Windows,** in PowerShell:

```
cd ~\Downloads
Get-FileHash .\openctrl-0.3.0-windows-x64-setup.exe -Algorithm SHA256
```

Compare what is printed with the line for your file in `SHA256SUMS.txt`. Windows prints capital letters and the file has small ones.
That makes no difference. If the numbers differ, delete the file and load it again. If they still differ, do not open it, and
[tell us](https://github.com/marketcalls/openctrl/issues).

To check all files that you have loaded at once, on a Mac:

```
shasum -a 256 --check --ignore-missing SHA256SUMS.txt
```

It prints the name of each file and `OK`.

**What this proves:** that your file is the one on the release page. It does not prove who made it, because whoever could change the
file there could also change the list. On a Mac, the signature of the app does that, and macOS checks it when you open the app. The
updates inside the app have a signature of their own, see below.

## Update inside the app

You need to do nothing to hear about a new version. The bar says it when you open it:

> **openctrl 0.3.0 is ready**
> Takes a moment. Nothing you have set changes.
> [Update and reopen] [Not now]

(0.3.0 is only an example.) The page "Updates" in the settings has the same buttons and shows what is new.

1. Click "Update and reopen". By voice, say "update and reopen" while the bar shows it.
2. Both say "openctrl 0.3.0 is loading" and "40 % is here. openctrl reopens by itself."
3. If a task runs, openctrl waits for its end. The bar and the page "Updates" say: "It starts as soon as the task that runs now has
   ended."
4. openctrl closes and the new version opens. Your settings, saved tasks and keys stay as they are.

"Not now" puts the news away. openctrl tells you again when it looks the next time.

**To look now:** choose "Check for updates…" in the menu of the icon, or "Check now" on the page "Updates". It answers "This is the
newest version." or shows the new one with its notes.

**To switch it off:** Settings, Updates, "Check once a day". "Check now" still works.

### When it looks

- 60 seconds after its start, and then every hour, openctrl checks whether its last look is more than 23 hours ago. Only then it
  looks again.
- If there was no internet, that look does not count, and it tries again within the hour.
- It loads one small file, `openctrl-latest`, from the release page. The request holds no number for you or your computer, and not
  even your version. As with every request on the internet, the server sees your IP address.

### How an update is checked

| Step | What openctrl does | If it fails |
|---|---|---|
| 1 | Loads `openctrl-latest`, only over `https`, at most 64 KiB | "openctrl could not load it. Is this computer online? Version 0.3.0 works as before." If the page answers with a fault: "The download page did not give it. Please try again later. Version 0.3.0 works as before." |
| 2 | Checks the signature of the list (Ed25519) with a public key that is built into the app. Only the holder of the secret key can make such a signature | "The file is not the one we signed, so I kept version 0.1.0. It works as before." |
| 3 | Reads the version in the list. Only a newer one counts, so nobody can push you back to an old version with a known fault | "This is the newest version." |
| 4 | Loads the file for your system. The signed list says its name, size and SHA-256 checksum, and nothing over 300 MiB is accepted | As in step 1 or 2 |
| 5 | Compares size and checksum, and unpacks it. Links and paths that lead out of the folder are refused | As in step 2 |
| 6 | Puts the new version in place of the old one, and keeps the old one next to it | "openctrl cannot replace itself here, but you can load the new version from the download page. Version 0.3.0 works as before." If the disk is full: "There is not enough room on the disk. Make some and try again. Version 0.3.0 works as before." |
| 7 | Starts the new version and waits up to 40 seconds for its sign that it runs | The old version comes back: "The new version did not start, so version 0.3.0 is back. It works as before." |

So the page where the files are does not have to be trusted for an update. Without the secret key, a changed file is refused.
How that key is made and used: [Release and update](../developers/release-and-update.md).

### Where updating inside the app does not work

| Place | Why | What to do |
|---|---|---|
| macOS: from the disk image, or not moved out of the downloads | openctrl does not run there | Drag it to Applications |
| macOS: in a folder where you may not write | openctrl cannot replace itself | Install the new `.dmg` over it, with an account that may |
| macOS: on another disk, so anywhere under `/Volumes` | openctrl runs there, but takes the disk for a borrowed one | Move it to Applications, or replace it by hand |
| Windows: any folder but `%LOCALAPPDATA%\Programs\openctrl` | Only the setup knows that folder is openctrl's own | Use the setup |

### Update by hand, or go back to an older version

- **macOS:** quit openctrl in the menu bar. Load the `.dmg` of the version you want, drag openctrl onto Applications, and choose
  "Replace".
- **Windows:** run the setup of the version you want. It also installs an older version over a newer one.

Settings, saved tasks and keys stay. openctrl never goes back to an older version by itself. After you went back, it offers the
newer one again, so switch off "Check once a day" if you do not want that.

**"An older openctrl is still running"** means that you opened a new version while the old one runs. On a Mac: "Quit it in the menu
bar, then open this one again." On Windows: "Quit it with its icon next to the clock, then open this one again."

## Where openctrl keeps its files

### Settings and what belongs to you

macOS: `~/Library/Application Support/openctrl/`. Windows: `%APPDATA%\openctrl\`.

| File or folder | What is in it |
|---|---|
| `settings.json` | Your settings. See [The settings file](../reference/settings-file.md) |
| `settings-damaged.json` | A copy of a settings file that could not be read. Only there if that happened |
| `learned.json` | Your saved tasks, with your words. See [Saved tasks](saved-tasks.md) |
| `learned-kept.json` | Saved tasks that another version of openctrl wrote and this one cannot read. Only there if that happened |
| `slides/` | The content of the last 20 presentations that openctrl made for you, so that it can change them later |
| `spent-today.json` | The day, and how many dollars the AI has cost on it |
| `looked-for-updates` | Empty. Only its time counts: when openctrl looked last |
| `last-spoken-language` | The language that Sarvam heard last, as a code |
| `agents/` | An empty folder in which your own agent works, and the rules that openctrl gives it |
| `speech/` | macOS only: speech models that you loaded |
| `pictures/`, `recordings/` | From 0.4.0: your pictures and recordings, with everything that you can still take back. See [Pictures](pictures.md) and [Videos](videos.md) |
| `own-styles/`, `own-pictures/`, `drafts/` | From 0.4.0: what belongs to the editor for pictures |
| `asked-apps`, `asked-apps-speech` | macOS only: which apps were asked to show their controls, so that this can be taken back after a crash |
| `agents.sock`, `agents.lock` | macOS only: the line over which coding agents reach openctrl |

On a Mac, only your account can read this folder. On Windows, the folder belongs to your account as well.

### Everything else

| What | macOS | Windows |
|---|---|---|
| The app | `/Applications/openctrl.app` | `%LOCALAPPDATA%\Programs\openctrl` |
| Speech model that came with it | Inside the app, `Contents/Resources/speech` | `speech` in the folder of the app |
| Speech models that you loaded | `speech/` in the settings folder | `%LOCALAPPDATA%\openctrl\speech` |
| API keys | Keychain Access, entries named `openctrl` | Credential Manager, Windows Credentials, entries that begin with `openctrl` |
| Whether it opens at login | Kept by the system: System Settings, General, Login Items | Kept by the system: Windows settings, Apps, Startup |
| Programs and pages that it wrote for you | `openctrl-projects` in your home folder | `openctrl-projects` in your user folder |
| Screenshots, and pictures that you save | Where macOS saves its own. At first that is the Desktop | The folder Screenshots of Windows, in Pictures |
| Videos that you save | The folder Movies | The folder Videos |
| Licenses of the parts | `Contents/Resources/THIRD-PARTY.txt` in the app | `THIRD-PARTY.txt` in the folder of the app |

An API key is stored under the address of its service. On a Mac, the account of the entry is for example
`https://api.anthropic.com`. On Windows, the entry is called `openctrl https://api.anthropic.com`. A key is never in the settings
file.

## Remove everything

### macOS

There is no uninstaller. Do these steps in this order:

1. In the settings of openctrl, under General, switch off "Open at login".
2. If you connected coding agents, take openctrl out of them. For Claude Code and Codex, these commands do it in Terminal. In other
   apps, delete the entry `openctrl` in their MCP settings.

   ```
   claude mcp remove --scope user openctrl
   codex mcp remove openctrl
   ```

3. Under "Your AI", and under "Speech" if you use Sarvam, click "Remove" next to the API key.
4. Choose "Quit openctrl" in the menu bar.
5. Move openctrl from Applications to the Trash.
6. In the Finder, choose Go, "Go to Folder…", enter `~/Library/Application Support/`, and move the folder `openctrl` to the Trash.
   Your settings, saved tasks and loaded speech models are in it. So are the pictures and recordings that you never saved as a file:
   save those that you want to keep before you quit openctrl.
7. In Keychain Access, search for `openctrl` and delete what is left. Every service that you ever connected has its own entry.
8. In System Settings, Privacy & Security, take openctrl out of Accessibility, Input Monitoring, Screen Recording, Microphone and
   Camera.
9. Look at the folder `openctrl-projects` in your home folder. Your programs and pages are in it. Delete it only if you do not need
   them.

### Windows

1. If you connected coding agents, take openctrl out of them first, as in step 2 above.
2. Open Windows settings, Apps, and remove openctrl. It asks "Remove openctrl from this computer?".
3. The window "Remove openctrl" says: "Your settings, saved tasks and API keys stay on this computer, in case you install openctrl
   again. Speech models are deleted." Tick "Delete them, too" if you want those gone as well, and click "Continue".

| | Without the tick | With the tick |
|---|---|---|
| The app, `%LOCALAPPDATA%\Programs\openctrl` | deleted | deleted |
| Speech models, `%LOCALAPPDATA%\openctrl` | deleted | deleted |
| The entry that starts openctrl with Windows | deleted | deleted |
| Settings and saved tasks, `%APPDATA%\openctrl`. From 0.4.0 also your pictures and recordings there, so save the ones that you want first | stay | deleted |
| API keys in Credential Manager | stay | deleted |
| `openctrl-projects` in your user folder, screenshots, and pictures and videos that you saved | stay | stay |

For a script: with `/VERYSILENT`, nothing is asked and the settings stay. With `/VERYSILENT /REMOVESETTINGS`, they are deleted, too.
The program for it is `unins000.exe` in the folder of the app.

## If something goes wrong

| What you see | What it means |
|---|---|
| Nothing opens with Option + Space or Alt + Space, and the bar says that the keys are "taken" | Another app uses these keys. Click "Choose different keys", or open openctrl with its icon |
| A second click on the app only shows the bar | openctrl runs already. There is only ever one |
| "openctrl had a fault and started again." | It ended by itself and opened again. It does that only if it had run for at least 60 seconds |
| Anything else | See [When something does not work](troubleshooting.md) |
