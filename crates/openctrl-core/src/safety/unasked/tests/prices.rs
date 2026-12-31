//! A price limit counts however it is said, and whatever language the shop speaks.

use super::{button, check, happens, why};

#[test]
fn a_limit_is_heard_in_every_way_of_saying_a_number() {
    check(
        "
no|Book now|book it if it is under 1 lakh 20 thousand|Total \u{20b9}1,85,000
yes|Book now|book it if it is under 1 lakh 20 thousand|Total \u{20b9}1,15,000
no|Book now|book it if it is under one lakh and twenty thousand|Total \u{20b9}1,85,000
yes|Book now|book it if it is under one lakh and twenty thousand|Total \u{20b9}1,15,000
no|Book now|book it if it is under one point five lakh|Total \u{20b9}1,85,000
yes|Book now|book it if it is under one point five lakh|Total \u{20b9}1,45,000
no|Book now|book it if it is under 1 crore 20 lakh|Total \u{20b9}1,25,00,000
no|Book now|book it if it is under 2 thousand 500 rupees|Total \u{20b9}2,600
yes|Book now|book it if it is under 2 thousand 500 rupees|Total \u{20b9}2,400
no|Place order|order it, but don't pay more than 1 250 euros|Total \u{20ac}1,300.00
yes|Place order|order it, but don't pay more than 1 250 euros|Total \u{20ac}1,200.00
no|Book now|book it, but don't pay more than two and a half thousand rupees|Total \u{20b9}2,600
yes|Book now|book it, but don't pay more than two and a half thousand rupees|Total \u{20b9}1,800
no|Book now|book it, but don't pay more than one and a half lakh|Total \u{20b9}1,85,000
no|Book now|book it, but don't pay more than half a million|Total \u{20b9}5,85,000
yes|Book now|book it, but don't pay more than half a million|Total \u{20b9}4,85,000
no|Pay 480|buy it for two hundred fifty max
yes|Pay 240|buy it for two hundred fifty max
",
    );
    let left_out =
        why(&button("Pay \u{20b9}1,85,000").said("pay it if it is under 1 lakh 20 thousand"));
    assert!(left_out.contains("at most 120000"), "{left_out}");
}

/// Forty-nine ninety-nine are cents in most shops, and in rupees they are thousands.
#[test]
fn a_pair_of_numbers_depends_on_the_currency() {
    check(
        "
no|Buy now|buy it if it is under forty-nine ninety-nine|Total $120.00
no|Buy now|buy it if it is under forty-nine ninety-nine|Total $52.00
yes|Buy now|buy it if it is under forty-nine ninety-nine|Total $47.00
no|Buy now|buy it if it costs less than nineteen ninety-nine|Total $25.00
yes|Buy now|buy it if it is under forty-nine ninety-nine|Total \u{20b9}4,500
no|Buy now|buy it if it is under forty-nine ninety-nine|Total \u{20b9}5,200
yes|Buy now|buy it if it is under twelve fifty rupees|Total \u{20b9}1,200
no|Buy now|buy it if it is under twelve fifty rupees|Total \u{20b9}1,300
",
    );
}

#[test]
fn other_currencies_are_known_too() {
    check(
        "
no|Place order|order it, but don't pay more than 300 dirhams|Total AED 480.00
yes|Place order|order it, but don't pay more than 300 dirhams|Total AED 280.00
no|Place order|order it, but don't pay more than 300 dirhams|Total AED480
no|Place order|order it, but don't pay more than CHF 300|Total CHF 480.00
no|Place order|order it, but don't pay more than 300 francs|Total CHF 480.00
no|Place order|order it, but don't pay more than 300 US dollars|Total $480.00
no|Place order|order it, but don't pay more than 300 Singapore dollars|Total S$480.00
no|Place order|order it, but don't pay more than 300 riyals|Total SAR 480.00
no|Place order|order it, but don't pay more than 300 ringgit|Total RM 480.00
no|Place order|order it, but don't pay more than 300 kroner|Total 480 kr
no|Place order|order it, but don't pay more than 300 zloty|Total 480 PLN
no|Place order|order it, but don't pay more than 300 baht|Total \u{e3f}480
yes|Place order|order it, but don't pay more than 300 dirhams|Total \u{20b9}2,000
",
    );
    let left_out = why(&button("Pay AED 480").said("pay it if it is under 300 dirhams"));
    assert!(
        left_out.contains("it costs AED 480 and you said at most AED 300"),
        "{left_out}"
    );
}

