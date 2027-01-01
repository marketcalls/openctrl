# Releasing openctrl

CircleCI does all of this, and `.circleci/config.yml` says how. A pushed version tag such as `v0.1.0` starts the workflow
"release". It tests, builds, signs, checks and publishes without another question, except for one yes from the owner before
anything is signed. People may install the result within minutes.

| Step | What it does | Stops if |
|---|---|---|
| Ready | Looks for the right version, the benchmark, the notes, the changelog and the key | One is missing, or the notes are not final |
| Test | All checks on macOS, Windows and Linux. On Windows also in a real window | One fails |
| Build | Makes the packages. On Windows it also tries the setup | A license is not allowed, or something is left |
| Sign | Waits for the yes of the owner. Then signs the Mac app and the list that installed apps read | A certificate or key is missing |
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

On CircleCI, on the page of the project: Trigger Pipeline, add the parameter `run` with the value `try`. Or in Terminal:

    circleci run trigger --branch main --param run=try

It builds the packages and keeps them under "Artifacts" of the jobs `build-mac` and `build-windows`. It knows no keys and cannot
publish. It also shows what a real release would still miss. It leaves out the tests, so look at the checks of the same commit,
too.

At the end it installs both packages and speaks to them: a computer voice reads a sentence, and the installed app has to
understand every word. On Windows it also starts the app, works it with keys and keeps pictures. A real release does not do this,
so start a try before each one.

## What the checks cost

The computers of CircleCI cost credits, and those with macOS and Windows cost the most. A minute on a Mac takes 200, on Windows
40, on Linux 20. An organization without a paid plan gets 30,000 a month for macOS and Windows, and more for Linux while the
project is open source. So a push should be worth a check: several commits in one push cost as much as one. By the times of its
jobs, the release of 0.2.0 took about 4,000, and that of 0.3.0 about 4,400. One step ran twice there. With all checks and the try
before it, 0.3.0 took about 13,700, and nearly half of that because tests failed that were new or a matter of moments.

Three things start CircleCI by themselves: a push to `main`, a push to a branch of this repository with an open pull request, and
a tag. They are set in the project there, under Project setup, and not in a file here.

CircleCI does not start anything for a pull request from the copy of somebody else. GitHub still checks those, see
`.github/workflows/ci.yml`. GitHub also counts the downloads, every six hours.

## Once, before the first release

**1. Two protected places for the keys.** On CircleCI: Organization Settings, Contexts. Make two, `release-keys` and
`release-page`. Give both the same expression restriction, so that only a version tag gets at them, and nobody who looks into a
running computer:

    pipeline.git.tag matches /^v[0-9]+\.[0-9]+\.[0-9]+$/ and not job.ssh.enabled

- Give both a project restriction for openctrl, too.
- **Everybody who may write to the project on CircleCI can say yes to a release.** So nobody else should be able to.

Then on GitHub, under Settings, Rules, Rulesets: a rule for tags `v*`, so that only you can create, move or delete them.

For the page of the release, make a fine-grained token on GitHub: only for this repository, only with the permission "Contents:
Read and write". Put it into the context `release-page` as `GH_TOKEN`. It can wait: without it, you publish by hand.

**2. The key for updates.** An installed app accepts an update only if this key signed it. In Terminal, in this folder:

    bash scripts/new-update-key.sh ~/openctrl-key

It ends with `KEY READY` and shows a line for `crates/openctrl/src/update.rs`. That line is public and goes into the repository.
The file it names is secret. Give it to CircleCI:

    key=$(openssl base64 -A -in ~/openctrl-key/openctrl-update-key.pem)
    circleci context secret set release-keys --name UPDATE_KEY --value "$key"

Then copy the file to two USB sticks, keep them in two places, and delete it from the computer. CircleCI never shows it again.

- **Lost, on CircleCI and on both sticks:** no installed app accepts another update. Everybody has to install openctrl again by
  hand.
- **Stolen:** the same. Take it out of CircleCI, make a new one, and ask everybody to install the next version by hand. Until then
  a thief could send them a false update, but only by also getting into the release page.

**3. Apple.** This needs a paid Apple Developer account. Without it, see "Without a signature" below.

