# Speech to text in 0.1, on macOS and Windows

Date: 2026-12-28. Status: built, but not yet tried with a real microphone or on a real Windows computer. The owner has not
reviewed it yet. Task I is open.

**Since 2026-12-30 a small model comes with the app and is used by default,** also for most other languages after a small
download. [Decided] How, and what was measured, stands in [built-in-speech.md](../plans/built-in-speech.md). The two large models
below are a choice since then, so "Recommendation" and "What was compared" show how they were chosen.

How to read this: **[Decided]** came from the project owner. **[Call]** is a choice made while writing this, open to correction.
The numbers are **preliminary**: one Mac, busy with other work, and small sets of clips.

## What it should do

- Hold a key and speak. The words appear while you speak, in the bar or in the field you are typing in. They are recognized on
  your own computer, on macOS and on Windows. [Decided]
- Our code is all Rust, the app stays small, and 60 MB while idle stays the goal, so the model must leave the memory. [Decided]
- Not in 0.1: wake word, removing fillers. [Decided] Listening without a key has moved forward, see
  [live.md](../plans/live.md). So has beginning while you still speak, see [while-you-speak.md](../plans/while-you-speak.md).

## Recommendation

**One engine, two models, the same on both systems.** [Call] Each person downloads only what they need.

- **English:** Nemotron Speech Streaming 0.6B. 463 MB to download.
- **Other languages, Hindi too:** Nemotron 3.5 ASR Streaming 0.6B. 475 MB. The maker, too, advises the first for English.
- **Engine:** the crate `sherpa-onnx` 2.0.4 (Apache 2.0) with ONNX Runtime (MIT) inside. It needs no graphics card and adds
  about 20 MB to the app. It is a C++ library, as no pure Rust one was ready.

Why: it is the only choice found that hears words while they are spoken, fits an ordinary computer, runs on both systems, knows
Hindi, may be passed on, and made about as few mistakes in Indian English as the best of the others.

## What was measured

Apple M4, 16 GB, macOS 26.6, release builds, 4 threads, from sound files. "Mistakes" are wrong, missing and extra words per
100. With so few clips, a difference of 2 or 3 can be chance. Only Nemotron got 0.4 s of quiet before and 1 s after each clip.

| | Nemotron, English | Nemotron 3.5, many languages | A widely used open model | Built into macOS 26 |
|---|---|---|---|---|
| Mistakes, Indian English, 31 clips | **8.1** | 13.9 | 7.9 | 8.8 |
| Mistakes, read English, 60 clips | 1.7 | 3.5 | 1.5 | 1.2 |
| Mistakes, 20 of these without and with a loud fan | 0.4, 0.9 | 3.1, 2.7 | 0.9, 0.4 | 0.4, 0.4 |
| Mistakes, Hindi, 60 clips | no Hindi | **13.6** | 32.2 | no Hindi |
| Silence, fan, hum, a short tap | nothing | nothing | "Thank you." or a full stop | nothing |
| Key up to final text, 3 s clip, best (median) | 0.10 (0.10) s | 0.10 (0.10) s | 1.02 (1.05) s | 0.09 (0.09) s |
| The same, 10 s clip | 0.23 (0.23) s | 0.22 (0.26) s | 1.09 (1.12) s | 0.17 (0.19) s |
| The same, 30 s clip | 0.22 (0.22) s | 0.21 (0.22) s | 2.32 (2.34) s | 0.18 (0.21) s |
| Loading the model, best (median) | 0.80 (0.82) s | 0.54 (0.62) s | 0.21 (0.25) s | not comparable |
| Highest memory | 1.1 GB | 1.2 GB | 0.8 GB | not measured |

- 5 runs for each time, 15 for loading and for the third model. The slowest Nemotron run took 2.2 s, on an overloaded Mac.
  The model file was already in the system's file memory, so the first loading of a day takes longer.
- **Weaker evidence, computer voices,** 50 sentences: the English model made 1.6 mistakes with Indian voices and none with a
  British and an American one. Real British speakers were not tested.
- **First words** appear 0.8 to 1.9 s after the start. Each 0.56 s of sound took 0.12 s with 4 threads, 0.19 s with 2 and 0.34 s
  with 1. **Nothing was measured on Windows.**
- **Quiet around the recording matters.** Without quiet after it, Nemotron 3.5 got the last word wrong in 42 of 45 clips, with 1
  s in 7. With 0.4 s before it, the English model went from 12.2 to 8.1 mistakes, but Hindi from 11.7 to 13.6.
