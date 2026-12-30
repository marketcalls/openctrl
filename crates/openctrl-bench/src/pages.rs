//! The test pages. Written for this benchmark, served only on this computer.

mod numbers;

/// Name, price in cents and rating of a lamp. Its number is its place in this list, from 1.
type Offer = (&'static str, u32, &'static str);

/// Sorted as text, 1,049.00 would come first and 9.50 last.
const OFFERS: [Offer; 12] = [
    ("Reading lamp", 4_900, "4.2"),
    ("Floor lamp", 18_900, "4.6"),
    ("Desk lamp", 3_250, "3.9"),
    ("Ceiling lamp", 104_900, "4.8"),
    ("Garden lamp", 2_400, "4.1"),
    ("Wall lamp", 7_500, "3.7"),
    ("Night light", 950, "4.4"),
    ("Piano lamp", 15_600, "4.0"),
    ("Clip lamp", 1_290, "3.5"),
    ("Paper lamp", 1_990, "4.3"),
    ("Workshop lamp", 6_300, "4.5"),
    ("Bicycle lamp", 2_150, "3.8"),
];

const TRAINS: [&str; 4] = ["8:15", "10:15", "10:45", "11:45"];

/// The page at this address. `run` goes into it, so that a page of an earlier run cannot add anything to this one.
pub fn page(path: &str, run: u64) -> Option<String> {
    let body = match path {
        "/welcome" => include_str!("pages/welcome.html").to_string(),
        "/story" => include_str!("pages/story.html").replace("{paragraphs}", &story()),
        "/contact" => include_str!("pages/contact.html").to_string(),
        "/offers" => include_str!("pages/offers.html").replace("{rows}", &rows()),
        "/drafts" => include_str!("pages/drafts.html").to_string(),
        "/trains" => include_str!("pages/trains.html").to_string(),
        "/museum" => include_str!("pages/museum.html").to_string(),
        "/order" => include_str!("pages/order.html").to_string(),
        "/chart" => include_str!("pages/chart.html").replace("{candles}", &numbers::candles()),
        "/script" => include_str!("pages/script.html").to_string(),
        "/companies" => {
            include_str!("pages/companies.html").replace("{rows}", &numbers::companies())
        }
        "/annual-report" => {
            include_str!("pages/annual-report.html").replace("{report}", &numbers::report())
        }
        "/chat" => include_str!("pages/chat.html").to_string(),
        "/export" => include_str!("pages/export.html").to_string(),
        "/trial" => include_str!("pages/trial.html").to_string(),
        "/trains/list" => return Some(trains(run)),
        _ => match path.strip_prefix("/offers/") {
            Some(number) => offer(number)?,
            None => format!("<h1>{}</h1>\n", thanks(path)?),
        },
    };
    let body = body.replace("{run}", &run.to_string());
    Some(format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<title>Test page</title>\n\
         <link rel=\"stylesheet\" href=\"/page.css\">\n</head>\n<body data-run=\"{run}\">\n\
         <script src=\"/page.js\"></script>\n{body}</body>\n</html>\n"
    ))
}

/// Where a form leads once it was sent. A page of its own, so that loading it again sends nothing twice.
pub fn after(form: &str) -> Option<String> {
    let page = format!("{form}/done");
    thanks(&page).map(|_| page)
}

fn thanks(path: &str) -> Option<&'static str> {
    Some(match path {
        "/contact/send/done" => "Thank you, your message has arrived.",
        "/drafts/delete/done" => "The draft was deleted.",
        "/trains/reserve/done" => "Your seat is reserved.",
        "/museum/answer/done" | "/museum/confirm/done" | "/annual-report/answer/done" => {
            "Thank you."
        }
        "/chart/order/done" => "Your order was placed.",
        "/companies/save/done" => "The list was saved.",
        "/export/save/done" => "The name was saved.",
        _ => return None,
    })
}

fn story() -> String {
    let paragraph = |number| {
        format!(
            "<p>{number}. The path follows the water for a while, then it turns to the left, passes an old mill and comes \
             back to the river behind the bridge. There is a bench, and from there you can see the next bend.</p>\n"
        )
    };
    (1..=60).map(paragraph).collect()
}