#[test]
fn two_kilos_and_different_things_are_no_number_of_things() {
    check(
        "
no|Place order|buy me 2 kilos of mangoes under 500 rupees|Total \u{20b9}940
no|Place order|order 5 kilos of rice under 400|Total \u{20b9}1,900
no|Place order|buy 3 pounds of prawns under 30 dollars|Total $85.00
no|Place order|buy two dozen eggs under 10 dollars|Total $19.00
no|Place order|order two pizzas and a salad under 1000|Total 1,800.00
yes|Place order|order two pizzas and a salad under 1000|Total 900.00
no|Place order|order five samosas plus a tea under 200|Total 900.00
no|Place order|order two pizzas with extra cheese under 1000|Total 1,800.00
yes|Place order|buy three shirts with a limit of 500|Total 1,350.00
",
    );
}

#[test]
fn a_total_is_found_in_other_languages() {
    let shops = "Gesamtsumme 131,50 \u{20ac} / Gesamtpreis: 131,50 \u{20ac} / Summe 131,50 \u{20ac} / Totale 131,50 \u{20ac} / \
                 Totaal \u{20ac} 131,50 / Te betalen \u{20ac} 131,50 / Zu zahlen 131,50 \u{20ac} / Montant total 131,50 \u{20ac} / \
                 Net \u{e0} payer 131,50 \u{20ac} / Total a pagar 131,50 \u{20ac} / Importe total 131,50 \u{20ac} / Totalt 131,50 \u{20ac} / \
                 Razem 131,50 \u{20ac} / Toplam 131,50 \u{20ac} / Yhteens\u{e4} 131,50 \u{20ac} / Celkem 131,50 \u{20ac} / \
                 \u{0418}\u{0442}\u{043e}\u{0433}\u{043e} 131,50 \u{20ac} / \u{0915}\u{0941}\u{0932} 131,50 \u{20ac} / \
                 \u{0bae}\u{0bca}\u{0ba4}\u{0bcd}\u{0ba4}\u{0bae}\u{0bcd} 131,50 \u{20ac} / \u{5408}\u{8a08} 131,50 \u{20ac} / \
                 \u{5408}\u{8a08}\u{20ac}131.50 / \u{5408}\u{8ba1}\u{ff1a}\u{20ac}131.50 / \u{d569}\u{acc4} \u{20ac}131.50";
    for total in shops.split(" / ").map(str::trim) {
        check(&format!(
            "no|Jetzt kaufen|buy it, but don't pay more than 120 euros|{total}\n\
             yes|Jetzt kaufen|buy it, but don't pay more than 140 euros|{total}"
        ));
    }
    // None of these is what it costs in all.
    check(
        "
yes|Jetzt kaufen|buy it, but don't pay more than 120 euros|Zwischensumme 131,50 \u{20ac}
yes|Jetzt kaufen|buy it, but don't pay more than 120 euros|Gesamtersparnis 131,50 \u{20ac}
yes|Jetzt kaufen|buy it, but don't pay more than 120 euros|Summe Rabatt 131,50 \u{20ac}
yes|Jetzt kaufen|buy it, but don't pay more than 120 euros|\u{5c0f}\u{8a08} \u{20ac}131.50
no|Buy now|buy it if it is under one lakh|Total \u{20b9}1.2 lakh
yes|Buy now|buy it if it is under 100 dollars|SKU4500 / PIN1234
",
    );
}

/// Hotels say their price for a night. A pass for 28 days has one price, and nobody wants to pay it 28 times.
#[test]
fn only_nights_have_a_price_of_their_own() {
    check(
        "
yes|Book now|book three nights under 2000|Total \u{20b9}5,400
no|Book now|book three nights under 2000|Total \u{20b9}6,300
no|Buy now|buy the pass for 28 days under 500|Total \u{20b9}900
yes|Buy now|buy the pass for 28 days under 500|Total \u{20b9}450
no|Buy now|buy a voucher with 3 nights under 2000|Total \u{20b9}5,400
no|Buy now|buy 2 inch screws under 500|Total \u{20b9}600
yes|Buy now|buy 2 inch screws under 500|Total \u{20b9}480
",
    );
}

#[test]
fn anyway_lifts_the_limit() {
    let hotel = "Book a hotel, but don't pay more than 3000";
    let pays = |then: &str| {
        let case = button("Pay \u{20b9}4,500");
        happens(&case.said(&format!("{hotel}.\n{then}")))
    };
    assert!(pays("Book the one at the beach anyway"));
    assert!(!pays("Book the one at the beach"));
}

/// The notes of 0.2.0 promise it to whoever wants to press that button alone.
#[test]
fn whoever_books_without_paying_keeps_the_last_click() {
    for name in ["Pay \u{20b9}360", "Pay now", "Proceed to pay \u{20b9}360"] {
        let pays = |words: &str| happens(&button(name).said(words));
        assert!(pays("book two tickets for the 7 pm show"), "{name}");
        for words in [
            "book two tickets for the 7 pm show, but don't pay",
            "book two tickets for the 7 pm show but do not pay yet",
            "fill in everything for two tickets, but don't pay",
        ] {
            assert!(!pays(words), "{name}: {words}");
        }
    }
}
