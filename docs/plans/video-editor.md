# The video editor that one talks to

Date: 2027-01-01. Status: proposed, for the owner to read before any code. It rests on reading. Nothing of it was built or tried.

**Goal:** somebody records or opens a video, says what they want, and has a finished film. Every change has a number and a reason, and
each can be taken back alone.

"Clean this up." "Bring back number three." "Make it two minutes." "Captions, and tall for a phone."

## What comes when

| Version | What | Why then |
|---|---|---|
| **0.4.0** | Record, cut, loudness, hide, save, as [planned](pictures-and-videos.md). Added: every cut has a number, many cuts play smoothly, long pauses get shorter on a word, the voice is loud enough, the saved file is checked | Needs no AI and no new page. Recordings made now can be edited later |
| **0.5.0, first** | The words of a recording, cut by words, find, correct a word, repeated tries, "um", subtitle files. Then any sentence: "clean this up", "make it two minutes", the list of changes | Everything later stands on words |
| **0.5.0, second** | Zoom where somebody clicks, upright and square, background. Captions in the picture, arrows, boxes, text, titles, short clips. Opening one MP4 or MOV from elsewhere | One sees it at once, and people have videos already |
| **0.6.0** | Parts in any order, speed, title cards. Music under the voice, less noise, speaking a part again. Several videos and pictures in one film | The list of cuts becomes a list of clips |
| **Later** | Own style, transitions, several people and cameras, captions in another language, handing it to another editing program | Fewer people need it |

Linux comes between 0.5.0 and 0.6.0, when the form of the data is settled.

## How it works

- **The recording is never changed.** Changes are data beside it.
- **The AI names words, openctrl computes.** It gets numbered sentences, pauses, cuts and clicks as masked text, and answers with
  plain orders. It never gets picture or sound, never computes seconds, and never saves or sends.
- **The edge of a cut comes from the sound,** not from the recognition of speech, whose times are too rough for it.
- **Nobody waits for a yes.** Cuts happen at once. What is in doubt is only suggested and stands in the list.
- **Every cut keeps its number inside,** and the person sees numbers from left to right. "The one at two minutes" works as well.
- **Hidden stays hidden:** it is covered first and in every version of the film. If hiding fails, nothing is saved.
- **Zoom, marks and captions stand in the time of the recording,** so a later cut moves none of them.

## What has to be tried before it is promised

| Risk | Trial |
|---|---|
| Hundreds of cuts | Each cut reads the file again today. 300 cuts in an hour, playing and saving, on both systems |
| A moving zoom | 30 pictures a second with 1080 lines on a usual PC |
| Times of words | English and Hindi, Tamil, and mixed speech. In an earlier trial 0 of 3 sentences of mixed Tamil and English were right |
| Windows | How large a picture the encoder on the processor can keep up with |
| Videos from elsewhere | Which files both systems can open. Where something is missing, openctrl says what and where it comes from |

## Left out on purpose

Anything that needs a hidden browser, pictures and films made by an AI, downloads from the web, uploads with a sign-in of their
own, a list in which each cut waits for a yes, a free collage of many videos, film colors, green screen, and sending sound or
video to an AI. The speech service that a person has set up gets a recording only if they ask for it in so many words.

## Done when

- [ ] A talk of ten minutes with pauses, repeated tries and an own "cut that" becomes a clean film with one sentence, by voice alone,
      and with the mouse alone.
- [ ] A benchmark with own recordings in several languages counts what was cut wrongly. The limit is written here before the release.
- [ ] Any change can be taken back alone, also after closing and opening.
- [ ] 300 cuts play without a gap that one can hear, on a real Mac and a real Windows 11.
- [ ] Nothing that was hidden is in any saved version. A test looks for it.
