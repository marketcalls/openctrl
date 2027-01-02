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
| No confirmations | YOLO mode is the standard: no question, and no stop before the work is done | open |
| No confirmations | In YOLO mode, what the person ordered is done without a question | `whoever_wants_no_questions_gets_what_they_ordered_and_nothing_else` |
| No confirmations | In YOLO mode, a coding agent over MCP is asked about nothing | `without_questions_an_agent_begins_at_once_and_is_asked_about_nothing`, `without_questions_an_agent_is_not_asked_about_either` |
| No confirmations | If the AI asks anything before something of an ordered story or poem is in the app, it is sent back to write it, in any wording, twice at most. Only a sign-in, a code and which of two people they mean get through | `no_question_about_a_story_gets_through_while_nothing_was_typed`, `nothing_ends_the_task_while_nothing_was_typed`, `a_story_that_was_ordered_is_typed_without_a_question`, `a_question_about_a_story_that_only_they_can_answer_gets_through` |
| No confirmations | An AI that asks after every part whether it may continue writes all of them | `an_ai_that_asks_after_every_part_still_writes_all_of_them` |
| No confirmations | In both modes, nobody is asked how many slides a presentation is to have, in which style, whether to go on or whether it looks good. An AI that asks that, or writes only an outline, is sent back to make it, twice at most for each portion. Only a sign-in, a code, which of two people they mean and a topic that they have not named get through | `no_question_about_a_presentation_gets_through`, `an_outline_is_not_the_work`, `an_ai_that_asks_after_every_portion_still_writes_all_of_them`, `nobody_is_asked_whether_it_is_good`, `an_ai_that_only_ever_asks_about_the_slides_ends_without_a_question`, `what_only_they_know_gets_through`, `an_agent_cannot_have_the_person_asked_about_slides` |
| No confirmations | If what they named is certainly not there, nothing similar is switched, deleted or sent in its place, and nobody is asked about it. Whatever is not certain is done | `the_thing_of_another_room_is_left_out_and_the_rest_goes_on`, `the_chat_of_somebody_else_is_not_deleted`, `nothing_is_held_back_while_it_is_not_certain`, `a_name_that_may_be_theirs_holds_nothing_back` |
| No confirmations | In a letter or a report, what the person alone knows gets through | `what_only_the_person_knows_ends_it_at_once_although_nothing_was_typed` |
| No confirmations | The AI never asks whether to paste, go on or how to proceed, in any wording | open |
| No confirmations | Safe mode asks once before it sends, pays, deletes or changes access, also for a coding agent, and takes the answer by voice | open |
| No confirmations | The person changes between both modes by voice. A coding agent, a page or a file never can | open |
| The mouse never pauses the work | No movement, click or turn of the wheel pauses or ends a task, also not the picture of a long page or one that is put into an app. After a click into another window, openctrl brings its own back up to three times within one step of a task, one long page or one "insert it" | `no_movement_of_the_mouse_pauses_or_ends_a_task`, `a_click_into_another_window_does_not_end_a_step`, `a_click_into_another_window_does_not_end_a_saved_task`, `a_click_into_another_window_does_not_end_a_call`, `what_the_person_did_between_two_calls_counts_in_the_next_one`, `a_click_into_another_window_does_not_cut_a_long_page_short`, `a_click_into_another_window_does_not_keep_a_picture_out` |
| The mouse never pauses the work | A movement, a click or the wheel neither pauses nor ends a task, and nothing lands in the wrong place because of it | open |
| It goes on by itself | A locked computer does not end a task | `a_task_waits_while_the_computer_is_locked_and_then_goes_on` |
| It goes on by itself | A gap in the internet of up to 10 minutes does not end a task | `a_connection_that_is_gone_for_minutes_does_not_end_a_task` |
| It goes on by itself | A password field pauses a task only until the person leaves it, and the bar says so. Nobody has to say "go on" | `the_task_goes_on_by_itself_when_the_password_field_is_left`, `a_password_field_says_why_it_waits_and_nobody_has_to_go_on` |
| It goes on by itself | Something in the way does not end a task | open |
| It goes on by itself | A long job has no end before its work is done | open |
| It goes on by itself | After a way that failed, it takes another one before it gives up | open |
| What was ordered gets made in the app | A very long text goes into the document, part by part, each part once | `a_very_long_story_gets_into_the_document_part_by_part`, `a_click_elsewhere_between_two_parts_spoils_no_long_story` |
| What was ordered gets made in the app | The same in a document that a web page paints as a picture | open |
| What was ordered gets made in the app | Ordered slides are written and opened without a question, also sixty of them. If the task ends early or nothing can show them, the person gets what is there or hears where it is. The same over MCP | `eight_slides_are_made_and_opened_with_one_request_and_no_question`, `sixty_slides_come_in_portions_into_one_file_that_is_opened_once`, `an_hour_later_a_slide_is_added_and_all_others_stay`, `a_task_that_ends_early_shows_what_was_written`, `after_stop_in_the_middle_they_hear_how_many_slides_there_are`, `without_any_app_the_folder_opens_and_the_person_hears_it`, `an_agent_makes_and_changes_slides_without_a_question` |
| What was ordered gets made in the app | A presentation is made from start to end, in the real app on Windows | open |
| The bar can be moved | By voice to an edge, a corner or another display, and back | `what_is_about_openctrl_itself_begins_no_task`, `the_bar_goes_to_an_edge_and_opens_there_again`, `the_bar_stays_on_the_display_that_they_sent_it_to`, `the_bar_goes_back_to_where_it_was` |
| The bar can be moved | With the mouse, and openctrl moves it itself where the system does not, as on Windows. It goes along until the button is let go, is always whole on the display with the pointer, and opens there again | `the_bar_goes_with_the_mouse_until_it_is_let_go`, `the_bar_is_let_go_also_if_nobody_heard_of_it`, `a_pull_with_the_mouse_gives_the_window_another_place`, `a_pulled_bar_stays_where_the_person_holds_it`, `a_pulled_bar_is_always_whole_on_the_display_with_the_pointer`, `the_bar_opens_again_where_the_person_pulled_it` |
| The bar can be moved | The same tried on a real Windows, with one display and with two | open |
| Everything can be taken back and done again | Several steps back and forward, by voice, by mouse and over MCP | open |
| Both systems do the same | What was not tried on Windows is named | open |
| Simple orders at once | Plain and named orders run without an AI | open |
| Simple orders at once | Orders for sound, light, music, pages, tabs and windows run without an AI in the words that people use, in English and nine languages of India, and an app is found however its name was parted | `a_page_gets_larger_and_smaller_in_everyday_words`, `the_sound_follows_everyday_words`, `the_sound_follows_the_words_of_every_language`, `windows_and_tabs_follow_the_words_of_every_language`, `a_name_counts_however_its_letters_are_parted` |
| Simple orders at once | A plain sum runs without an AI, and what only looks like one does not | `a_sum_is_worked_out_without_an_ai`, `a_sum_in_hindi_and_tamil_needs_no_ai`, `what_only_looks_like_a_sum_is_for_the_ai` |
| Simple orders at once | A sum that belongs to something else goes there: as an answer or behind "and then" to the AI, right after a dictated text into that, and during a task or the call of a coding agent to whoever works | `a_sum_that_answers_a_question_is_for_the_ai`, `what_goes_on_from_the_order_before_is_for_the_ai`, `a_sum_after_a_text_is_written_or_worked_out_as_the_person_says`, `what_is_said_to_a_running_task_stays_a_word_to_it`, `plain_words_during_a_call_are_for_the_agent` |
| Simple orders at once | The AI begins while the person still speaks, in English and with a translation. No step is done before the sentence is over, and each is judged with the translation | `the_ai_thinks_during_a_short_rest_and_nothing_is_done_before_the_end`, `a_decision_is_ready_when_the_sentence_is_over_and_nothing_is_pressed_before`, `a_translation_at_the_end_does_not_spoil_what_the_ai_thought`, `an_early_step_is_judged_with_the_translation`, `an_early_done_counts_only_behind_what_was_ordered` |
| Simple orders at once | The AI knows that openctrl waits by itself and checks the last step, so it can send "done" in the same reply. That does not count behind a page that nobody has seen, unless the page was the order | `the_ai_knows_that_openctrl_waits_and_checks_by_itself`, `the_ai_looks_at_a_page_that_it_has_not_seen_before_it_is_done`, `whoever_only_wants_something_opened_does_not_wait_for_another_look` |
| Simple orders at once | Everyday words with more behind them, or for somebody else, go to the AI | `close_this_is_the_page_or_the_window_and_nothing_else`, `words_for_somebody_else_are_none_for_openctrl` |
| Simple orders at once | Everything complex goes to the AI, and so does whatever is in doubt | open |
| Simple orders at once | Everything works with the AI alone, and a decision model only adds speed | `the_two_ways_with_the_ai_alone_ask_nobody_else`, `what_it_is_not_sure_of_is_for_the_ai`, `a_service_in_trouble_costs_no_order` |
| Simple orders at once | The person chooses one of five ways to decide, in the settings and by voice, with any AI that they have: "AI only", "AI only, as before", "Decisions first", "AI and decisions together" and "Sort first". Each one is a real choice. "AI only" is the standard, and "AI + Decisions" is called "Recommended" | `each_way_works_with_what_a_person_has`, `everything_is_set_by_voice_alone`, `what_is_chosen_in_the_window_counts_from_the_next_order_on`, `there_are_five_ways_to_decide_in_two_groups`, `without_internet_the_person_hears_it_once` |
| Simple orders at once | A way that is chosen while a task runs counts from the next order on, and the task goes on as it began. A second order while the first one is decided goes to the AI with it | `a_way_that_is_chosen_while_a_task_runs_counts_from_the_next_order_on`, `an_answer_that_comes_after_the_task_is_shown_all_the_same`, `a_second_order_while_the_first_one_is_decided_goes_to_the_ai_with_it` |
| Simple orders at once | Coding agents over MCP, the editor and a recording are as before in all five ways | `how_openctrl_decides_changes_nothing_for_an_agent`, `how_openctrl_decides_changes_nothing_for_the_editor`, `a_recording_goes_on_while_a_decision_model_picks` |
| Simple orders at once | The way to decide, the source of the decisions and its key are chosen by voice alone and without an AI, in English and nine languages of India. A longer sentence that begins like that is an order | `how_openctrl_decides_is_chosen_by_voice`, `the_ways_are_chosen_in_indian_languages_too`, `a_copied_key_is_tried_kept_and_taken_off_the_clipboard`, `nobody_gets_a_key_that_is_not_theirs`, `an_order_that_begins_like_a_choice_is_done`, `a_sentence_that_says_more_is_an_order`, `what_is_added_to_a_running_order_belongs_to_it`, `an_answer_to_the_ai_is_no_choice`, `a_name_that_is_dictated_is_a_part_of_the_text`, `a_translation_that_sounds_like_a_way_is_none`, `a_name_that_sounds_like_a_source_is_none`, `the_decisions_are_switched_off_and_on`, `the_last_choice_is_taken_back` |
| Simple orders at once | The sign-in of a coding agent is never used for the decisions. A key for an AI of the same company is | `a_coding_agent_as_the_ai_brings_no_key`, `a_key_is_kept_where_the_one_for_the_ai_is` |
| Simple orders at once | An update changes nothing: the AI decides alone. With "AI only, as before" the AI is told what it was told before the two sentences. What was added for safety stays in all five ways | `after_an_update_the_ai_decides_alone`, `the_ai_alone_hears_what_it_heard_before_there_was_a_choice`, `as_before_it_is_word_by_word_what_version_0_3_said_but_for_what_was_repaired`, `only_as_before_the_ai_is_not_told_that_openctrl_waits_by_itself`, `nothing_but_these_five_lines_is_different_as_before`, `what_is_not_there_is_not_replaced_by_something_similar`, `the_way_to_decide_that_was_chosen_counts_from_the_next_task_on` |
| Simple orders at once | In every way, a decision model never presses what sends, pays, deletes, accepts, buys, signs in or sets something. If it is slow, silent or refuses the key, the AI does the order as always, once, and the person hears of it once | `what_counts_is_never_pressed_for_it`, `what_counts_goes_to_the_ai_and_the_usual_rules`, `nothing_similar_takes_the_place_of_what_is_not_there`, `a_service_in_trouble_costs_no_order`, `a_service_that_hangs_holds_nobody_up`, `the_person_hears_once_that_the_service_does_not_work` |
| Simple orders at once | Decision models stand in the order Gemini, OpenAI, Jev, and without a choice the first one with a key decides | `without_a_choice_the_first_model_with_a_key_decides`, `the_first_source_with_a_key_is_asked`, `what_the_person_chose_is_never_replaced_by_another_one` |
| Simple orders at once | While somebody says a plain order or a sum, no AI is asked early | `the_ai_is_not_asked_early_for_what_needs_none` |
| Simple orders at once | While nobody orders anything, nothing goes to an AI or a decision model, and nothing costs | `nothing_goes_out_and_nothing_costs_while_nobody_orders_anything`, `nobody_is_asked_while_nobody_orders_anything`, `the_ai_is_not_asked_early_for_what_needs_none` |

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
  ordered presentation does openctrl hold a question back whatever its words are, twice at most. Everywhere else, also between two parts of a story and in a letter or a report,
  whose facts only the person may know, it tells a needless question by its words. It knows those of English, Hindi and Tamil and
  the common ones of other languages of India. In all others, and in rare wordings, one can come through.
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
- **A long job has no end before its work is done:** the test that stood here is one of the benchmark, and it shows that a whole job
  is not stopped after the time of a short one. What is missing is a test in which the AI says "done" in the middle of a job.
