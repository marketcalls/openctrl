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
| Hands-free from start to end | If another app has come in front of a picture or a video that is being worked on, words that only a picture or a video can mean bring its window back | `what_only_a_video_or_a_picture_can_mean_finds_its_window`, `a_length_of_time_is_only_in_a_video`, `only_a_picture_is_made_blurry` |
| Hands-free from start to end | "Take a picture of this", "record the screen" and "show my videos" work while a task runs. The task goes on, and no AI gets these words | `a_picture_is_taken_beside_a_task`, `a_picture_is_taken_while_slides_are_made`, `a_recording_begins_beside_a_task`, `what_openctrl_does_itself_is_no_addition_to_the_task` |
| Hands-free from start to end | "Stop" counts in the words that people call out, in English, Hindi and Tamil: for the task, a coding agent, the slides that are being made and the dark screen for choosing an area. Also if the last step of an agent ends while they speak | `a_stop_says_what_has_to_stop`, `what_is_being_made_can_be_stopped_by_its_name`, `whatever_they_call_out_ends_the_slides`, `stop_the_agent_stops_the_agent`, `stop_reaches_an_agent_that_has_just_ended_its_call`, `every_way_to_leave_takes_no_picture_and_says_nothing` |
| Hands-free from start to end | Whatever steers a recording in English steers it in Hindi and Tamil as well | `every_english_order_for_a_recording_has_its_hindi_and_tamil_one`, `what_ends_a_recording_can_be_followed_by_something` |
| Hands-free from start to end | While a recording runs, "stop recording" is heard also with the bar closed and in a call, whether or not the voice is in it | `with_the_bar_closed_a_recording_hears_its_words`, `with_the_bar_closed_a_recording_without_the_voice_hears_its_words`, `while_a_recording_runs_somebody_listens_also_with_the_bar_closed` |
| Hands-free from start to end | Whatever is wrong with the speech service, "stop", "wait", "go on" and the words for a recording still count, and nobody needs a key for that | `whatever_is_wrong_with_the_service_a_word_still_stops_what_goes_on`, `without_the_service_a_word_still_stops_what_goes_on`, `beside_sound_a_word_still_counts_without_the_service`, `a_recording_with_the_voice_ends_without_the_service`, `nobody_is_deaf_while_the_system_asks_about_the_key` |
| Hands-free from start to end | As long as the speech service does not work, this computer understands everything in the languages that it knows, and short orders in English in any case. What was said meanwhile is done once, the reason is told once and stays long enough to be read, also if a window opens, and the service is used again by itself | `what_was_said_while_the_service_refused_is_done_once_by_this_computer`, `a_key_that_is_held_works_without_the_service_as_well`, `short_orders_count_although_the_language_is_not_known_here`, `the_service_is_asked_again_now_and_then_and_never_in_silence`, `another_key_is_used_with_the_next_sentence`, `each_trouble_is_told_once`, `whoever_opens_a_window_can_read_that_the_service_does_not_work`, `a_refused_key_is_told_in_the_middle_of_everything` |
| Hands-free from start to end | One sentence ends a recording and says what comes then. Something else can come as well. Right after it, "it" is the video and not the app in front | `a_recording_ends_and_is_used_with_one_sentence`, `a_recording_ends_and_another_order_begins_with_one_sentence`, `a_recording_ends_and_the_slides_begin_in_one_sentence`, `what_they_want_with_the_video_goes_to_the_bar`, `right_after_a_recording_it_is_what_they_speak_of`, `nothing_was_done_that_could_be_taken_back` |
| Hands-free from start to end | In the window for cutting, what Esc, the wheel and the keys do can be said as well: "choose nothing", "zoom in", "show all of it" | `the_choice_and_the_timeline_need_no_hand`, `a_word_lets_go_of_what_is_chosen` |
| Hands-free from start to end | Beside a task, they hear below it what a window could not do, such as hiding something that is not there | `beside_a_task_they_hear_what_was_not_done`, `a_task_goes_on_meanwhile` |
| Hands-free from start to end | "Send it to Mara" and "insert it" for a picture or a video beside a task wait for the task, and do not change it. They begin also if it ended with a fault, which is shown once more after them | `a_video_is_sent_when_the_task_is_done`, `a_video_is_sent_also_after_a_task_that_ended_with_a_fault`, `what_was_stopped_covers_no_fault`, `what_goes_into_another_app_waits_for_the_task` |
| Hands-free from start to end | A video that is copied beside a task takes the clipboard only when the task is done, so no app gets the video instead of what the task pastes | `the_clipboard_belongs_to_the_task_until_it_is_done`, `a_task_that_begins_while_the_file_is_made_keeps_the_clipboard` |
| No confirmations | YOLO mode is the standard: no question, and no stop before the work is done | open |
| No confirmations | In YOLO mode, what the person ordered is done without a question | `whoever_wants_no_questions_gets_what_they_ordered_and_nothing_else` |
| No confirmations | In YOLO mode, a coding agent over MCP is asked about nothing | `without_questions_an_agent_begins_at_once_and_is_asked_about_nothing`, `without_questions_an_agent_is_not_asked_about_either` |
| No confirmations | If the AI asks anything before something of an ordered story or poem is in the app, it is sent back to write it, in any wording, twice at most. Only a sign-in, a code and which of two people they mean get through | `no_question_about_a_story_gets_through_while_nothing_was_typed`, `nothing_ends_the_task_while_nothing_was_typed`, `a_story_that_was_ordered_is_typed_without_a_question`, `a_question_about_a_story_that_only_they_can_answer_gets_through` |
| No confirmations | An AI that asks after every part whether it may continue writes all of them | `an_ai_that_asks_after_every_part_still_writes_all_of_them` |
| No confirmations | In both modes, nobody is asked how many slides a presentation is to have, in which style, whether to go on or whether it looks good. An AI that asks that, or writes only an outline, is sent back to make it, twice at most for each portion. Only a sign-in, a code, which of two people they mean and a topic that they have not named get through | `no_question_about_a_presentation_gets_through`, `an_outline_is_not_the_work`, `an_ai_that_asks_after_every_portion_still_writes_all_of_them`, `nobody_is_asked_whether_it_is_good`, `an_ai_that_only_ever_asks_about_the_slides_ends_without_a_question`, `what_only_they_know_gets_through`, `an_agent_cannot_have_the_person_asked_about_slides` |
| No confirmations | In a letter or a report, what the person alone knows gets through | `what_only_the_person_knows_ends_it_at_once_although_nothing_was_typed` |
| No confirmations | The AI never asks whether to paste, go on or how to proceed, in any wording | open |
| No confirmations | Safe mode asks once before it sends, pays, deletes or changes access, also for a coding agent, and takes the answer by voice | open |
| No confirmations | The person changes between both modes by voice. A coding agent, a page or a file never can | open |
| The mouse never pauses the work | No movement, click or turn of the wheel pauses or ends a task, also not the picture of a long page or one that is put into an app. After a click into another window, openctrl brings its own back up to three times within one step of a task, one long page or one "insert it" | `no_movement_of_the_mouse_pauses_or_ends_a_task`, `a_click_into_another_window_does_not_end_a_step`, `a_click_into_another_window_does_not_end_a_saved_task`, `a_click_into_another_window_does_not_end_a_call`, `what_the_person_did_between_two_calls_counts_in_the_next_one`, `a_click_into_another_window_does_not_cut_a_long_page_short`, `a_click_into_another_window_does_not_keep_a_picture_out` |
| The mouse never pauses the work | The same for a recording. Of all that the person does, only the buttons of its sign, Esc twice and their words pause or end it | `no_movement_of_the_mouse_pauses_or_ends_a_task`, `esc_twice_ends_a_task_and_the_recording_beside_it` |
| The mouse never pauses the work | A video goes to the place where "insert it" was said, also if its file took minutes and the person went on elsewhere. If something else is open there by then, nothing is pasted | `it_goes_where_it_was_ordered_to_although_they_went_on_elsewhere`, `a_video_goes_to_its_place_although_it_took_minutes`, `a_video_that_took_minutes_goes_nowhere_else` |
| The mouse never pauses the work | Whoever types in a window of openctrl, for example on a picture, ends no work beside it, and that window is not taken from them in the middle of a word. No finished file opens over any window then | `a_finished_presentation_does_not_come_up_under_their_keys`, `a_project_does_not_come_up_under_their_keys`, `it_does_not_come_up_again_under_their_keys`, `what_they_type_in_a_window_of_openctrl_does_not_end_a_step`, `what_they_type_in_a_window_of_openctrl_does_not_keep_a_picture_out`, `no_app_comes_in_front_of_a_window_of_openctrl_while_somebody_types_there` |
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
| What was ordered gets made in the app | Ordered slides are written and opened without a question, also sixty of them. If the task ends early or nothing can show them, the person gets what is there or hears where it is. The same over MCP | `eight_slides_are_made_and_opened_with_one_request_and_no_question`, `sixty_slides_come_in_portions_into_one_file_that_is_opened_once`, `an_hour_later_a_slide_is_added_and_all_others_stay`, `a_task_that_ends_early_shows_what_was_written`, `after_stop_in_the_middle_they_hear_how_many_slides_there_are`, `without_any_app_the_folder_opens_and_the_person_hears_it`, `an_agent_makes_and_changes_slides_without_a_question` |
| What was ordered gets made in the app | A presentation from start to end: from the spoken order in English, Hindi or Tamil, also with the name of the app in place of the word for it, or from a coding agent, to a finished file. What was ordered stands in it and nothing else, and "undo that" takes it back | `whoever_orders_a_presentation_gets_a_finished_file`, `a_change_a_second_file_and_undo_leave_the_right_files`, `a_coding_agent_makes_the_same_file_in_portions`, `every_sentence_of_the_page_about_presentations_orders_slides` |
| What was ordered gets made in the app | A picture or a video that is open in openctrl goes onto the slide that they name: a picture into the file, and a video is pasted in the app | `the_picture_that_goes_along_is_the_one_on_the_slide`, `a_video_goes_onto_a_slide_with_the_same_words`, `a_video_is_pasted_onto_a_slide` |
| What was ordered gets made in the app | The same with a real AI and in the real presentation app, on Windows and on a Mac | open |
| The bar can be moved | By voice also in Hindi and Tamil, while a picture or a video is open, and "you are in the way" is enough. The sign of a recording hears the same | `the_bar_moves_while_a_picture_is_open`, `hindi_and_tamil_mean_the_same`, `out_of_the_way_is_the_edge_further_away`, `it_goes_where_they_say` |
| The bar can be moved | By voice to an edge, a corner or another display, and back | `what_is_about_openctrl_itself_begins_no_task`, `the_bar_goes_to_an_edge_and_opens_there_again`, `the_bar_stays_on_the_display_that_they_sent_it_to`, `the_bar_goes_back_to_where_it_was` |
| The bar can be moved | With the mouse, and the sign of a recording as well. openctrl moves them itself where the system does not, as on Windows. They go along until the button is let go, stay where they were let go also if openctrl was busy just then, and are always whole on the display with the pointer. The bar opens there again | `the_bar_goes_with_the_mouse_until_it_is_let_go`, `the_bar_is_let_go_also_if_nobody_heard_of_it`, `it_goes_along_until_the_button_is_up`, `a_busy_moment_does_not_carry_it_past_where_it_was_let_go`, `a_pull_with_the_mouse_gives_the_window_another_place`, `a_pulled_bar_stays_where_the_person_holds_it`, `a_pulled_bar_is_always_whole_on_the_display_with_the_pointer`, `it_stays_under_the_mouse_on_a_display_with_another_scale`, `the_bar_opens_again_where_the_person_pulled_it` |
| The bar can be moved | The same tried on a real Windows, with one display and with two | open |
| Everything can be taken back and done again | Presentations, saved pictures, and what was done in the editor or in the window for cutting, one after the other, back and forward, whatever is in front. By voice in English, Hindi and Tamil. Also what a coding agent made | `undo_that_goes_back_one_command_each_time`, `both_work_in_whatever_words`, `after_a_question_it_still_comes_again`, `an_agent_that_only_reads_leaves_undo_that_as_it_was`, `what_an_agent_does_between_two_portions_does_not_cut_the_deed`, `slides_and_a_saved_picture_go_and_come_in_any_order`, `undo_reaches_past_the_editor_and_back_into_it`, `undo_reaches_past_the_window_for_cutting` |
| Everything can be taken back and done again | Several steps back and forward for everything else, by voice, by mouse and over MCP | open |
| Both systems do the same | What was not tried on Windows is named | open |
| Simple orders at once | Plain and named orders run without an AI | open |
| Simple orders at once | Everything complex goes to the AI, and so does whatever is in doubt | open |
| Simple orders at once | Everything works with the AI alone, and a decision model only adds speed | open |
| Simple orders at once | The person chooses one of four modes, also by voice. "AI only" is the standard, and only a measured mode is called "Recommended" | open |
| Simple orders at once | Decision models stand in the order Gemini, OpenAI, Jev, and Gemini is chosen at first | open |
| Simple orders at once | While nobody orders anything, nothing goes to an AI or a decision model, and nothing costs | open |