- In the account, make a certificate of the kind "Developer ID Application". In Keychain Access, export it with its key as a
  `.p12` file with a password. Keep this certificate: after a change, people have to give openctrl its permissions again.
- In App Store Connect, under Users and Access, Integrations, make a key for the API. It is a `.p8` file that loads only once.
- Put these five into the context `release-keys`, all or none:

| Secret | What it is |
|---|---|
| `APPLE_CERTIFICATE` | The `.p12` file as text: `base64 -i certificate.p12` |
| `APPLE_CERTIFICATE_PASSWORD` | Its password |
| `APPLE_NOTARY_KEY` | The `.p8` file as text: `base64 -i AuthKey_….p8` |
| `APPLE_NOTARY_KEY_ID`, `APPLE_NOTARY_ISSUER` | What App Store Connect shows next to it |

**4. Windows.** There is no certificate yet, and no script that would use one. The design wants one before the first release.

## Without a signature

A release stops when the system would not know who made it. To publish it anyway, set a variable: on
CircleCI in the settings of the project, under Environment Variables, `PUBLISH_UNSIGNED`. It names the version and the systems,
and counts only for that version:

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
   "Not final". Then write what is new into `docs/CHANGELOG.md`, under a heading such as `## 0.1.0 (2026-12-31)`. Without that,
   the release stops.
6. Push to `main`. When it is green, start a try, install both packages on real computers, and use them.
7. On a Mac, run the tests that need its screen, because CI leaves them out. First open System Settings, Privacy & Security,
   and allow Terminal under Accessibility, Input Monitoring and Screen Recording. Then start one after the other, and do not
   touch the keyboard or the mouse until both have ended:

       cargo test -p openctrl-desktop mac::on_screen -- --ignored --test-threads=1
       cargo test -p openctrl-desktop stop:: -- --ignored --test-threads=1

   The first presses and types in a small window of its own, and shows that nothing more happens after Stop. The second shows
   that openctrl notices Esc twice. Both have to say `test result: ok`. If one does not, there is no release.
8. Tell the owner. Then:

       git tag v0.1.0
       git push origin v0.1.0

   If nothing starts on CircleCI within a minute: `circleci run trigger --tag v0.1.0`. If it then names a project without any runs,
   it has found an old, empty entry of the same name. `--project` with the address from the page of the project finds the right one.
   If a test fails that is a matter of moments, find out why first. Then `circleci workflow rerun ID --from-failed` repeats only
   that step.
9. Say yes on CircleCI, at `the-owner-says-yes` in the workflow "release". Then Apple checks the Mac app, mostly within a few
   minutes. The first apps of a new account can take a day or longer, and the job costs 200 credits for every minute that it
   waits. So cancel the workflow after 15 minutes. When `xcrun notarytool history` shows that Apple has answered, start it again
   with `circleci workflow rerun ID --from-failed`. That sends the app to Apple once more. For 0.2.0, Apple answered within
   seconds. If the job fails at once with "unable to build chain to self-signed root", start it again in the same way: at 0.2.0
   that was enough.
10. Without `GH_TOKEN`, the last job stops, and you publish from your own computer. The files are at the job `check-signed`:

        circleci job artifact ID-OF-THAT-JOB --output loaded
        bash scripts/check-signed.sh 0.1.0 loaded/signed
        bash scripts/publish.sh 0.1.0 loaded/signed

    A file that begins with `._` may lie beside them. It belongs to no release, and `publish.sh` leaves it out.
11. Install openctrl from the release page, and let an older version update itself.
12. Look through the README, the documentation and the changelog for what the release has made outdated, and push that to `main`.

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

Two files, together about 40 MB: the small model for English, Spanish, Italian and Portuguese, and the one that tells speech from
noise. They are not in the repository. `scripts/tool.sh speech` loads them, compares size and SHA-256 with those in
`crates/openctrl-speech/src/small.rs`, and puts them into `target/tools/speech`. The build does that by itself, and stops if one
is missing. In the package they are in `Contents/Resources/speech` on a Mac and in `speech` next to the program on Windows.
`third-party/tinyasr/README.md` says how to move to a newer version.

## Trying the scripts

`scripts/test-release.sh` makes a throwaway key and shows that a missing, wrong or changed file stops a release.