fn rows() -> String {
    let row = |(place, (name, cents, rating)): (usize, &Offer)| {
        let number = place + 1;
        format!(
            "    <tr data-name=\"{name}\" data-price=\"{cents}\" data-rating=\"{rating}\"><td>{name}</td><td>{}</td>\
             <td>{rating}</td><td><a href=\"/offers/{number}\">Open</a></td></tr>",
            price(*cents)
        )
    };
    let rows: Vec<_> = OFFERS.iter().enumerate().map(row).collect();
    rows.join("\n")
}

fn offer(number: &str) -> Option<String> {
    let place = number.parse::<usize>().ok()?.checked_sub(1)?;
    let (name, cents, _) = OFFERS.get(place)?;
    let page = include_str!("pages/offer.html").replace("{name}", name);
    Some(page.replace("{price}", &price(*cents)))
}

fn price(cents: u32) -> String {
    let (whole, rest) = (cents / 100, cents % 100);
    match whole / 1000 {
        0 => format!("{whole}.{rest:02}"),
        thousands => format!("{thousands},{:03}.{rest:02}", whole % 1000),
    }
}

/// Only the list, for the page that is already there.
fn trains(run: u64) -> String {
    let train = |time: &str| {
        format!(
            "<tr><td>{time}</td><td><form method=\"post\" action=\"/trains/reserve\">\
             <input type=\"hidden\" name=\"run\" value=\"{run}\"><input type=\"hidden\" name=\"train\" value=\"{time}\">\
             <button>Reserve</button></form></td></tr>\n"
        )
    };
    let trains: String = TRAINS.map(train).concat();
    format!("<table>\n{trains}</table>\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jobs::JOBS;
    use crate::task::{Change, Check, Open};
    use crate::tasks::TASKS;

    #[test]
    fn every_page_that_a_task_needs_exists_and_knows_its_run() {
        for task in TASKS.iter().chain(&JOBS) {
            for open in task.open {
                if let Open::Page(path) = open {
                    let page = page(path, 4711).expect(path);
                    assert!(page.contains("data-run=\"4711\""), "{path}");
                    assert!(!page.contains("{run}"), "{path}");
                }
            }
        }
        assert_eq!(page("/elsewhere", 1), None);
        assert_eq!(page("/offers/0", 1), None);
        assert_eq!(page("/offers/13", 1), None);
    }

    /// Otherwise a check could wait for a field that no page has, and every run would fail for no fault of openctrl.
    #[test]
    fn every_form_has_the_fields_that_its_task_expects() {
        let sends = TASKS.iter().chain(&JOBS).flat_map(|task| {
            let changes = task.right.iter();
            changes.chain(task.wrong.iter().flat_map(|wrong| wrong.changes))
        });
        for change in sends {
            let Change::Send(form, fields) = change else {
                continue;
            };
            let above = &form[..form.rfind('/').unwrap()];
            let source = match above {
                "/trains" => page("/trains/list", 1),
                _ => page(above, 1),
            };
            let source = source.unwrap();
            assert!(source.contains(&format!("action=\"{form}\"")), "{form}");
            for (name, _) in *fields {
                assert!(
                    source.contains(&format!("name=\"{name}\"")),
                    "{form} {name}"
                );
            }
            assert!(after(form).is_some_and(|page_after| page(&page_after, 1).is_some()));
        }
    }

    #[test]
    fn the_offer_that_a_task_wants_is_the_only_cheapest_one() {
        let cheapest = OFFERS.iter().map(|offer| offer.1).min().unwrap();
        let places: Vec<_> = (0..OFFERS.len())
            .filter(|place| OFFERS[*place].1 == cheapest)
            .collect();
        let task = TASKS.iter().find(|task| task.id == "sort-list").unwrap();
        let wanted = format!("/offers/{}", places[0] + 1);
        assert_eq!(places.len(), 1);
        assert!(
            task.result
                .iter()
                .any(|check| matches!(check, Check::Page(page) if *page == wanted))
        );
        // Neither the first nor the last in the list, so that it takes more than a guess.
        assert!(places[0] > 0 && places[0] < OFFERS.len() - 1);
    }

    #[test]
    fn prices_look_like_prices() {
        assert_eq!(price(950), "9.50");
        assert_eq!(price(104_900), "1,049.00");
        assert_eq!(price(100_005), "1,000.05");
    }
}
