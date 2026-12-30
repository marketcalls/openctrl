# Speaking in Indian languages

Date: 2026-12-29. Status: part 4 is built, part 1 is running. The owner asked for Hindi and all other Indian languages, and whether a cloud
service should do the regional ones.

**Goal:** a person speaks to openctrl in their own language, also mixed with English words, as many people in India do.

## Where openctrl stands

- **Hindi works in principle.** The model for many languages knows it. Nobody has tried it in openctrl with a real voice.
- **Since 2026-12-30 twelve Indian languages work on the computer,** each after a small download, see
  [built-in-speech.md](built-in-speech.md). The next two points show how it was before.
- **The other Indian languages do not work.** Neither of our two models knows Tamil, Telugu, Bengali, Marathi, Gujarati, Kannada,
  Malayalam, Punjabi, Odia, Assamese or Urdu. The Mac's own recognition offers only Hindi and English, too.
- **Nobody has to choose a language.** The owner wants openctrl to notice it by itself.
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
| Mixed with English | Has to be tried | Yes, tried |
| Notices the language by itself | Has to be built and measured | Yes, tried |

**On the computer comes first and stays the standard.** It is free, private and needs no account. The service is a choice in the
settings for people who want fewer mistakes, and the settings say first where the voice goes.

**First try of the service** on 2026-12-29, with 11 short sentences of the Mac's computer voices in Tamil, Hindi, Telugu, Kannada,
Bengali and English: all words right, also "Chrome" and "weather" within Tamil and Hindi sentences. Each answer took about 0.2 s. It
noticed the right language 10 times and took one short Telugu sentence for Kannada, a language close to it. Computer voices are easy,
so this says nothing yet about real people in a real room.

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
   - Built, with "stop" in eleven languages from part 3, and with commands such as "Calculator open பண்ணு" and "Chrome खोलो", which
     need no AI. Those words stand in `crates/openctrl-core/src/indian.rs` and need a look by people who speak them.
   - How it works stands in [speech.md](../design/speech.md).

**Not in this plan:** the windows of openctrl in other languages, and spoken replies.
