# Names and pauses

Date: 2026-12-30. Status: names and pauses are built, the language is open. The owner asked for the good practices of the small speech model that comes with openctrl. Three
of them were not used yet. This is about the small models. The larger one and the speech service work as before.

## What a person notices

- **Names of apps and sites are understood more often.** openctrl tells the model which apps are on the computer and which
  sites the person says often.
- **openctrl begins sooner after a whole sentence, and waits longer when somebody only stops to think.** The model hears in the
  voice whether a sentence is over.
- **The language is noticed by itself** among those that are on the computer. This comes last.

## How it works

1. **Names.** At most 64: first the sites, then the apps that the person installed, then those of the system. Only for commands,
   not when dictating into a field, because there a word that sounds like an app is more likely just that word. They stay on
   this computer, and no log gets them. The list is made in the background, so nobody waits for it.
2. **Pauses.** The model looks at a pause after about 0.28 seconds, and again after 0.5 if it was not sure. It says how likely the
   person has finished.
   - More than 0.6 at the first look: finished. openctrl waits 0.6 seconds instead of 0.9, or 0.45 instead of 0.6.
   - Less than 0.35 at the first look, or less than 0.5 at the second: the person goes on. openctrl waits 1.5 seconds, and
     nothing begins early.
   - What sends, deletes, buys, types or presses something never begins sooner. After "and" or "to", openctrl waits two seconds as
     before.
3. **Language.** A small file (4 MB) hears the language of a sentence in about 5 milliseconds. Among the languages of one file this
   is a small step. Between two files, such as English and Tamil, the sentence has to go to another helper. So this gets its own
   plan. First numbers, with computer voices and short commands: 41 of 43 right among English, Spanish, Italian and Portuguese,
   23 of 24 between English and Tamil, 33 of 40 among English and four Indian languages. Where it was wrong, it was not sure.

## Measured before it was built

With computer voices only, straight with the library: 5 English voices, 24 names of apps in 120 sentences, and 80 sentences without
such a name, some of them made to sound like one. **Real voices are not measured yet.**

| | Small model | With 62 names | Larger model |
|---|---|---|---|
| Sentences with a name, every word right | 87 of 120 | 101 of 120 | 96 of 116 |
| Sentences without one | 71 of 80 | 70 of 80 | 62 of 64 |

- A name counts 0.9 for each of its parts. With 1.3, which the library suggests, two more names were right and two more of the
  other sentences wrong.
- The pauses: 200 ends of a sentence, and 347 places where a sentence was cut although its words could have been all of it.
  "Finished" was right for 74 % of the ends and wrong for 5 % of the cuts. "Goes on" was right for 56 % of the cuts and wrong for
  3.5 % of the ends. A cut sentence is not the same as somebody who thinks, so this needs real people.

## Measured after it was built

The same clips through the helper process of openctrl, with 62 names:

| | Without names | With names |
|---|---|---|
| Sentences with a name, every word right | 88 of 120 | 99 of 120 |
| Sentences without one | 73 of 80 | 71 of 80 |

At the end of these 200 sentences, the model said "finished" for 162, "goes on" for 4, and nothing for 34. How much sooner a task
begins on a real screen is not measured yet.

## Steps

- [x] The speech crate takes names and tells about pauses.
- [x] The rules for the pause use it.
- [x] The app collects the names.
- [x] Measure again through the app's own helper.
- [ ] Real people: does it cut anybody off, and does it wait when they think?
- [ ] Notice the language, with a plan of its own.