- **Memory does not come back by itself.** About 460 MB stayed in the program after it dropped the model, in nearly every run.
- Clips: [EdAcc](https://groups.inf.ed.ac.uk/edacc/) (CC BY-SA), [LibriSpeech](https://www.openslr.org/12) test and
  [FLEURS](https://huggingface.co/datasets/google/fleurs) Hindi (both CC BY 4.0). None of them is in this repository.

## What was compared

| | Languages | Words while speaking | Why not |
|---|---|---|---|
| **Nemotron, English** ([license](https://www.nvidia.com/en-us/agreements/enterprise-software/nvidia-open-model-license/)) | English | yes | picked |
| **[Nemotron 3.5](https://huggingface.co/nvidia/nemotron-3.5-asr-streaming-0.6b)** ([license](https://openmdw.ai/license/1-1/)) | 32 kinds, 19 at full quality, with English, Hindi, Spanish, French, German, Italian, Portuguese, Arabic, Japanese and Korean | yes | picked |
| A widely used open model | about 99, with most Indian ones | no, always works on 30 s | invents words in silence, 6 s on the processor alone, weak Hindi |
| Four other open models | none has Hindi and live words | two of them | too few languages, unclear license, or almost 900 MB |
| [macOS 26, new](https://developer.apple.com/documentation/speech/speechtranscriber) | 10, English also Indian | yes | only from Swift and from macOS 26, no Hindi, no help on Windows |
| [Windows, new](https://learn.microsoft.com/en-us/windows/ai/apis/speech-recognition) | few | yes | experimental, "not supported for use in production" |
| The older ones in both systems | many | yes | they use, or may use, the servers of the company |
| Pure Rust | as the model | as the model | the one ready version needs 2.5 GB of files |

- **Published quality:** Nemotron 3.5 makes 8.0 mistakes in English, 7.1 in Hindi and 4.3 in Spanish (FLEURS, 0.56 s steps,
  language given). A [paper from April 2026](https://arxiv.org/abs/2604.14493) chose the English one for live use without a
  graphics card: about 7 times faster than speech, but on a server processor.
- **What the licenses ask,** as read here, not as legal advice: a copy of the license next to each model, all notices, and for
  the English one a file `Notice` with "Licensed by NVIDIA Corporation under the NVIDIA Open Model License". Both end for
  someone who sues over the model. The English one also ends if a safety limit in it is switched off. The app stays Apache 2.0.
- **No Tamil, Telugu, Bengali, Marathi or other Indian language besides Hindi.** The small models know twelve, and there is a
  service, see "Indian languages" below.

## Design

All of this is a [Call].

- **Getting the model.** English, Spanish, Italian and Portuguese come with the app. For the rest nothing is downloaded until
  the person clicks "Download" in Settings, next to the size and the license. As long as nothing understands the chosen
  language, no key for speech is watched. So far the file comes from the project that makes the engine. A copy on our own
  release page, so that it cannot vanish, is still to do. It lands in the app's data folder. A broken download continues. The
  SHA-256 of every file is built into the app. Only expected files are unpacked, and a wrong one is deleted and never loaded.
  Settings has "Delete", which leaves what came with the app. A large model needs 1.3 GB free at first, then 0.7 GB, and a small
  one takes about 40 MB.
- **Language.** One at a time, first the one of the system. The model is told which, because guessing made more mistakes. Each
  model knows only a few languages, so Settings shows the language above "Download" and says there what gets loaded. It also
  says that short commands without AI work in English only, and in Hindi, Marathi, Bengali, Gujarati and Punjabi just open, close,
  stop and everyday ones such as louder.
- **Memory.** The model runs in a helper process: the same program with a hidden start argument, connected by a private pipe. It
  starts when listening starts and ends 60 s after the last use. Then all its memory is back, and a crash stays in there.
- **Key for the bar.** Hold Option + Space (Windows: the shortcut of the bar there) and speak. A tap opens the bar as before.
- **Key for the field with the caret.** Hold the right Command key on the Mac, the right Ctrl key on Windows. Some Windows
  laptops have none, so setup asks for another key there. Both keys can be changed, and setup lets the person try them.
- **Tap or hold.** Listening starts after 0.25 s, so a tap or a shortcut like right Command + C never opens the microphone. Any
  other key during the hold, such as Esc, cancels and types nothing. The bubble says "Speak" only when sound really arrives.
- **Watching the key.** On the Mac, the listener that already waits for Esc also reports held keys, so no new permission.
  Windows uses the same keyboard hook as stop. It gets no keys while an administrator window is in front, so the key does
  nothing there. Every 0.2 s openctrl also asks the system whether the key is still down, because a release can get lost.
- **Recording.** The crate `cpal` 0.18.2 (Apache 2.0), one channel, 16,000 samples a second for the model, with 0.4 s of quiet
  added before and 1 s after. 2 minutes at most, with a warning 10 s before. No noise filter: the models ignored noise.
- **Microphone.** If the system's choice is a Bluetooth headset, openctrl takes the built-in one, because the headset would
  switch its music to telephone quality. If there is no other, it uses the headset. The person can choose. Settings names the
  microphone that openctrl uses instead of the headset, and says when the music gets worse.
- **Permission.** Asked for in Settings, or at the first use. macOS may deliver plain silence without it,
  so the state is checked first. On Windows openctrl leads to the switch for desktop apps in the privacy settings.
- **What the person sees.** The bar, or for a field a small bubble at the bottom of the screen that never takes the keyboard: a
  level meter, and the words as they come. "One moment" means that the microphone is not on yet. Sound is kept while the
  model loads, so nothing is lost. Only the last words can still change.
- **Into the field.** The words go in once, after the key is up. While you speak they are in
  the bubble, not yet in the field, because letters typed while Command or Ctrl is held could act as shortcuts. It is
  `Action::Type` for the field that had the caret at the start, through the same rules as every action, and only if that field
  still has the focus. Otherwise they stay in the bubble, with "Copy".
- **A spoken command starts when the keys go up.** [Decided] What was misheard can be corrected in the same way, and in safe
  mode sending or deleting still asks. Whoever wants to read the words first can switch it off: then they wait for Return.
- **During a task the same keys correct it.** The task waits while the person speaks. Then it drops its plan and asks the AI
  again with their words. "Stop" alone ends it, in English and eleven Indian languages. Half a sentence is never passed on:
  openctrl waits and asks to hear it again. What sends, pays or deletes takes a spoken yes in safe mode, and while the computer
  plays sound only with the number on the card, such as "yes 47".
- **Hands-free from the start.** [Decided] Once openctrl may use the microphone, the bar listens as soon as it opens, and a
  pause starts each command. The bar asks for the microphone only after a click on it, or if the person has loaded something for
  speech. A click on the microphone turns it off or on, and a switch in the settings does that for good. In silence only the
  loudness is looked at, and nothing is recognized. It ends after a minute without a word, unless a task still runs. While the
  computer plays sound, only a few words such as "stop" and "pause" count, and during a call only "stop", see
  [live.md](../plans/live.md).
- **Never sent by itself.** Line breaks become spaces, and openctrl never presses Return after dictating.
- **Never listening** where typing is not allowed: password fields, password managers, bank apps and hidden apps.
- **Privacy.** What is said to openctrl exists only in memory and is dropped after the final text. It is never saved, apart from a
  video with the own voice that the person records, and sent only to a service that the person chose. Logs hold length, time and
  errors, not words. Dictated words go to no AI. A spoken command is masked like a typed one.

## Indian languages

On this computer, twelve of them work after a small download each. They are weak where a sentence is mixed with English. So a
person can choose Sarvam instead, under Settings, Speech. It needs their own key.

- **Any of 22 Indian languages and English, also mixed.** Nobody has to say which one. It can be set, if it guesses wrong.
- **The voice leaves the computer,** and nothing in it can be masked. Settings says that before the key is entered, also that the
  service by default keeps recordings for 30 days and trains with them, and where to turn that off.
- **Only what openctrl listens to is sent.** Without a key being held, that begins when someone speaks, not when the bar opens.
  Silence starts no connection, and neither does a song or a film that talks on. What is over within four seconds is sent also
  while the computer plays sound, because it could be a "stop". During a call that happens only while a task runs or asks.
  Password fields and hidden apps are left out as before.
- **The key** is tried first and then kept in the system's key store. A wrong one never replaces one that works.
- **If the service fails,** whatever the reason is, this computer goes on by itself with the whole sentence, so nothing has to be said
  again. The person reads once why, and what they can do. If nothing here knows their language, only "stop", the other words for what
  goes on and short orders in English count, and nothing is typed. The service is tried again with the next sentence after a minute,
  after five if it refused the key or wants to be paid, and at once after a change in the settings. Nothing ever goes to a service
  that the person did not choose.
- **While the system asks about the key,** nobody waits for longer than a second. This computer listens until the answer is there.
- **The person sees their own words, and openctrl works with their English.** The service also says what a command means in
  English. So "open the map" is the same command in every language and needs no AI, and an AI gets both. What openctrl writes for
  the person stays in their own words. The safety rules give no permission because of a translation, as the person has not
  seen it. They only take one away, if it says "do not".
- **That needs the sound twice,** once for each, so it costs double, and Settings says so. The own words come in the language of the
  sentence before. Without it, the service writes Latin letters. Whoever says ten sentences in a row in English, or chooses it, pays
  once. So does dictating a text, unless the language was only noticed.
- **After those ten sentences** another language is hard to notice, because a short sentence comes back in Latin letters. So if
  spoken words are no command that openctrl knows, the next sentence goes out twice again. If that one is English, it is over.
- **If one of both fails,** the other one is used alone. Once the English is there, nobody waits more than 1.5 s for the own words.
  Before that, giving them up would make nothing faster, and over a slow line both are late. If only the English is
  left, as also in the first sentence after a change of the language, commands work as before. openctrl types no text from it, and
  the AI hears which language was spoken, so that it writes to others in that one.
- **Tried** on 2026-12-29 with computer voices: the text was there 0.11 to 0.14 s after the last sound, and the English at the same
  moment. In 14 of 14 sentences in Tamil, Hindi, Telugu, Kannada, Bengali and English, both were right. The word for "stop" was
  understood in five languages, 11 of 11. **No real person has been measured yet.**

## What could go wrong for a person

1. **No permission, or a muted microphone:** the bubble says which one, with a button to the right settings page.
2. **No model for their language yet, or a damaged download:** openctrl shows the size and "Download". A file that fails the check
   is never loaded.
3. **The focus moves while they speak:** nothing is typed. The words wait in the bubble.
4. **A password field gets the focus:** the microphone goes off, nothing is typed, and the bubble says why.
5. **They dictate a message:** it stands in the field and is not sent, also if they say "send".
6. **The release of the key gets lost,** as with a locked screen or sleep: recording ends, and the words wait in the
   bubble.
7. **The headset disconnects:** what was heard stays, and the bubble says that it stopped. It does not take another microphone.
   Without a held key, openctrl listens again by itself if the same one is back within five minutes.
8. **Too little memory, a slow computer, a crash of the helper:** openctrl says so and shows what it has.
9. **Silence or a fan:** nothing is typed. Other people's voices can be written down, but the bubble shows it, and Esc drops it.
10. **The wrong language is set:** the text is nonsense. Settings shows which one it is, before the download too. The bubble could
    name it, too.
11. **A misheard command,** such as "delete": the rules judge the real button, and deleting needs an order. In safe mode it asks as well.

## Tasks

First the acceptance tests, for the owner to review. Then A to F at the same time, G and H after them, I last.

| | Task | Done means |
|---|---|---|
| A | Crate `openctrl-speech`: a small trait (start with a language, take sound, give text, finish) and the engine behind it. The build uses engine files whose hash we checked, as the crate loads them unchecked | A free test clip gives the known text on macOS and Windows. The rest builds without the engine |
| B | Model store: download, continue, check, unpack, delete, license files | Tests with a local server: cut off, one wrong byte, full disk, an extra file in the archive |
| C | Microphone: list, choice, permission, device gone, Bluetooth (on the Mac we ask the system, as `cpal` cannot tell) | Fake devices in tests, then real ones by hand on both systems |
| D | Hold key on the Mac: right Command, Option + Space held or tapped | Tap, hold, shortcut, lost release and password field tested without real keys |
| E | The same on Windows | The same, and one keyboard without a right Ctrl key |
| F | Words to the field, in `core`: same field, rules, line breaks, words kept if not typed | Tests with the fake desktop for cases 3, 4, 5 and 11 |
| G | Helper process (needs A) | After 60 s the memory is as before. Killing it loses one recording and nothing else |
| H | Bubble, bar and Settings (needs the types of A to C) | Every state drawn in light and dark, for the owner to see |
| I | Measure on a quiet Mac and an ordinary Windows computer with 8 GB, with real speakers | Numbers published. Goal: final text within 0.5 s, and idle memory unchanged |
