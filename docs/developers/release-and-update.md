# Release and update

A pushed tag such as `v0.1.0` starts a release on CircleCI. It checks, builds, waits for the owner's yes, signs, checks again and
publishes. An installed openctrl then finds the new version by itself, loads it when the person says so, and goes back by itself
if the new one does not start.

| You want to | Read |
|---|---|
| make a release, step by step, as the owner | [Releasing openctrl](../releasing.md), the checklist. This page explains what happens there |
| know why an update did not work, as a person who uses it | [Install and update](../guide/install-and-update.md#update-inside-the-app) |
| know which script does what | [The scripts](#the-scripts) |
| know where the keys are | [Keys and where they live](#keys-and-where-they-live) |
| change the updater | [How the app updates itself](#how-the-app-updates-itself) |

**Two signatures that have nothing to do with each other:**

| | Our own key | The certificate of a system |
|---|---|---|
| Who checks it | openctrl, before it installs an update | macOS or Windows, when a person opens a file from the internet |
| Kind | ed25519, one pair for the life of the project | "Developer ID Application" from Apple. There is none for Windows |
| Without it | No update is ever installed | The system warns, or refuses the file |

## From a tag to a release

```text
ready -> check-linux, check-mac, check-windows -> build-mac, build-windows
      -> the-owner-says-yes -> sign -> check-signed -> publish
```

A job starts only when all jobs before it were successful. All of it is in [config.yml](../../.circleci/config.yml).

| Job | Computer | What it does | Stops if |
|---|---|---|---|
| `ready` | Linux | `check-release.sh`, `release-ready.sh`, `test-release.sh` | The tag is not on `main` or does not fit the version, or the benchmark page, notes, changelog, public key or the yes for a missing signature is not there, or [an order of the owner](../design/orders.md) has no test |
| `check-*` | all three | `check.sh` and [more](building-and-testing.md#scriptschecksh) | One check fails |
| `build-mac` | Mac | `test-release.sh` with a key that is thrown away, then `package-macos.sh`, without a certificate | A license is not allowed, or the build lets a program answer questions |
| `build-windows` | Windows | `package-windows.sh`, then `try-setup.ps1`: installs, installs again over a running openctrl, removes | The same, or something is left after removing |
| `the-owner-says-yes` | none | Waits for a click | Nobody clicks |
| `sign` | Mac | `sign-macos.sh`, `sign-update.sh`. **The only job with the signing keys.** It compiles nothing, so no code of others runs beside them | A key is missing or wrong, or Apple refuses |
| `check-signed` | Linux | `check-signed.sh`: reads everything with the code of an installed app. Keeps the files under "Artifacts" as `signed` | One signature, size or hash is wrong |
| `publish` | Linux | `publish.sh` | `GH_TOKEN` is missing. Then the owner publishes the same files by hand |

- No package uses anything that an earlier run has kept, because every branch could have put something there. Only the checks do.
- Every job of the release names the tag itself under `filters`. CircleCI leaves out a job that does not, whatever `when` says.
- The tag has to be exactly `v`, three numbers and two dots. There are no test versions such as `-beta`.
- A run with `run=try` builds both packages without any key, installs them and speaks to them. It cannot publish.
- Nothing starts on CircleCI for a pull request from a fork. GitHub checks those with `.github/workflows/ci.yml`, without keys.

### What is in the packages

| File on the release page | What is in it |
|---|---|
| `openctrl-{version}-macos-arm64.dmg` | `openctrl.app` and a link to Applications |
| `openctrl-{version}-windows-x64-setup.exe` | The setup, made with Inno Setup |
| `openctrl-update-{version}-macos-arm64.tar.gz`, `openctrl-update-{version}-windows-x64.tar.gz` | The same app, for updates from inside |
| `openctrl-latest` | The signed list for installed apps |
| `SHA256SUMS.txt` | The hash of every other file |

| | macOS | Windows |
|---|---|---|
| Programs | `Contents/MacOS/openctrl`, `openctrl-agent` | `openctrl.exe`, `openctrl-agent.exe` |
| Packed speech model | `Contents/Resources/speech` | `speech` |
| Licenses | `LICENSE` and `THIRD-PARTY.txt` in `Contents/Resources` | `LICENSE.txt`, `THIRD-PARTY.txt` |
| Built for | `aarch64-apple-darwin`, macOS 14.0 or later | `x86_64-pc-windows-msvc`, with everything from Microsoft inside the program |
| Name for the system | The identifier in `package-macos.sh`, the helper with `.agent` behind it | `openctrl` |
| Rights in the signature | Microphone, camera (from 0.4.0) and Apple events, in `packaging/macos/entitlements.plist` | none |
| Built with | the feature `engine`, never `benchmark` | the same |

The setup for Windows installs for one person, without administrator rights and always into `%LOCALAPPDATA%\Programs\openctrl`. It
closes a running openctrl first, and ends the helper of coding agents. An older version may be put over a newer one: that is how a
person leaves a bad one.

### How the app for the Mac is signed

1. `sign-macos.sh` makes a keychain for this one run, with a random password, and deletes it at the end.
2. `bundle-macos.sh` signs from the inside out: first the helper, then the app, with the hardened runtime and Apple's time stamp.
3. Apple checks the app (`notarytool`), and its ticket is attached, so that it also opens without internet.
4. The file for updates and the `.dmg` are packed. The `.dmg` is signed and checked by Apple as well.
5. `spctl` asks the system the question that it asks when a person opens the app.

All five Apple secrets have to be there or none. If none is there, the release stops, unless the owner agreed for this version.

## Keys and where they live

| Key | Where the secret half is | Who can use it |
|---|---|---|
| For updates | The context `release-keys` on CircleCI, and two copies of the owner that are on no computer | Only the job `sign`, only for a version tag, and nobody who looks into a running computer |
| Certificate and key from Apple | The context `release-keys` | The same |
| `GH_TOKEN` for the release page | The context `release-page`: only this repository, only its contents | Only the job `publish` |

The public half for updates is in [update.rs](../../crates/openctrl/src/update.rs), as `KEY`:

```text
d3c3a839821e0cad2298c832d1669ff9aafa5c353fedc5e7222fb3051082f14d
```

- **It can never change for apps that are out.** With another key, no installed openctrl accepts an update, and everybody has to
  install by hand.
- **Neither key alone is enough for a false update.** Whoever has the key for updates also has to get into the release page, and
  whoever gets into the release page has no key.
- No key is in the repository. `check-repo.sh` looks for things that look like one, and `new-update-key.sh` refuses to write into
  it.

## The signed list

`openctrl-latest` has the same name in every release, so an app can ask for the newest without knowing its version. First come 64
bytes with the ed25519 signature, then the text that was signed:

```json
{
  "version": "0.3.0",
  "notes": "# openctrl 0.3.0\n\nWhat is new …",
  "files": {
    "macos-arm64": {
      "name": "openctrl-update-0.3.0-macos-arm64.tar.gz",
      "size": 123456789,
      "sha256": "0000000000000000000000000000000000000000000000000000000000000000"
    },
    "windows-x64": {
      "name": "openctrl-update-0.3.0-windows-x64.tar.gz",
      "size": 123456789,
      "sha256": "0000000000000000000000000000000000000000000000000000000000000000"
    }
  }
}
```

| Field | Rule |
|---|---|
| `version` | Exactly three numbers. The app takes it only if it is higher than its own |
| `notes` | The text of `docs/releases/{version}.md`. The app shows it before it updates |
| `files` | `macos-arm64` and `windows-x64`. If a system is missing, its apps see no new version |
| `name` | A plain file name, without a folder |
| whole list | At most 64 KiB, with the signature |

## How the app updates itself

The code is in [openctrl-update](../../crates/openctrl-update/). It knows nothing about windows or the rest of the app.
[update.rs](../../crates/openctrl/src/update.rs) puts its results into words.

### Looking

| | |
|---|---|
| When | 60 seconds after the start, then it looks every hour whether a day is over. A day counts as 23 hours, so that it does not get later every day |
| Where it notes the day | The date of the empty file `looked-for-updates` in the settings folder. A look without internet does not count |
| Address | `https://github.com/marketcalls/openctrl/releases/latest/download/openctrl-latest` |
| What it sends | Only the name `openctrl` as its user agent. No version, no number, nothing about the computer |
| Limits | 10 seconds to connect, 30 seconds without a single byte. Only `https`, also after a redirect |
| Switch it off | Settings, Updates, "Check once a day". "Check now" and "Check for updates…" still work |

It loads and installs nothing until the person chooses "Update and reopen", with a click or with these words in the bar.

### Loading and checking

1. The app loads `releases/download/v{version}/{name}`. A file that is longer than the list says is not read to its end.
2. Size and SHA-256 have to be those of the signed list. Only then the code has a `Genuine`, and only that can be installed.
3. A file may have 300 MiB, and 1 GiB when it is unpacked. Only plain files and folders are allowed, and no way out of the folder.
4. Everything is unpacked next to the installed app, never over it.

### Changing places

| | macOS | Windows |
|---|---|---|
| Where it may be | Any folder, except on a disk below `/Volumes`, and except the hidden place from which macOS runs an app that nobody has moved out of the downloads | Only `%LOCALAPPDATA%\Programs\openctrl` |
| Where it unpacks | `.openctrl-update`, hidden, beside the app | `.update` inside the program folder |
| How | Both apps change places in one move, so there is never a moment without an app | File by file, because the folder is in use. The old ones go into `old`. If one fails, all go back |
| Files that are not ours | Go with the old app | Stay, such as the program that removes openctrl |
| If something still holds the folder | Up to 9 folders, with `-2` to `-9` behind the name | the same |

If openctrl is somewhere else or may not write there, it says
`openctrl cannot replace itself here, but you can load the new version from the download page.` What is left in such folders is
deleted at a later look.

### Handing over, and going back

The old version stays until the new one has shown that it runs:

1. If a task runs, it waits for its end: `It starts as soon as the task that runs now has ended.`
2. The old version starts the new one with `--updated {folder}`, and `--listens` if it was listening.
3. The new one writes the file `begun` with the number of its process, first of all.
4. When a person could use it, it writes the file `runs`.
5. The old version looks every 50 milliseconds, for 40 seconds at most. If it sees `runs`, it ends.
6. **If the new one ends, hangs or never starts,** the old version ends it, puts the old files back, and starts itself again with
   `--update-failed`. The person reads `The new version did not start, so version {now} is back. It works as before.`

That is the only way back that happens by itself. If a version runs but is bad, a person installs the older one over it, and the
project publishes a higher number. Settings, saved tasks and keys are not touched by an update.

**These options may never be dropped,** because one version writes them and another one may read them: `--updated`, `--again`,
`--after-fault`, `--listens`, `--worked`. `--update-failed` goes from the old version to itself.

### Words for each trouble

| Trouble in the code | What the person reads |
|---|---|
| No answer | `openctrl could not load it. Is this computer online? Version {now} works as before.` |
| The release page answers with a fault, or has no such file | `The download page did not give it. Please try again later. Version {now} works as before.` |
| The disk is full | `There is not enough room on the disk. Make some and try again. Version {now} works as before.` |
| Signature, size or hash is wrong | `The file is not the one we signed, so I kept version {now}. It works as before.` |
| Cannot be replaced here | `openctrl cannot replace itself here, but you can load the new version from the download page. Version {now} works as before.` |
| Did not start | `The new version did not start, so version {now} is back. It works as before.` |

### Trying an update on your own computer

Two variables count only while openctrl is built. Without them, the program knows only our key and our release page.

| Variable | Value |
|---|---|
| `OPENCTRL_TRY_KEY` | The 64 digits of another public key, as `new-update-key.sh` shows them |
| `OPENCTRL_TRY_RELEASES` | Another address in place of `https://github.com/marketcalls/openctrl/releases`. It may be plain `http` |

A server at that address has to give out `/latest/download/openctrl-latest` and `/download/v{version}/{name}`. The old version
needs both variables when it is built. The list is made with `sign-update.sh` and the other key. Never give such a build to
anybody: no script looks for it.

The rest is tested without a server and without an installed app: `cargo test -p openctrl-update`.

## The scripts

All are in `scripts/`. Each says in its first lines what it does and what it needs.

### For everybody

| Script | What it does |
|---|---|
| `check.sh` | [Everything that has to pass](building-and-testing.md#scriptschecksh) before a commit |
| `check-repo.sh` | Looks for keys, addresses and personal paths, and for links that lead nowhere |
| `dev-app.sh` | Builds and signs `target/openctrl-dev.app` for trying it out |
| `tool.sh NAME` | Prints where a tool is, and loads it into `target/tools` if it is missing. Knows `cargo-about`, `inno-setup`, `engine`, `engine-notices`, `speech`, `gh` and `openssl`. A file with another hash is never used. `openssl` is only looked for, not loaded |
| `new-models.sh` | Brings the models and prices in `third-party/models.dev` up to date. Stops if the address of a service has changed, so that no key goes to another place |

### Packages

| Script | What it does |
|---|---|
| `package-macos.sh VERSION [PROGRAMS]` | Makes the `.dmg` and the update file in `dist/`. Signs with `SIGN_AS` if that is set |
| `package-windows.sh VERSION [PROGRAMS]` | Makes the setup and the update file in `dist/`. Stops if a program needs extra files from Microsoft |
| `build-programs.sh VERSION FOLDER` | Builds both programs, with the licenses and the packed speech model |
| `bundle-macos.sh` | Puts the programs into an app and signs it |
| `pack-speech.sh FROM TO` | Copies the packed speech model with its licenses. Stops if a part is missing |
| `pack-update.sh FOLDER FILE` | Packs only plain files and folders, without names or numbers of the computer that built it |
| `licenses.sh TARGET FILE` | Writes `THIRD-PARTY.txt` from the lock file. Stops at a license that is not in `packaging/licenses/about.toml` |
| `for-people.sh PROGRAM...` | Stops if a program is a benchmark build |

### Release

| Script | What it does |
|---|---|
| `check-release.sh TAG` | Tag, version, benchmark page and `main` have to belong together |
| `release-ready.sh VERSION` | Names everything that is missing and takes a person: public key, notes, changelog, the yes for a missing signature, and a test for every [order of the owner](../design/orders.md) |
| `unsigned-ok.sh VERSION SYSTEM` | Whether `PUBLISH_UNSIGNED` names this version and this system |
| `public-key.sh` | Prints the public key that is in the code, or stops |
| `new-update-key.sh FOLDER` | Makes the key for updates. Needed once. Needs OpenSSL 3 |
| `sign-macos.sh VERSION PROGRAMS` | Signs the app in CI, lets Apple check it, and packs it again |
| `sign-update.sh VERSION FOLDER` | Writes the signed list `openctrl-latest` |
| `check-signed.sh VERSION FOLDER` | Reads a finished release like an installed app |
| `publish.sh VERSION FOLDER` | Writes `SHA256SUMS.txt` and puts all files on the release page. Nobody sees it until every file is there |

### Tries and counting

| Script | What it does | Where |
|---|---|---|
| `test-release.sh` | Shows with a key that is thrown away that everything wrong or missing stops a release. Also looks at the order in `config.yml`, and that keys are only in two jobs | anywhere |
| `try-setup.ps1`, `try-windows.ps1`, `try-speech.sh` | Install, work and remove a finished package | **Only in CI.** They replace openctrl, delete its settings, or type into what is in front |
| `ci-rust.sh` | Installs Rust | only in CI |
| `downloads.sh [--record]` | Shows how often each file was loaded. The page counts that, the app reports nothing | anywhere |
| `count-downloads.sh`, `test-downloads.sh` | Make the badges and tables from it, and try that with made-up numbers | GitHub, every six hours |

## Variables of the scripts

| Variable | Read by | Meaning |
|---|---|---|
| `UPDATE_KEY` | `sign-update.sh` | The secret key for updates, in base64 |
| `PUBLISH_UNSIGNED` | `unsigned-ok.sh` | Version and systems that may go out without a signature that the system knows, such as `0.1.0 windows`. An old yes never counts for the next version |
| `GH_TOKEN` | `publish.sh`, `downloads.sh` | For the release page |
| `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_NOTARY_KEY`, `APPLE_NOTARY_KEY_ID`, `APPLE_NOTARY_ISSUER` | `sign-macos.sh` | All five or none |
| `SIGN_AS` | `package-macos.sh` | The name of a certificate in the keychain. Without it, the app has a signature that no other Mac knows |
| `NOTARY_PROFILE`, or `NOTARY_KEY` with `NOTARY_KEY_ID` and `NOTARY_ISSUER` | `package-macos.sh` | For Apple's check |
| `ISCC` | `package-windows.sh` | Another compiler of Inno Setup than the one that `tool.sh` loads |
| `GITHUB_REPOSITORY` | `downloads.sh` | Which repository |
| `CI` | several | `true` lets the scripts run that change a computer |

## A package on your own computer

```sh
bash scripts/package-macos.sh 0.1.0       # on a Mac
bash scripts/package-windows.sh 0.1.0     # on Windows, in Git Bash
```

The version has to be the one in `Cargo.toml`. The files are in `dist/`. Without `SIGN_AS` a Mac blocks the app at first, and
macOS forgets its permissions after every new build. For trying things out, `dev-app.sh` is better.

## What 0.3.0 does not have

- A certificate for Windows, or a script that would use one. So Windows warns, and may refuse the setup where Smart App Control is
  on.
- Packages for Linux and for Macs with an Intel processor.
- The full benchmark, and the tests on the screen of a Mac. [Its page](../benchmarks/0.3.0.md) says what was run.
  `check-release.sh` only looks whether that page is there.
- An update from one published version to the next: 0.2.0 is the second one, so nobody had seen that before it came out.
