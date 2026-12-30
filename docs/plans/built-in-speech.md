# Speech that is there from the start

Date: 2026-12-30. Status: built, but tried with computer voices only. The owner asked for a small model that is packed into the
app and used by default.

**Goal:** whoever installs openctrl can speak to it at once, without a download, a key or the internet.

## What changes

| | Before | Now |
|---|---|---|
| English | 464 MB to load first | Comes with the app |
| Spanish, Italian, Portuguese | 475 MB to load first | Come with the app, in the same file |
| Hindi, Marathi, Urdu, Tamil, Telugu, Kannada, Malayalam, Bengali, Gujarati, Punjabi, Odia, Assamese | Hindi only, 475 MB | 32 to 39 MB to load once |
| Other languages | 475 MB | 43 more after a small file. Six only with the large model: Chinese, Czech, Polish, Slovak, Turkish, Vietnamese |
| Large models | The only ones | A choice, in a row of its own under Settings, Speech |

- **Who has something keeps it.** A large model that was loaded goes before the small one, and Sarvam stays chosen.
- **One file often serves several languages.** After Hindi, Marathi needs no download.
- **"Delete" removes what was loaded.** What came with the app stays, so English still works.
- **Nobody is asked for the microphone by the bar.** Many people only type. Until they allow it or load something for speech, a
  click on the microphone in the bar asks for it. Windows has no such question for apps of this kind. If its switch for the
  microphone is on, which is usual, the bar listens from the first time it opens.

## How it works

- **The library** is tinyasr, all in Rust, under the Apache License 2.0. Its source lies in `third-party/tinyasr`, because the
  package store still has a version with another license. The README there says when the copy goes away.
- **A second engine** behind the same seam, in `crates/openctrl-speech/src/engine/tiny.rs`. It is in every build and needs no C++.
  The large engine stays behind its feature.
- **The same helper process** as before. So the memory comes back, and a crash does not take the app along.
- **The words so far count** if the last text comes back empty. Words that vanished while the person still spoke do not, or a noise
  could become a command.
- **Two files come with the app:** the model for English and the detector that tells speech from noise. They are not in git. The
  build loads them with a fixed size and SHA-256, see [releasing.md](../releasing.md).
- **What is loaded later** is checked in the same way, and a broken download goes on where it stopped.

## Measured

On a Mac with an M4, with computer voices only, 96 short commands in Indian and American English. **Real voices are not measured
yet.** "Right" means every word, without looking at commas and capital letters. The numbers for the helper come from the program
and the files in a finished app, with four helpers at the same time on a Mac that was busy with other work.

| | Small model | Large model for English |
|---|---|---|
| Right, straight with the library | 88 of 96 | 90 of 96 |
| Right, through the helper process of openctrl | 89 of 96 | not measured again |
| Start of the helper until it listens | 0.08 to 0.1 s | about 0.8 s only for loading, see [speech.md](../design/speech.md) |
| Most memory of the helper | 128 to 136 MB | 1.1 GB |
| End of the sound to the text | 0.15 s in the middle, 0.5 s at most | |
| Processor while someone speaks | 6 % of one core | |
| Silence, noise, a hum, a fan, a tap | no text | no text |

- **Size of the app on a Mac:** 44 MB before, 84 MB now. The packed file for updates grows from 18 to 53 MB. Nearly all of that
  is the model, and the program itself grew by 0.7 MB.
- **Hindi, 11 sentences:** 7 with every word right. The others had one wrong word, such as another name.
- **Tamil, 9 sentences:** 5 with every word right. The word for "open" was wrong in all three sentences that had it in Tamil.
- **Tamil mixed with English, 3 sentences:** none right. For that, Sarvam stays the better choice, and Settings says so.
- The other languages were not tried at all, and nothing was measured on Windows.

## Open

- [ ] Real people, in a real room, in English and the Indian languages.
- [ ] Windows: speed, memory, and the installed app. A try of the workflow "Release" lets the installed app hear one sentence. When
      that has worked, CI can do it for every change, as on the Mac.
- [ ] The owner looks at the new row "A larger model" in the settings.
- [ ] Seven files have a hash that their makers published, but nobody here has loaded them yet: Dutch and the Nordic languages,
      Cantonese, Romanian and Albanian, Lithuanian and Latvian, Mongolian, Burmese, Turkmen.
- [ ] Chinese, Czech, Polish, Slovak, Turkish and Vietnamese have small files, too, and so do some languages that openctrl does not
      offer yet, such as Thai. They need their hashes first.
- [ ] A copy of the files on our own release page, so that they cannot vanish.
- [ ] Noticing the language by itself. The library has a small file for that (4 MB). The place for it is `Engine::start`, which gets
      the language today. It could get "any of those that are here" and say which one it was.
- [ ] Starting sooner. The library also says how likely it is that somebody has finished speaking. openctrl does not use that yet
      and waits for a pause.
