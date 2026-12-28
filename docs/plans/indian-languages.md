# Speaking in Indian languages

Date: 2026-12-29. Status: part 1 starts now. The owner asked for Hindi and all other Indian languages, and whether a cloud
service should do the regional ones.

**Goal:** a person speaks to openctrl in their own language, also mixed with English words, as many people in India do.

## Where openctrl stands

- **Hindi works in principle.** The model for many languages knows it. Nobody has tried it in openctrl with a real voice.
- **The other Indian languages do not work.** Neither of our two models knows Tamil, Telugu, Bengali, Marathi, Gujarati, Kannada,
  Malayalam, Punjabi, Odia, Assamese or Urdu. The Mac's own recognition offers only Hindi and English, too.
- **Typing in these languages** goes to the AI as it is. That needs a test, not a new part.

## Recommendation: both, and the person chooses

| | On the computer | Cloud service |
|---|---|---|
| What | IndicConformer from AI4Bharat, MIT license | Sarvam, with the person's own key |
| Languages | All 22 official Indian languages | The same 22 and English |
| Cost | Nothing | 0.49 rupees a minute without a plan, plus tax. 100 rupees are free at the start |
| Where the voice goes | Nowhere | To the service. By default it keeps recordings for 30 days and trains with them, unless the person objects |
| Without internet | Works | Does not work |
| Words while one speaks | Only by recognizing the sentence again and again, because the model takes whole sentences | Yes |
| Mixed with English | Has to be tried | Has a mode for it |

**On the computer comes first and stays the standard.** It is free, private and needs no account. The service is a choice in the
settings for people who want fewer mistakes, and the settings say first where the voice goes.

## Parts

1. **Measure.** GitHub turns the maker's own file into the form that our engine reads, so that anyone can repeat it. Then: mistakes
   per language with public recordings (FLEURS, CC BY 4.0), time per sentence, memory, size. One model for all 22 languages is
   compared with one small model per language.
   - Goes on only if Tamil, Telugu, Bengali and Marathi are good enough for commands. Otherwise this plan says so.
2. **Recognize.** A third model in the settings, the 22 languages in the list, and words that appear while the person speaks.
   - A sentence of 5 s is ready within 0.5 s, and the memory comes back after a minute, as with the other two.
3. **Act.** "Stop" in every language that is offered, spoken web addresses, and tasks said half in English. The safety rules judge
   the control on the screen, so the language of the person changes nothing there.
4. **The cloud service as a choice.** The key goes into the system's key store. No sound leaves while the field is one that openctrl
   may not type into. Before the first use the settings say what the service keeps, and how to object.
   - Needs from the owner: an account and a key of their own, entered by them.

**Not in this plan:** the windows of openctrl in other languages, and spoken replies.

## Measured

