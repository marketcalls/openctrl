use crate::command::{Meaning, understand};

/// As on a computer in the United States.
fn answers(text: &str) -> Option<String> {
    answers_in(text, Some("en-US"))
}

fn answers_in(text: &str, language: Option<&str>) -> Option<String> {
    match understand(text, &[]) {
        Meaning::Sum(sum) => sum.answer(language),
        _ => None,
    }
}

fn all_are(cases: &[(&str, &str)], language: Option<&str>) {
    let all = cases
        .iter()
        .map(|(text, answer)| (*text, answers_in(text, language), *answer));
    let wrong: Vec<_> = all
        .filter(|(_, got, answer)| got.as_deref().unwrap_or_default() != *answer)
        .collect();
    assert!(wrong.is_empty(), "{language:?}: {wrong:#?}");
}

fn none_is(texts: &str) {
    let texts = texts.split('|').map(str::trim);
    let wrong: Vec<_> = texts
        .filter_map(|text| Some((text, answers(text)?)))
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_sum_needs_no_ai() {
    all_are(
        &[
            ("8+3+7+6", "8 + 3 + 7 + 6 = 24"),
            ("8 + 3 = ?", "8 + 3 = 11"),
            ("What is 18 percent of 2,450?", "18% of 2,450 = 441"),
            ("what's 15% of 60", "15% of 60 = 9"),
            ("add 12 and 30", "12 + 30 = 42"),
            ("Can you add 12 to 30, please?", "12 + 30 = 42"),
            ("add up 3, 4 and 5", "3 + 4 + 5 = 12"),
            (
                "what is the total of 1310 745 2280 and 95",
                "1310 + 745 + 2280 + 95 = 4430",
            ),
            ("the sum of 3 and 4", "3 + 4 = 7"),
            ("half of 90", "90 ÷ 2 = 45"),
            ("what is a third of 90", "90 ÷ 3 = 30"),
            ("a quarter of 10", "10 ÷ 4 = 2.5"),
            ("18 minus 23", "18 - 23 = -5"),
            ("how much is 18 - 23", "18 - 23 = -5"),
            ("subtract 5 from 20", "20 - 5 = 15"),
            ("take 5 away from 20", "20 - 5 = 15"),
            ("multiply 6 by 7", "6 × 7 = 42"),
            ("6 times 7", "6 × 7 = 42"),
            ("what is 6 x 7", "6 × 7 = 42"),
            ("how much is 6x7", "6 × 7 = 42"),
            ("calculate 6x7", "6 × 7 = 42"),
            ("6x7=", "6 × 7 = 42"),
            ("6 * 7", "6 × 7 = 42"),
            ("divide 90 by 4", "90 ÷ 4 = 22.5"),
            ("90 divided by 4", "90 ÷ 4 = 22.5"),
            ("calculate 90/4", "90 ÷ 4 = 22.5"),
            ("how much does 8 plus 3 make", "8 + 3 = 11"),
            ("12 plus 30 is how much", "12 + 30 = 42"),
            ("eight plus twenty five", "8 + 25 = 33"),
            ("add twelve and thirty-one", "12 + 31 = 43"),
            // As on paper: first times, then plus. And brackets.
            ("2 + 3 * 4", "2 + 3 × 4 = 14"),
            ("(2 + 3) * 4", "(2 + 3) × 4 = 20"),
            ("-5 + 3", "-5 + 3 = -2"),
            ("8 - 3 - 2 + 0", "8 - 3 - 2 + 0 = 3"),
        ],
        Some("en-US"),
    );
}

/// In the calculator that they have just opened, or instead of what was done. What that was knows only the AI.
#[test]
fn what_goes_on_from_the_order_before_is_for_the_ai() {
    none_is(
        "and then 8+3|And then add 12 and 30.|then 12 plus 30|and what is 18 percent of 2,450|also add 12 and 30|no, 12 + 30|\
         No, add 12 and 30|ok, and 8 + 3|please also add 12 and 30",
    );
    all_are(
        &[
            ("ok, 8 + 3", "8 + 3 = 11"),
            ("so what is 8 + 3", "8 + 3 = 11"),
            ("hey, can you add 12 and 30?", "12 + 30 = 42"),
        ],
        Some("en-US"),
    );
}

#[test]
fn nothing_gets_lost_and_a_rounded_answer_says_so() {
    all_are(
        &[
            ("0.1 + 0.2", "0.1 + 0.2 = 0.3"),
            ("1.1 * 3", "1.1 × 3 = 3.3"),
            ("1 divided by 1024", "1 ÷ 1024 = 0.0009765625"),
            ("10 divided by 3 times 3", "10 ÷ 3 × 3 = 10"),
            ("10 divided by 3", "10 ÷ 3 = 3.33, rounded"),
            ("20 divided by 3", "20 ÷ 3 = 6.67, rounded"),
            ("1 divided by 300", "1 ÷ 300 = 0.00333, rounded"),
            ("minus 20 divided by 3", "-20 ÷ 3 = -6.67, rounded"),
            ("-20 + 0 + 10 / 3", "-20 + 0 + 10 ÷ 3 = -16.67, rounded"),
            (
                "999999999999 * 999999999999",
                "999999999999 × 999999999999 = 999999999998000000000001",
            ),
            ("5 divided by 0", "Nothing can be divided by zero."),
            ("5 + 3 / (2 - 2)", "Nothing can be divided by zero."),
            // More than it can reckon with.
            (
                "999999999999999999 * 999999999999999999 * 999999999999999999",
                "",
            ),
        ],
        Some("en-US"),
    );
}

/// "2,450" is two and a half in one country and two thousand in another.
#[test]
fn numbers_are_read_as_in_the_language_of_the_system() {
    all_are(
        &[
            ("2,450 + 1", "2,450 + 1 = 2,451"),
            ("2.450 + 1", "2.450 + 1 = 3.45"),
            ("1,234,567.5 + 1", "1,234,567.5 + 1 = 1,234,568.5"),
            ("2,5 + 1", "2,5 + 1 = 3,5"),
            ("1.234,5 + 1", "1.234,5 + 1 = 1.235,5"),
            ("1,00,000 + 50,000", "1,00,000 + 50,000 = 1,50,000"),
            ("1000 * 1000", "1000 × 1000 = 1000000"),
        ],
        Some("en-US"),
    );
    all_are(
        &[
            ("90,000 + 20,000", "90,000 + 20,000 = 1,10,000"),
            ("100,000 + 100,000", "100,000 + 100,000 = 200,000"),
            ("what is 10% of 25,00,000", "10% of 25,00,000 = 2,50,000"),
        ],
        Some("en-IN"),
    );
    all_are(
        &[
            ("2.450 + 1", "2.450 + 1 = 2.451"),
            ("2,450 + 1", "2,450 + 1 = 3,45"),
            ("10 / 4 + 0", "10 ÷ 4 + 0 = 2,5"),
            ("2.5 + 1", "2.5 + 1 = 3.5"),
            // English words on a German computer: nobody knows.
            ("what is 18 percent of 2,450", ""),
            ("what is 18 percent of 2450", "18% of 2450 = 441"),
        ],
        Some("de-DE"),
    );
    for unsure in [None, Some("de-CH"), Some("en-DE"), Some("xx")] {
        all_are(
            &[
                ("2,450 + 1", ""),
                ("2.450 + 1", ""),
                ("2450 + 1.5", "2450 + 1.5 = 2451.5"),
                ("1,234.5 + 2,450", "1,234.5 + 2,450 = 3,684.5"),
            ],
            unsure,
        );
    }
    for broken in ["1,23 + 4,567,8", "12,34,56 + 1", "1.2.3 + 4", "007 + 1"] {
        assert_eq!(answers(broken), None, "{broken}");
    }
}

#[test]
fn money_stays_what_it_is() {
    all_are(
        &[
            ("$12 + $30", "$12 + $30 = $42"),
            ("18% of ₹2,450", "18% of ₹2,450 = ₹441"),
            ("Rs. 500 + Rs 20.50", "₹500 + ₹20.50 = ₹520.50"),
            ("12 € + 30 €", "12 € + 30 € = 42 €"),
            ("$10 divided by 4", "$10 ÷ 4 = $2.50"),
            ("$10 divided by 3", "$10 ÷ 3 = $3.33, rounded"),
            ("3 * $4.10", "3 × $4.10 = $12.30"),
            ("$5 minus $7", "$5 - $7 = -$2"),
            ("$90 divided by $30", "$90 ÷ $30 = 3"),
            // Not the same money, or only one of them is money.
            ("$12 + €30", ""),
            ("$12 + 30", ""),
            ("$3 * $4", ""),
            ("30 divided by $3", ""),
            ("12 dollars plus 30 rupees", ""),
        ],
        Some("en-US"),
    );
}

#[test]
fn what_only_looks_like_a_sum_is_for_the_ai() {
    none_is(
        "add 8+3+7+6 in the calculator|open the calculator and add 8+3|type 8+3|8+3+7+6 in the calculator|write 8 + 3 on the sheet|\
         add 12 and 30 minutes to the timer|add 12 and 30 to the cart|add 11 to that|add 12|add these|add page 12 and 30|\
         take 5 from 20 photos|half of the page|half of 90 pages|18 percent of 2,450 people|18 percent of this|18 percent|half|\
         open 8 + 3|minus 5|plus 5|3 times|what is 2 + 2 in binary|500 - 20%|two hundred plus five|8 + 3. Thanks Sam|8 + 3 + Sam|\
         18 percent off 2450|2450 plus 18 percent|5% + 3%|is 8 + 3 11|8 + 3 = 12|8 + 3 = 11|what percent of 20 is 5",
    );
    // Dates, times, telephone numbers, versions, ranges, scores and sizes.
    none_is(
        "18 - 23|3.5 - 4.0|12-30|9-5|10 - 12 - 2026|2026-01-02|12/05/2026|12/5/2026 + 3|1/2|24/7|what is 24/7|what is 9-11|\
         what is 9/11|10:30 + 45|+49 30 1234567|+49 + 30|98765 43210|555-1234 + 1|1-800-555 + 3|1920x1080|1920 × 1080|4 x 4|\
         what is 4x4|what is 2x4|what is 1920x1080|what's 4×4|\
         version 2 + 1|C++|3 + 2 bedrooms|5 km + 3 km|5 kg plus 3|12km + 3|2nd + 3|20° + 3|8 plus|plus 3|8|8 3|1,2,3|12 450 + 3|\
         what is 8|what is plus|2^3 + 1|8 + three people|one plus|12 and 30|press 2 plus 3|volume 20 + 10|room 12 + 14",
    );
    // Said aloud, nobody hears where the brackets are. And "into" is times in one country and a part of it in another.
    none_is("2 plus 3 times 4|20 minus 10 divided by 2|5 into 30|90 by 4|5 over 2");
}

#[test]
fn an_app_with_this_name_comes_first() {
    let app = crate::App {
        name: "1 + 1".into(),
        path: "1 + 1".into(),
    };
    let meaning = understand("open 1 + 1", std::slice::from_ref(&app));
    assert_eq!(meaning, Meaning::Open(app));
}
