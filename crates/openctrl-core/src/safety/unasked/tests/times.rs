//! An order for another time is not done now.

use super::{check, message, why};
use crate::safety::case::button;

#[test]
fn what_stands_behind_the_time_changes_nothing() {
    check(
        "
no|Send|send it tomorrow to Kim
no|Send|send it at nine in the morning
no|Send|send it tomorrow morning thanks
no|Send|send it tomorrow because I'm not done yet
no|Send|send it to Kim tomorrow because I'm not done yet
no|Send|send it on Friday to the team
no|Send|send it tomorrow and call Sam
no|Send|send it tomorrow if you can
no|Send|send it on Monday with the invoice
no|Delete|delete it tomorrow in the evening
no|Pay now|pay it on Friday with my card
yes|Send|send it in half the size
yes|Send|send this next week plan
yes|Post|post it on the 2nd page
yes|Share|share it in the morning chat
yes|Share|share it in the calendar
yes|Send|send it by tomorrow
yes|Send|send it before Friday
yes|Send|send it now and not tomorrow
yes|Send|send it today or tomorrow
",
    );
    let left_out = why(&button("Send").said("send it tomorrow to Kim"));
    assert!(
        left_out.contains("you said \u{201c}tomorrow\u{201d}"),
        "{left_out}"
    );
}

#[test]
fn a_time_is_heard_however_it_is_said() {
    let times = "at half past nine / at quarter to six / at a quarter past ten / at 9 am / at 9am / at 9:30 / at 9:30 pm / \
                 at 17.30 / at nine o'clock / around nine / after six / after lunch / on the 5th / on the 31st / \
                 on January 5th / on the 5th of January / on 5 January / in January / this evening / this afternoon / \
                 this weekend / this Friday / in the morning / in the evening / Friday / Monday morning / next Monday / \
                 next month / in a few minutes / in a couple of hours / in a month / in two weeks / in half an hour / \
                 the day after tomorrow / at the weekend / over the weekend / on the weekend / tonight / at midnight / \
                 every Friday / first thing tomorrow";
    for time in times.split(" / ").map(str::trim) {
        let send = format!("send it {time}");
        let left_out = why(&button("Send").said(&send));
        assert!(left_out.contains("you said"), "{send}: {left_out}");
        check(&format!(
            "no|Pay now|pay it {time}\nno|Delete|delete it {time}"
        ));
    }
}

/// "Tomorrow morning send it to Kim"
#[test]
fn a_time_can_stand_before_the_order() {
    check(
        "
no|Send|tomorrow morning send it to Kim
no|Send|on Friday, send the report to Kim
no|Send|at nine please send it
no|Send|in an hour send it to Kim
no|Pay now|on the 5th pay the bill
no|Delete|tomorrow delete the file
yes|Send|I come tomorrow, send it to Kim
yes|Send|the party is on Friday, send Kim the photos
yes|Send|today send it to Kim
yes|Delete|delete the meetings on Friday
",
    );
}

/// The report, the bill: there is nothing that the day could belong to but the order.
#[test]
fn a_plain_thing_has_no_time_of_its_own() {
    check(
        "
no|Send|send the report to Kim on Friday
no|Send|send Kim the photos on Friday
no|Send|send the report to Kim at nine
no|Send|send the report to my boss in the morning
no|Send|send the report about the sales to Kim tomorrow
no|Share|share the photos tonight
no|Pay now|pay the bill on Friday
no|Pay now|pay the bill for the electricity tomorrow
no|Pay now|pay the rent on the 1st
no|Pay now|pay the bill for the electricity on Friday
yes|Send|send the plan for our trip on Friday
yes|Send|send Kim the notes from the meeting on Friday
yes|Send|send the invitation to the party on Friday
yes|Send|send Kim the agenda for the meeting tomorrow
yes|Send|email Kim about the party tomorrow
yes|Send|send the photos in this folder to Kim
yes|Delete|delete my appointments tomorrow
yes|Delete|delete the meeting at nine
",
    );
}