## What is missing in the open rows

Only where a part is there already. The other open rows have no test yet, or nobody has looked for one.

- **YOLO mode is the standard:** openctrl does without a question what was ordered, as long as nobody switches on "Ask before paying,
  deleting and sending", and that switch is off at first. What is missing are the open rows about questions of the AI and about going
  on by itself, and the name of the mode in the app. Two things still wait for the person: an agent after a Stop, and a task that
  costs more than $1 or than the limit of a day. Whether that stays so is up to the owner.
- **Safe mode:** the same switch does a part of it, also for coding agents. But it asks about more than these four, such as a loud
  volume or a button without a name, and a coding agent goes on only after a click or a key, not after a yes by voice.
- **Changing the mode by voice:** nothing that is said moves a switch on the page "Safety" yet.
- **No question of the AI, in any wording:** only before the first words of an ordered story or poem and before the last slide of an
  ordered presentation does openctrl hold a question back whatever its words are, twice at most. Everywhere else, also between two
  parts of a story and in a letter or a report, whose facts only the person may know, it tells a needless question by its words. It
  knows those of English, Hindi and Tamil and the common ones of other languages of India. In all others, and in rare wordings, one
  can come through.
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
- **A presentation in the real app:** the tests read the finished file, but the app, the screen and the AI are pretended. No app has
  opened such a file yet, and no real AI has been asked for slides. The three tests `slides::on_screen` open the real app, and have
  never run. What to try by hand stands in [part 7 of the list](../audit/windows/tests-for-0.4.0.md#part-7-presentations).
- **A document that a web page paints as a picture:** openctrl may see nothing of the text there, so it does not know what arrived.
- **The bar on a real Windows:** the tests have a pretend window and a model of the displays. Nobody has pulled the bar or the sign on
  Windows since the repair. Only such a computer can tell whether they follow smoothly, and what happens at the border to a display with
  a much larger scale. What to try is under
  [number 22](../audit/windows/faults.md#22-the-bar-cannot-be-pulled-with-the-mouse).
- **Simple orders at once:** there is no decision model and no choice of four modes yet. So everything works with the AI alone today,
  and the plain orders that openctrl knows already run without one. How it gets faster is decided by a test, see
  [the plan](../plans/instant-orders.md).
