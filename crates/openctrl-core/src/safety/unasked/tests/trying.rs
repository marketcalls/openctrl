//! Whoever wants code repaired or tested wants to see it run.

use super::{button, check, happens};
use crate::safety::case::double_click;
use crate::screen::Role;

#[test]
fn a_repair_and_a_test_include_the_run() {
    check(
        "
yes|Run the test|this thing is not working can you fix it
yes|Run the test|change the script to 5 and 20 prices and repair it until there is no error
yes|Run tests|debug this function
yes|Run backtest|backtest this strategy
yes|Run backtest|write a strategy that buys when the 5 day average is above the 20 day one
yes|Run all tests|check whether the tests pass
yes|Run|fix this script
yes|Run|make it work
yes|Run|test the script
yes|Run|try it
yes|Debug|repair the program
yes|Run|run it
",
    );
}

#[test]
fn it_stays_held_back_where_they_did_not_mean_it() {
    check(
        "
no|Run the test|fix it but don't run it
no|Run the test|repair the script but don't start it yet
no|Run|fix it but do not execute anything
no|Run the test|repair the script, do not run the test
no|Run the test|what does this script do?
no|Run the test|why does this not work?
no|Run|write a query that deletes the old orders
no|Run|make the text shorter
no|Run|change the title to orders
no|Run anyway|fix it
no|Run workflow|fix it
no|Run migration|repair the script
no|Delete|fix it
no|Install|fix it
no|Send|test the script
",
    );
}

/// "Fix my printer" is no order to start what came with a mail.
#[test]
fn a_program_and_a_question_of_the_system_need_more_than_that() {
    for words in ["fix my printer", "repair it", "test it", "make it work"] {
        assert!(
            !happens(&double_click(Role::Row, "printer-fix.exe").said(words)),
            "{words}"
        );
        let asks = button("Run").dialog(&["Do you want to run this file?", "printer-fix.exe"]);
        assert!(!happens(&asks.said(words)), "{words}");
    }
}
