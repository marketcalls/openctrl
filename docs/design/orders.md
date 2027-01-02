# What the owner has ordered, and what holds it

How openctrl has to behave, from the owner's own use. The orders themselves are in [CLAUDE.md](../../CLAUDE.md), under the same names.
This page says for each one which tests hold it, so that no release loses it again.

- **The check** (`scripts/check.sh`) fails if a test that is named here is gone or switched off, or if an order stands only on one of
  the two pages.
- **No release is built** while a row says "open": `scripts/release-ready.sh` stops it. Only the owner can move a row to a later
  version. Then it says "not before" with that version and the day on which they said so.
- **A test cannot prove everything.** It works with a pretend computer. What only a real one can show is in
  [what to try on Windows](../audit/windows/tests-for-0.4.0.md).

| Order | What exactly | Held by |
|---|---|---|
| Hands-free from start to end | Every job can be begun, corrected, stopped and finished by voice alone | open |
| Hands-free from start to end | Every job can be done over MCP alone | open |
| Hands-free from start to end | A video is recorded, cut, saved and opened again by voice alone, also if the bar was closed while it was recorded | `a_video_by_voice_alone`, `a_video_while_the_bar_is_closed` |
| Hands-free from start to end | While a recording runs beside a task, one word holds both or lets both go on, and an answer to the task needs no name | `a_pause_holds_the_recording_and_the_task_until_both_go_on`, `a_task_beside_a_recording_hears_what_can_only_be_for_it`, `a_question_takes_an_answer_from_the_video` |
| Hands-free from start to end | What the task found stays until it is read. "Save it" and "undo that" are for the video that has just ended, also while the task goes on | `what_the_task_found_is_read_before_the_line_about_the_video`, `a_question_waits_for_the_person`, `what_was_just_recorded_can_be_used_while_the_task_goes_on`, `what_was_thrown_away_beside_a_task_comes_back_at_once` |
| Hands-free from start to end | "Record the screen" and "show my videos" work while a task runs. The task goes on, and no AI gets these words | `a_recording_begins_beside_a_task`, `what_openctrl_does_itself_is_no_addition_to_the_task` |
| Hands-free from start to end | While a recording runs, "stop recording" is heard also with the bar closed and in a call, whether or not the voice is in it | `with_the_bar_closed_a_recording_hears_its_words`, `with_the_bar_closed_a_recording_without_the_voice_hears_its_words`, `while_a_recording_runs_somebody_listens_also_with_the_bar_closed` |
| Hands-free from start to end | Whatever is wrong with the speech service, "stop", "wait", "go on" and the words for a recording still count, and nobody needs a key for that | `whatever_is_wrong_with_the_service_a_word_still_stops_what_goes_on`, `without_the_service_a_word_still_stops_what_goes_on`, `beside_sound_a_word_still_counts_without_the_service`, `a_recording_with_the_voice_ends_without_the_service`, `nobody_is_deaf_while_the_system_asks_about_the_key` |
| Hands-free from start to end | As long as the speech service does not work, this computer understands everything in the languages that it knows, and short orders in English in any case. What was said meanwhile is done once, the reason is told once, and the service is used again by itself | `what_was_said_while_the_service_refused_is_done_once_by_this_computer`, `a_key_that_is_held_works_without_the_service_as_well`, `short_orders_count_although_the_language_is_not_known_here`, `the_service_is_asked_again_now_and_then_and_never_in_silence`, `another_key_is_used_with_the_next_sentence`, `each_trouble_is_told_once` |
| Hands-free from start to end | One sentence ends a recording and says what comes then. Right after it, "it" is the video and not the app in front | `a_recording_ends_and_is_used_with_one_sentence`, `what_they_want_with_the_video_goes_to_the_bar`, `right_after_a_recording_it_is_what_they_speak_of`, `nothing_was_done_that_could_be_taken_back` |
| Hands-free from start to end | In the window for cutting, what Esc, the wheel and the keys do can be said as well: "choose nothing", "zoom in", "show all of it" | `the_choice_and_the_timeline_need_no_hand`, `a_word_lets_go_of_what_is_chosen` |
| Hands-free from start to end | "Send it to Mara" and "insert it" for a picture or a video beside a task wait for the task, and do not change it | `a_video_is_sent_when_the_task_is_done`, `what_goes_into_another_app_waits_for_the_task` |
| Hands-free from start to end | A video that is copied beside a task takes the clipboard only when the task is done, so no app gets the video instead of what the task pastes | `the_clipboard_belongs_to_the_task_until_it_is_done`, `a_task_that_begins_while_the_file_is_made_keeps_the_clipboard` |
| No confirmations | What the person ordered is done without a question | `whoever_wants_no_questions_gets_what_they_ordered_and_nothing_else` |
| No confirmations | A coding agent over MCP is asked about nothing | `without_questions_an_agent_begins_at_once_and_is_asked_about_nothing`, `without_questions_an_agent_is_not_asked_about_either` |
| No confirmations | If the AI asks anything before something of an ordered story or poem is in the app, it is sent back to write it, in any wording, twice at most. Only a sign-in, a code and which of two people they mean get through | `no_question_about_a_story_gets_through_while_nothing_was_typed`, `nothing_ends_the_task_while_nothing_was_typed`, `a_story_that_was_ordered_is_typed_without_a_question`, `a_question_about_a_story_that_only_they_can_answer_gets_through` |
| No confirmations | An AI that asks after every part whether it may continue writes all of them | `an_ai_that_asks_after_every_part_still_writes_all_of_them` |
| No confirmations | In a letter or a report, what the person alone knows gets through | `what_only_the_person_knows_ends_it_at_once_although_nothing_was_typed` |
| No confirmations | The AI never asks whether to paste, go on or how to proceed, in any wording | open |
| The mouse never pauses the work | No movement, click or turn of the wheel pauses or ends a task, also not the picture of a long page or one that is put into an app. After a click into another window, openctrl brings its own back up to three times within one step of a task, one long page or one "insert it" | `no_movement_of_the_mouse_pauses_or_ends_a_task`, `a_click_into_another_window_does_not_end_a_step`, `a_click_into_another_window_does_not_end_a_saved_task`, `a_click_into_another_window_does_not_end_a_call`, `what_the_person_did_between_two_calls_counts_in_the_next_one`, `a_click_into_another_window_does_not_cut_a_long_page_short`, `a_click_into_another_window_does_not_keep_a_picture_out` |
| The mouse never pauses the work | The same for a recording. Of all that the person does, only the buttons of its sign, Esc twice and their words pause or end it | `no_movement_of_the_mouse_pauses_or_ends_a_task`, `esc_twice_ends_a_task_and_the_recording_beside_it` |
| The mouse never pauses the work | A video goes to the place where "insert it" was said, also if its file took minutes and the person went on elsewhere. If something else is open there by then, nothing is pasted | `it_goes_where_it_was_ordered_to_although_they_went_on_elsewhere`, `a_video_goes_to_its_place_although_it_took_minutes`, `a_video_that_took_minutes_goes_nowhere_else` |
| The mouse never pauses the work | Whoever types in a window of openctrl, for example on a picture, ends no work beside it, and that window is not taken from them in the middle of a word | `what_they_type_in_a_window_of_openctrl_does_not_end_a_step`, `what_they_type_in_a_window_of_openctrl_does_not_keep_a_picture_out`, `no_app_comes_in_front_of_a_window_of_openctrl_while_somebody_types_there` |
| The mouse never pauses the work | A movement, a click or the wheel neither pauses nor ends a task, and nothing lands in the wrong place because of it | open |
| It goes on by itself | A locked computer does not end a task | `a_task_waits_while_the_computer_is_locked_and_then_goes_on` |
| It goes on by itself | A gap in the internet of up to 10 minutes does not end a task | `a_connection_that_is_gone_for_minutes_does_not_end_a_task` |
| It goes on by itself | A password field pauses a task only until the person leaves it, and the bar says so. Nobody has to say "go on" | `the_task_goes_on_by_itself_when_the_password_field_is_left`, `a_password_field_says_why_it_waits_and_nobody_has_to_go_on` |
| It goes on by itself | A recording goes on beside a task that waits at a password field. If it ends by itself beside a task or an agent, its sign says why, and what they go on explaining is no order for the task | `a_password_field_holds_the_task_and_not_the_recording`, `beside_a_long_task_the_sign_says_why_it_ended`, `beside_an_agent_the_sign_says_why_it_ended`, `they_do_not_know_that_it_is_over_before_they_could_read_it` |
| It goes on by itself | Something in the way does not end a task | open |
| It goes on by itself | A long job has no end before its work is done | open |
| It goes on by itself | After a way that failed, it takes another one before it gives up | open |
| What was ordered gets made in the app | A very long text goes into the document, part by part, each part once | `a_very_long_story_gets_into_the_document_part_by_part`, `a_click_elsewhere_between_two_parts_spoils_no_long_story` |
| What was ordered gets made in the app | The same in a document that a web page paints as a picture | open |
| What was ordered gets made in the app | A presentation is made from start to end | open |
| The bar can be moved | With the mouse on Windows, also to another display | open |
| Everything can be taken back and done again | Several steps back and forward, by voice, by mouse and over MCP | open |
| Both systems do the same | What was not tried on Windows is named | open |