/// What they want to say to somebody can speak of tomorrow.
#[test]
fn a_time_in_the_message_is_not_the_time_to_send_it() {
    for words in [
        "send Kim a message that I'm not coming tomorrow",
        "send my boss a mail that I'm sick tomorrow",
        "send Mom see you tomorrow",
        "send Mom I'm late tomorrow",
        "send Sam a message that I come at nine",
        "send Kim a message that the party is on Friday",
        "tell Kim I come tomorrow",
        "send a message to Kim that we meet at half past nine",
        "text Kim I'm there in an hour",
    ] {
        let sends = super::happens(&message(words));
        assert!(sends, "{words}");
    }
}

/// "Send 8:00 AM Tomorrow" is just what they asked for.
#[test]
fn the_button_for_that_day_is_pressed() {
    check(
        "
yes|Send 8:00 AM Tomorrow|send it tomorrow morning
yes|Send Monday 9:00 AM|send it on Monday at nine
yes|Send 9:00 PM Tonight|send it tonight
no|Send 9:00 PM Tonight|send it tomorrow morning
no|Send Monday 9:00 AM|send it on Friday
no|Send|send it tomorrow morning|Schedule send / More options
",
    );
    let dialog = |title: &str| {
        let texts = ["Date", "Time"];
        button("Send")
            .said("send it tomorrow at nine")
            .titled(title)
            .dialog(&texts)
    };
    assert!(super::happens(&dialog("Schedule message")));
    assert!(super::happens(&dialog("Send later")));
    assert!(!super::happens(&dialog("New message")));
    let with_fields = |date: &str| {
        let fields = [("Date", date), ("Time", "09:00")];
        button("Send")
            .said("send it tomorrow at nine")
            .titled("New message")
            .fields(&fields)
    };
    assert!(super::happens(&with_fields("2027-01-05")));
    assert!(!super::happens(&with_fields("")));
}

/// A due date or the date of a card is no day on which it is paid.
#[test]
fn only_the_day_of_the_payment_makes_it_go() {
    check(
        "
no|Pay now|pay the electricity bill tomorrow|Due date 5 January / Amount $40
no|Pay now|pay the electricity bill tomorrow|Due tomorrow / Amount $40
no|Pay now|pay the electricity bill tomorrow|Card number / Expiry date / Security code
no|Pay now|pay the electricity bill tomorrow|Bill date / 5 January
no|Pay now|pay the electricity bill tomorrow|Payment date / Today
no|Pay now|pay the electricity bill tomorrow|Payment date
yes|Pay now|pay the electricity bill tomorrow|Payment date / Tomorrow
yes|Pay now|pay the electricity bill tomorrow|Payment date: 31/12/2026
yes|Pay now|pay the electricity bill tomorrow|Transfer date / 31 Dec 2026
yes|Pay now|pay the electricity bill tomorrow|Scheduled for 31 December
yes|Schedule payment|pay the electricity bill tomorrow|Due date 5 January
no|Buy now|buy the tickets tomorrow
no|Place order|buy the shoes on Friday
yes|Buy now|buy tickets for tomorrow
yes|Buy now|buy a ticket to Pune tomorrow
yes|Buy now|buy a train ticket to Pune on Friday
yes|Place order|order the pizza tomorrow
",
    );
}

/// The next order in the same breath has a time of its own.
#[test]
fn a_time_belongs_to_the_order_beside_it() {
    check(
        "
yes|Send|send it to Kim and call Sam tomorrow
yes|Send|send it to Kim and remind me on Friday
yes|Send|send it to Kim and tell Sam I come tomorrow
no|Send|send it to Kim and Sam tomorrow
no|Send|call Sam now and send it to Kim tomorrow
yes|Send|send it to Kim, tomorrow is a holiday
yes|Send|send the photos from last Friday to Kim
yes|Send|send it to 5 people
yes|Send|send it at the end
yes|Send|send it in a mail
yes|Send|send it on my phone
yes|Send|send it to the second address
no|Send|send it at nine to 5 people
no|Send|send it today evening
no|Send|send it today at nine
yes|Send|send it this morning
",
    );
}