On GitHub's computers, 2026-12-29. Anyone can repeat it with `.github/workflows/speech-models.yml`; the tables come from
[run 52380391420](https://github.com/marketcalls/openctrl/actions/runs/52380391420). 200 public recordings per language: people
who read written sentences aloud, with the quiet that openctrl puts before and after a recording.

### Mistakes, and how well the language is noticed

"One for all" is the large model for 22 languages, "small" the one for a single language. Both have 8 bits per weight. All numbers
are out of 100. The last two columns are for the large model and three lengths: whole recording / first 3 s / first 2 s.

| Spoken | Wrong words, one for all | Wrong words, small | Wrong letters, one for all | Noticed, all 22 allowed | Noticed, only this one, Hindi and English allowed |
|---|---|---|---|---|---|
| Hindi | 10.1 | 9.7 | 3.6 | 60 / 38 / 32 | 98 / 96 / 90 |
| Urdu | 13.0 | | 4.0 | 99 / 92 / 84 | |
| Punjabi | 13.7 | 13.1 | 5.0 | 95 / 76 / 54 | 97 / 88 / 77 |
| Bengali | 13.8 | 13.4 | 3.0 | 100 / 84 / 72 | 99 / 94 / 86 |
| Gujarati | 13.8 | 14.0 | 2.8 | 100 / 90 / 78 | 98 / 94 / 85 |
| Kannada | 14.4 | 13.1 | 2.5 | 100 / 90 / 66 | 98 / 95 / 83 |
| Marathi | 15.7 | 16.1 | 3.5 | 100 / 77 / 52 | 98 / 90 / 79 |
| Odia | 16.1 | 16.8 | 3.2 | 98 / 76 / 40 | 98 / 93 / 78 |
| Assamese | 16.4 | | 3.4 | 98 / 82 / 72 | |
| Malayalam | 18.3 | 17.4 | 2.4 | 100 / 78 / 53 | 98 / 94 / 84 |
| Telugu | 18.8 | 17.5 | 3.3 | 100 / 92 / 83 | 98 / 96 / 89 |
| Nepali | 20.7 | | 6.2 | 100 / 86 / 73 | |
| Tamil | 24.4 | 24.0 | 7.7 | 97 / 94 / 83 | 98 / 96 / 88 |

- **Chance** can move the wrong words by about 1 to 2 either way, for Tamil by 3 to 4. So large and small are equally good here.
- **Tamil** looks worse than it is: in 8 recordings the sentence is read two to four times. Without them it is 21.1 and 4.2.
- **8 bits cost nothing that can be seen:** Hindi 10.1 instead of 9.6, Tamil without those 8 recordings 21.1 instead of 20.8.
- **How it is counted:** punctuation, capitals and invisible signs do not count. Sentences with digits or Latin letters are left out,
  because the model writes neither. Another spelling of the same word, or two words written as one, counts as a mistake.
- **The last column** is the mean over the two or three languages, English included. It was computed from the model's own numbers. The
  column before it comes from the engine.

### What is taken for what

- **Hindi and Urdu** sound the same in daily life, and the model cannot keep them apart: with both allowed, 80 / 70 / 68 are right.
  Urdu should be allowed only if the person asks for it.
- **Other mix-ups** in the first 3 s: Assamese for Bengali (13), Odia for Bengali (8), Sindhi for Urdu (33).
- **English** is not one of its languages. It writes the sounds in Indian letters, mostly as nonsense. The converted model therefore
  names no language if it is not sure enough. With one other language and Hindi allowed, that happened with 96 to 98 of 100 whole
  English recordings, and with 91 to 96 of the first 2 to 3 s. With all 22 allowed it was only 76 to 83, and the rest became mostly
  Manipuri or Urdu.
- **The limit for "sure enough"** was chosen with these same recordings. Chosen with one half of them, it did as well on the other half.

### Size, time and memory

| | One for all | Small |
|---|---|---|
| File | 638 MB | 126 MB per language |
| Loading | 1.1 s | 0.4 s |
| 2 / 5 / 10 / 30 s of speech | 0.12 / 0.29 / 0.55 / 1.75 s | 0.08 / 0.18 / 0.37 / 1.34 s |
| Memory after loading, highest with 30 s | 926 MB, 1117 MB | 260 MB, 670 MB |

Linux, 4 threads, AMD EPYC 9V74. On five kinds of server processors the large model needed 0.03 to 0.07 s per second of recording. The
file also loads on Windows and gives almost the same Tamil sentence there. On a Mac nobody has loaded it yet: GitHub had none free in
two tries. All of these are servers: they say nothing about a laptop.

### What follows

**One model for all.** It is as good as the small ones, knows all 22 languages and can notice the language, which small ones cannot. It
notices well if the person's few languages are allowed, and badly among all 22 in a short command.

Whether that is good enough for commands is a judgment and not measured. Wrong letters are few, so most wrong words are still close
to the right one, and an AI can probably read them. In a message to another person the same mistakes would stay.

**Not measured:** short commands, real rooms and microphones, sentences half in English, ordinary computers, words while one speaks.
Bodo, Dogri, Kashmiri, Konkani, Maithili, Manipuri, Sanskrit and Santali have no recordings in this collection. Sindhi has, but the
model writes it in other letters than the test texts, so its mistakes cannot be counted. For Urdu, Assamese and Nepali the small
models were not tried.

### What part 2 needs

- `model.int8.onnx`, `tokens.txt` and `languages.bin` in one folder, from the workflow's artifact `model-multi`, which GitHub keeps for
  7 days. SHA-256 of the model: `0fedd24515682b74cbab160ff5eb4505965714165945eca829f58089b30f49a0`. An earlier version of the scripts
  gave the same file, byte for byte, in two runs. The final version has run once.
- The engine's offline NeMo CTC model with 80 features and 16,000 samples a second. It computes the features by itself.
- `languages.bin` has one byte per language, 1 for allowed and 0 for not, in this order:
  `as bn brx doi kok gu hi kn ks mai ml mr mni ne or pa sa sat sd ta te ur`. It is read while the model loads, so another choice needs
  loading again.
- The text starts with the language, such as `<ta>`. Without it no allowed language was noticed.
- The text has no punctuation, digits or Latin letters.
