# Releasing openctrl

A pushed version tag such as `v0.1.0` starts the workflow "Release". It tests, builds, signs, checks and publishes without
another question, except for one yes from the owner before anything is signed. People may install the result within minutes.

| Step | What it does | Stops if |
|---|---|---|
| Ready | Looks for the right version, the benchmark, the notes and the key | One is missing, or the notes are not final |
| Test | All checks on macOS, Windows and Linux | One fails |
| Windows screen | Presses and types in a real window on Windows, and stops there | One fails |
| Build | Makes the packages. On Windows it also tries the setup | A license is not allowed, or something is left |
| Sign | Waits for the owner. Then signs the Mac app and the list that installed apps read | A certificate or key is missing |
| Check | Reads the finished files with the same code as an installed app | One size, hash or signature is wrong |
| Publish | Puts everything on the release page at once | |

What comes out, with 0.1.0 as an example:

| File | For |
|---|---|
| `openctrl-0.1.0-macos-arm64.dmg` | People with a Mac |
| `openctrl-0.1.0-windows-x64-setup.exe` | People with Windows |
| `openctrl-update-0.1.0-….tar.gz` | Updates from inside the app. The other name keeps them apart in the download numbers |
| `openctrl-latest` | The signed list with the newest version, its notes, and the hash of each update file |
| `SHA256SUMS.txt` | Anyone who wants to compare a download |

## A version to try out

On GitHub: Actions, Release, Run workflow. It builds the packages and keeps them for two weeks at the bottom of its page, as
`try-windows-x64` and `try-macos-arm64`. It knows no keys and cannot publish. It also shows what a real release would still
miss. It leaves out the tests, so look at the checks of the same commit, too.

At the end it installs both packages and speaks to them: a computer voice reads a sentence, and the installed app has to
understand every word. A real release does not do this, so start a try before each one.

When GitHub has no free Mac, a job ends after about 20 minutes with "The job was not acquired by Runner". Nothing is wrong
then: click "Re-run failed jobs".

## Once, before the first release

**1. A protected place for the keys.** On GitHub: Settings, Environments, New environment, with the name `release`.

- Required reviewers: yourself. Then nothing is signed without your click.
- Deployment branches and tags: "Selected branches and tags", and add only the tag rule `v*`.

Also under Settings, Rules, Rulesets: a rule for tags `v*`, so that only you can create, move or delete them.

**2. The key for updates.** An installed app accepts an update only if this key signed it. In Terminal, in this folder:

    bash scripts/new-update-key.sh ~/openctrl-key

It ends with `KEY READY` and shows a line for `crates/openctrl/src/update.rs`. That line is public and goes into the repository.
The file it names is secret. Give it to GitHub:

    gh secret set UPDATE_KEY --env release < ~/openctrl-key/openctrl-update-key.pem

Then copy the file to two USB sticks, keep them in two places, and delete it from the computer. GitHub never shows it again.

- **Lost, on GitHub and on both sticks:** no installed app accepts another update. Everybody has to install openctrl again by
  hand.
- **Stolen:** the same. Take it out of GitHub, make a new one, and ask everybody to install the next version by hand. Until then
  a thief could send them a false update, but only by also getting into the release page.

**3. Apple.** This needs a paid Apple Developer account. Without it, see "Without a signature" below.

- In the account, make a certificate of the kind "Developer ID Application". In Keychain Access, export it with its key as a
  `.p12` file with a password. Keep this certificate: after a change, people have to give openctrl its permissions again.
- In App Store Connect, under Users and Access, Integrations, make a key for the API. It is a `.p8` file that loads only once.
- Put these five into the environment `release`, all or none:

| Secret | What it is |
|---|---|
| `APPLE_CERTIFICATE` | The `.p12` file as text: `base64 -i certificate.p12` |
| `APPLE_CERTIFICATE_PASSWORD` | Its password |
| `APPLE_NOTARY_KEY` | The text in the `.p8` file |
| `APPLE_NOTARY_KEY_ID`, `APPLE_NOTARY_ISSUER` | What App Store Connect shows next to it |

**4. Windows.** There is no certificate yet, and no script that would use one. The design wants one before the first release.

## Without a signature