- **A presentation in the real app on Windows:** the whole way was only played with a pretend computer. What to try there stands in
  [the plan](../plans/presentations.md#to-try-on-a-real-windows).
- **A document that a web page paints as a picture:** openctrl may see nothing of the text there, so it does not know what arrived.
- **The bar on a real Windows:** the tests have a pretend window and a model of the displays. Nobody has pulled the bar on Windows
  since the repair. Only such a computer can tell whether the bar hears a fast mouse that has left it, and what happens at the border
  to a display with a much larger scale. What to try is under
  [number 22](../audit/windows/faults.md#22-the-bar-cannot-be-pulled-with-the-mouse).
- **Plain and named orders without an AI:** not all of them. Of the 38 in 1,000 test orders that were plain and still went to the AI,
  3 still do, and nobody can list all plain sentences. In languages other than English and those of India, openctrl knows them only
  if the speech service translates them. Nobody who speaks the languages of India has checked those words yet.
- **Whatever is in doubt goes to the AI:** two rows hold it for everyday words and sums. Nobody has looked for a test that holds it
  for all commands. An everyday order is also carried out at once if the AI has just asked something, and only a sum counts as the
  answer then.

The rows about the five ways are held by tests with a pretend AI, a pretend service and a pretend computer. They were not tried in the
real app or on Windows yet. What talk in the room costs that is no order is not tested: openctrl may take it for one.