## What is missing in the open rows

Only where a part is there already. The other open rows have no test yet, or nobody has looked for one.

- **No question of the AI, in any wording:** only before the first words of an ordered story or poem does openctrl hold a question
  back whatever its words are, twice at most. Everywhere else, also between two parts of a story and in a letter or a report,
  whose facts only the person may know, it tells a needless question by its words. It knows those of English, Hindi and Tamil and
  the common ones of other languages of India. In all others, and in rare wordings, one can come through.
- **Nothing lands in the wrong place because of the mouse:** on Windows a hand that begins to move in the middle of a drag or a line
  can still bend it, and a click of the person there can end the drag. A short command without an AI and dictation stop if the person
  clicks into another window. They say so, and nothing lands there. How far a press on Windows is off while the mouse moves was never
  measured. If the person clicks into the middle of a document while a long text goes in, the AI is told to put the caret at the end
  first. Whether it does was never tried.
- **A fourth click into another window:** the picture of a long page is cut short then, "insert it" stops, and in a task the AI
  decides how to go on. All of them say so. Whether three is enough for a long page is up to the owner. For a video it is three
  times until its place is found again, and three more until it is pasted.
- **Something in the way does not end a task:** if openctrl cannot watch for Esc, for example, the task ends with a problem. What was
  done stays known, and `a_task_goes_on_as_soon_as_nothing_is_in_the_way` shows that "go on" continues it. But the person has to say
  that. Nothing goes on by itself as soon as the way is free.
- **A long job has no end before its work is done:** the test that stood here is one of the benchmark, and it shows that a whole job
  is not stopped after the time of a short one. What is missing is a test in which the AI says "done" in the middle of a job.
- **A document that a web page paints as a picture:** openctrl may see nothing of the text there, so it does not know what arrived.
