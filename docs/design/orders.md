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
| Hands-free from start to end | At the end of an order, "show it" brings back the window in which it ended. Words said while something ends are not lost | `show_it_brings_back_the_window_of_the_order`, `show_it_brings_back_the_window_of_a_coding_agent`, `the_buttons_at_the_end_are_known_in_hindi_and_tamil`, `who_speaks_while_something_ends_is_heard` |
| Hands-free from start to end | Every job can be begun, corrected, stopped and finished by voice alone | open |
| Hands-free from start to end | Every job can be done over MCP alone | open |
| No confirmations | YOLO mode is the standard, also after an update for everybody who never switched the questions on. In it, openctrl waits for no yes, only an agent that the person has stopped needs one to go on. No number of turns and no price of a single order ends a task that gets on. The limit of a day and the questions of the AI have rows of their own. Whoever may have switched the questions on keeps them after an update | `nobody_is_asked_for_a_yes_at_first`, `after_an_update_whoever_may_have_switched_the_questions_on_is_asked`, `without_safe_mode_nobody_is_asked`, `whoever_wants_no_questions_gets_what_they_ordered_and_nothing_else`, `a_task_that_gets_on_has_no_last_turn`, `no_order_stops_for_what_it_costs_while_the_day_has_room` |
| No confirmations | In YOLO mode, what the person ordered is done without a question | `in_yolo_mode_nothing_waits_for_the_person`, `whoever_wants_no_questions_gets_what_they_ordered_and_nothing_else` |
| No confirmations | In YOLO mode, a coding agent over MCP is asked about nothing | `a_coding_agent_waits_for_nobody_either_and_safe_mode_asks_it_the_same`, `without_questions_an_agent_begins_at_once_and_is_asked_about_nothing`, `without_questions_an_agent_is_not_asked_about_either` |
| No confirmations | If the AI asks anything before something of an ordered story or poem is in the app, it is sent back to write it, in any wording, twice at most. Only a sign-in, a code and which of two people they mean get through | `no_question_about_a_story_gets_through_while_nothing_was_typed`, `nothing_ends_the_task_while_nothing_was_typed`, `a_story_that_was_ordered_is_typed_without_a_question`, `a_question_about_a_story_that_only_they_can_answer_gets_through` |
| No confirmations | An AI that asks after every part whether it may continue writes all of them | `an_ai_that_asks_after_every_part_still_writes_all_of_them` |
| No confirmations | In both modes, nobody is asked how many slides a presentation is to have, in which style, whether to go on or whether it looks good. An AI that asks that, or writes only an outline, is sent back to make it, twice at most for each portion. Only a sign-in, a code, which of two people they mean and a topic that they have not named get through | `no_question_about_a_presentation_gets_through`, `an_outline_is_not_the_work`, `an_ai_that_asks_after_every_portion_still_writes_all_of_them`, `nobody_is_asked_whether_it_is_good`, `an_ai_that_only_ever_asks_about_the_slides_ends_without_a_question`, `what_only_they_know_gets_through`, `an_agent_cannot_have_the_person_asked_about_slides` |
| No confirmations | In a letter or a report, what the person alone knows gets through | `what_only_the_person_knows_ends_it_at_once_although_nothing_was_typed` |
| No confirmations | The AI never asks whether to paste, go on or how to proceed, in any wording | open |
| No confirmations | Safe mode asks once before it sends, pays, deletes or changes access, and about nothing else. An order that names the step is asked about, too | `safe_mode_asks_once_and_before_the_last_step`, `the_way_to_the_checkout_is_not_the_last_step`, `a_saved_task_that_sends_is_asked_about_in_safe_mode_only`, `safe_mode_does_not_ask_about_everything`, `the_kinds_are_the_same_in_every_language`, `what_is_around_a_button_without_a_name_decides`, `a_command_counts_by_what_it_does`, `an_order_changes_nothing_about_the_kind`, `safe_mode_asks_about_what_was_ordered_and_only_if_it_is_sensitive` |
| No confirmations | A question of safe mode is answered by voice, also while a coding agent works. Only words that can mean nothing else are a yes, and no agent can give it. After a no, the rest goes on | `a_yes_can_repeat_what_shall_happen`, `a_no_leaves_out_only_this_step`, `no_answer_for_a_long_time_is_no_yes_and_no_end`, `what_can_mean_something_else_sends_nothing`, `who_presses_the_button_themselves_sends_it_once`, `what_safe_mode_asks_about_ones_own_task_is_answered_without_a_hand`, `a_clear_yes_by_voice_is_enough_also_for_what_an_agent_wants`, `what_sends_or_deletes_takes_only_words_that_mean_nothing_else`, `a_word_that_may_be_for_somebody_else_sends_nothing`, `an_agent_cannot_say_yes_to_what_it_wants_to_delete`, `a_no_to_a_step_of_an_agent_counts_from_then_on_and_the_agent_goes_on` |
| No confirmations | The person changes between both modes by voice, in English and the languages of India, also while a task runs or a coding agent works. An AI, a coding agent, a page or a file never can, and what only looks alike changes nothing | `the_mode_is_changed_by_voice_and_without_the_ai`, `safe_mode_counts_from_the_next_step_of_a_task_that_runs`, `the_person_changes_the_mode_while_an_agent_works`, `every_sentence_of_the_page_about_both_modes_does_what_it_says`, `what_only_looks_alike_goes_to_the_ai_and_changes_nothing`, `a_long_text_is_never_read_for_it`, `nothing_that_an_agent_says_changes_the_mode`, `yolo_mode_is_no_yes_to_the_question_on_the_screen` |
| The mouse never pauses the work | No movement, click or turn of the wheel pauses or ends a task, also not the picture of a long page or one that is put into an app. After a click into another window, openctrl brings its own back up to three times within one step of a task, one long page or one "insert it" | `no_movement_of_the_mouse_pauses_or_ends_a_task`, `a_click_into_another_window_does_not_end_a_step`, `a_click_into_another_window_does_not_end_a_saved_task`, `a_click_into_another_window_does_not_end_a_call`, `what_the_person_did_between_two_calls_counts_in_the_next_one`, `a_click_into_another_window_does_not_cut_a_long_page_short`, `a_click_into_another_window_does_not_keep_a_picture_out` |
| The mouse never pauses the work | A movement, a click or the wheel neither pauses nor ends a task, and nothing lands in the wrong place because of it | open |
| It goes on by itself | A locked computer does not end a task | `a_task_waits_while_the_computer_is_locked_and_then_goes_on` |
| It goes on by itself | A gap in the internet of up to 10 minutes does not end a task, and neither does a service that is overloaded, silent or breaks off for some minutes. Nothing that was sent, paid or deleted is done again by that | `a_connection_that_is_gone_for_minutes_does_not_end_a_task`, `a_short_trouble_of_the_service_does_not_end_a_task`, `what_was_sent_before_a_reply_broke_off_is_not_sent_again` |
| It goes on by itself | A password field pauses a task only until the person leaves it, and the bar says so. Nobody has to say "go on" | `the_task_goes_on_by_itself_when_the_password_field_is_left`, `a_password_field_says_why_it_waits_and_nobody_has_to_go_on` |
| It goes on by itself | Something in the way does not end a task | open |
| It goes on by itself | No number of questions to the AI ends a task, and no price of a single one. Only the limit of a day does that, if the person has set one. It is said once, and after "go on" the task goes to its end | `a_task_that_gets_on_has_no_last_turn`, `a_limit_that_nobody_has_set_is_none`, `no_order_stops_for_what_it_costs_while_the_day_has_room`, `the_limit_of_the_day_is_said_once_for_a_task` |
| It goes on by itself | A long job has no end before its work is done, also if the AI says so too early | open |
| It goes on by itself | After a way that failed, it takes another one before it gives up. A task that goes round in circles ends only after that, and says what it tried | `whoever_gives_up_after_one_way_has_to_try_another`, `a_step_that_failed_twice_is_not_the_end_but_a_third_time_is`, `whoever_stands_still_has_to_take_another_way_before_the_task_ends`, `a_circle_ends_only_after_the_ai_was_told_to_take_another_way`, `a_number_that_counts_by_itself_keeps_no_circle_alive`, `a_number_that_goes_up_with_each_step_is_no_circle`, `whoever_got_stuck_says_what_it_tried` |
| What was ordered gets made in the app | A very long text goes into the document, part by part, each part once | `a_very_long_story_gets_into_the_document_part_by_part`, `a_click_elsewhere_between_two_parts_spoils_no_long_story` |
| What was ordered gets made in the app | The same in a document that a web page paints as a picture | open |
| What was ordered gets made in the app | Ordered slides are written and opened without a question, also sixty of them. If the task ends early or nothing can show them, the person gets what is there or hears where it is. The same over MCP | `eight_slides_are_made_and_opened_with_one_request_and_no_question`, `sixty_slides_come_in_portions_into_one_file_that_is_opened_once`, `an_hour_later_a_slide_is_added_and_all_others_stay`, `a_task_that_ends_early_shows_what_was_written`, `after_stop_in_the_middle_they_hear_how_many_slides_there_are`, `without_any_app_the_folder_opens_and_the_person_hears_it`, `an_agent_makes_and_changes_slides_without_a_question` |
| What was ordered gets made in the app | A presentation from start to end: from the spoken order in English, Hindi or Tamil, also with the name of the app in place of the word for it, or from a coding agent, to a finished file. What was ordered stands in it and nothing else, and "undo that" takes it back | `whoever_orders_a_presentation_gets_a_finished_file`, `a_change_a_second_file_and_undo_leave_the_right_files`, `a_coding_agent_makes_the_same_file_in_portions`, `every_sentence_of_the_page_about_presentations_orders_slides` |
| What was ordered gets made in the app | The same with a real AI and in the real presentation app, on Windows and on a Mac | open |
| The bar can be moved | By voice to an edge, a corner or another display, and back | `what_is_about_openctrl_itself_begins_no_task`, `the_bar_goes_to_an_edge_and_opens_there_again`, `the_bar_stays_on_the_display_that_they_sent_it_to`, `the_bar_goes_back_to_where_it_was` |
| The bar can be moved | With the mouse, and openctrl moves it itself where the system does not, as on Windows. It goes along until the button is let go, is always whole on the display with the pointer, and opens there again | `the_bar_goes_with_the_mouse_until_it_is_let_go`, `the_bar_is_let_go_also_if_nobody_heard_of_it`, `a_pull_with_the_mouse_gives_the_window_another_place`, `a_pulled_bar_stays_where_the_person_holds_it`, `a_pulled_bar_is_always_whole_on_the_display_with_the_pointer`, `the_bar_opens_again_where_the_person_pulled_it` |
| The bar can be moved | The same tried on a real Windows, with one display and with two | open |
| Everything can be taken back and done again | Presentations, one command after the other, back and forward, by voice in English, Hindi and Tamil. Also what a coding agent made | `undo_that_goes_back_one_command_each_time`, `both_work_in_whatever_words`, `after_a_question_it_still_comes_again`, `an_agent_that_only_reads_leaves_undo_that_as_it_was`, `what_an_agent_does_between_two_portions_does_not_cut_the_deed` |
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
  decides how to go on. All of them say so. Whether three is enough for a long page is up to the owner.