A release stops when the system would not know who made it. To publish it anyway, set a variable, not a secret: Settings,
Secrets and variables, Actions, Variables, `PUBLISH_UNSIGNED`. It names the version and the systems, and counts only for that
version:

    0.1.0 windows          or          0.1.0 macos windows

Updates stay safe: apps check our own key, with or without these certificates. But the first installation looks bad:

- **Windows:** the browser may say that the file is not commonly downloaded, and offers "Keep". Then a blue window says
  "Windows protected your PC". "More info" shows the button "Run anyway". Where Smart App Control is on, Windows may refuse it
  completely.
- **Mac:** macOS says that it cannot check openctrl. The person has to open System Settings, Privacy & Security, and click "Open
  Anyway". Worse, macOS forgets the permissions for openctrl after every update.

Say so in the notes and on the page where people download it.

## Each release

1. Look at what [core.md](design/core.md) asks for: the limit for correct tasks and every safety test. If one fails, there is
   no release.
2. Run `scripts/new-models.sh`, so that the newest models and prices are in. Read the rules of the AI companies again, as the
   design asks, and test the three providers.
3. Publish the benchmark as `docs/benchmarks/0.1.0.md`.
4. Set the version in `Cargo.toml`, under `[workspace.package]`, and run `cargo check` so that the lock file follows.
5. Write the notes in `docs/releases/0.1.0.md`. People see them in the app before they update. Take out the line that says
   "Not final".
6. Push to `main`. When it is green, start a try, install both packages on real computers, and use them.
7. On a Mac, run the tests that need its screen, because GitHub leaves them out. First open System Settings, Privacy & Security,
   and allow Terminal under Accessibility, Input Monitoring and Screen Recording. Then start one after the other, and do not
   touch the keyboard or the mouse until both have ended:

       cargo test -p openctrl-desktop mac::on_screen -- --ignored --test-threads=1
       cargo test -p openctrl-desktop stop:: -- --ignored --test-threads=1

   The first presses and types in a small window of its own, and shows that nothing more happens after Stop. The second shows
   that openctrl notices Esc twice. Both have to say `test result: ok`. If one does not, there is no release.
8. Tell the owner. Then:

       git tag v0.1.0
       git push origin v0.1.0

9. Say yes when GitHub asks. When it is done, install openctrl from the release page, and let an older version update itself.

## Taking a bad version back

    gh release edit v0.2.0 --draft

Now nobody can load it, and new people get the version before it. `gh release list` should show that one as "Latest". Next:

- **Whoever has the bad version keeps it,** because an app never goes back by itself. So publish 0.2.1 soon: the fix, or the
  old code with a higher number. Never use a version number twice.
- **Whoever cannot wait** can install the older version over it. The settings stay.
- **If it was the first version,** apps say that they could not load the list until there is a new one.

## The licenses of others

`THIRD-PARTY.txt` is in every package: next to the program on Windows, in `Contents/Resources` on a Mac. `scripts/licenses.sh`
makes it from the lock file. The licenses that may be in the app are in [about.toml](../packaging/licenses/about.toml). Before
one is added, a person reads it. Parts that are not written in Rust need their text in `packaging/licenses/more/`, as a `.txt`
file.

The engine for the large speech models is such a part. It is inside the program and brings no files of its own. With a new
version of it, look at what it contains, change the texts in that folder, and change the version of ONNX Runtime in
`scripts/tool.sh`, which loads the long list of its makers. Until `sherpa-onnx.txt` names the new version, no package gets built.

What lies in `third-party/` needs such a file, too, with the name of its folder. Without it, no package gets built either.

## What the app brings along for speech

Two files, together about 40 MB: the small model for English and the one that tells speech from noise. They are not in the
repository. `scripts/tool.sh speech` loads them, compares size and SHA-256 with those in `crates/openctrl-speech/src/small.rs`, and
puts them into `target/tools/speech`. The build does that by itself, and stops if one is missing. In the package they are in
`Contents/Resources/speech` on a Mac and in `speech` next to the program on Windows. `third-party/tinyasr/README.md` says how to
move to a newer version.

## Trying the scripts

`scripts/test-release.sh` makes a throwaway key and shows that a missing, wrong or changed file stops a release.