- **Something in the way does not end a task:** if openctrl cannot watch for Esc, for example, the task ends with a problem. What was
  done stays known, and `a_task_goes_on_as_soon_as_nothing_is_in_the_way` shows that "go on" continues it. But the person has to say
  that. Nothing goes on by itself as soon as the way is free.
- **A long job has no end before its work is done:** openctrl itself ends none any more, see the row above. An AI that says "done" in
  the middle is sent back once if its last step did not work, if a dialog is open, or if an ordered text or presentation is not there.
  For all other jobs openctrl does not know how much is missing. No test has such a job.
- **A presentation in the real app:** the tests read the finished file, but the app, the screen and the AI are pretended. No app has
  opened such a file yet, and no real AI has been asked for slides. The three tests `slides::on_screen` open the real app, and have
  never run. What to try by hand stands in [part 7 of the list](../audit/windows/tests-for-0.4.0.md#part-7-presentations).
- **A document that a web page paints as a picture:** openctrl may see nothing of the text there, so it does not know what arrived.
- **The bar on a real Windows:** the tests have a pretend window and a model of the displays. Nobody has pulled the bar on Windows
  since the repair. Only such a computer can tell whether the bar hears a fast mouse that has left it, and what happens at the border
  to a display with a much larger scale. What to try is under
  [number 22](../audit/windows/faults.md#22-the-bar-cannot-be-pulled-with-the-mouse).
- **Simple orders at once:** there is no decision model and no choice of four modes yet. So everything works with the AI alone today,
  and the plain orders that openctrl knows already run without one. How it gets faster is decided by a test, see
  [the plan](../plans/instant-orders.md).
