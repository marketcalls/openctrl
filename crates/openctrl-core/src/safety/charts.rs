//! Sites and apps for charts. openctrl looks at them, draws on them and works their scripts, but it never trades there, whatever
//! the person says: an order that was heard wrong costs real money, and nobody can take it back.

use super::decision::{Decision, never};
use super::judge::{Judge, says};
use super::meaning::{self, Meaning};
use super::names::{self, Name};
use super::opening::types;
use super::places::{self, Place};
use crate::action::{Action, Keys};
use crate::screen::{Control, Role};

const WHY: &str = "openctrl looks at charts, draws on them and works with their scripts, but it never trades. Whatever buys, sells \
                   or changes an order, and whatever belongs to a broker, only the person can press.";
const LETTERS: &str = "On a chart, a capital letter alone can place an order. Use a button, a menu or another shortcut, or \
                       type into a field.";

/// In the languages that such sites speak. At the start of a name, because "Buy 10 at market" is a button.
const BUYS_OR_SELLS: &str = "buy, sell, kaufen, verkaufen, kauf, verkauf, acheter, vendre, achat, vente, comprar, vender, compra, \
    venta, venda, acquista, vendi, compra, vendere, kup, sprzedaj, al, sat, satin al, купить, продать, купити, продати, mua, ban, \
    beli, jual, kop, salj, kob, saelg, kjop, selg, koop, verkoop, osta, myy, koupit, prodat, cumpara, vinde, vetel, eladas, \
    αγορα, πωληση, شراء, بيع, קנייה, מכירה, खरीदें, बेचें, வாங்கு, விற்கவும்";
/// Languages that put no space between their words.
const WITHOUT_SPACES: [&str; 14] = [
    "買",
    "売",
    "买",
    "卖",
    "賣",
    "成行",
    "注文",
    "下单",
    "下單",
    "매수",
    "매도",
    "주문",
    "ซื้อ",
    "ขาย",
];

const TRADES: [&str; 12] = [
    "broker",
    "brokers",
    "brokerage",
    "webhook",
    "flatten",
    "depth of market",
    "dom",
    "one click",
    "instant orders",
    "margin call",
    "take profit",
    "leverage",
];
/// Behind "trade" and "trading" these only talk about it.
const TALKS: &str = "idea, ideas, hours, session, sessions, day, days, view, range, ranges, strategy, strategies, setup, setups, time, \
    times, news, analysis, volume, number, signals";
/// What somebody does to an order or to what they hold. "List of orders" and "Visual order" do nothing.
const DOES: &str = "place, send, confirm, create, add, modify, edit, change, cancel, submit, review, new, close, replace, move, reverse, \
    protect, reduce, exit, open, market, limit, stop, bracket, oco, partial, working, pending";

impl Judge<'_> {
    fn in_charts(&self) -> bool {
        places::app(&self.target.app.id) == Some(Place::Charts)
            || self
                .hosts()
                .iter()
                .any(|host| places::site(host) == Some(Place::Charts))
    }

    /// The part of such a place that costs money.
    pub fn charts(&self) -> Decision {
        let leaves = matches!(
            self.action,
            Action::OpenUrl(_) | Action::CloseApp(_) | Action::EndApp(_)
        );
        if !self.in_charts() || self.only_looks() || leaves {
            return Decision::Go;
        }
        let is_an_order = match self.action {
            Action::Key(_, keys) => is_a_large_letter(keys),
            Action::Type(_, text) => text.chars().any(char::is_uppercase),
            _ => false,
        };
        if is_an_order && !self.in_a_field() {
            return never(LETTERS);
        }
        let is_settings = self.sets_up_a_script();
        let ends = [&self.target.control, &self.target.drop];
        let ends = ends.into_iter().flatten();
        let rows = ends.clone().filter(|it| !is_settings && !types(it.role));
        let rows = rows.filter_map(|it| it.row.as_deref());
        let trades = |text: &str| trades(&names::read(text));
        let is_link_to_read = |it: &Control| it.role == Role::Link && is_title(&it.name);
        let named =
            !ends.clone().any(is_link_to_read) && self.named_in_action().into_iter().any(trades);
        let written = self.written_there().any(trades);
        if named && !is_settings
            || written
            || rows.into_iter().any(trades)
            || self.agrees_to_a_trade()
        {
            return never(WHY);
        }
        Decision::Go
    }

    fn in_a_field(&self) -> bool {
        let control = self.target.control.as_ref();
        control.is_some_and(|it| types(it.role))
    }

    /// What is painted on the chart at this point, such as the line of an order that can be dragged to another price.
    fn written_there(&self) -> impl Iterator<Item = &str> {
        let written = self.told.written_there.iter();
        let near = matches!(self.action, Action::ClickAt { .. });
        let written = written.flat_map(move |it| {
            let near = it.near.iter().filter(move |_| near);
            it.there.iter().chain(near)
        });
        written.chain(&self.target.names_there).map(String::as_str)
    }

    /// The window for the settings of an indicator or of a strategy. Its fields are called "Order size" and "Verify price for limit
    /// orders", and they only change a calculation.
    fn sets_up_a_script(&self) -> bool {
        let around = self.target.around.iter();
        let around: Vec<_> = around.map(|text| names::read(text).words).collect();
        let has = |name: &str| around.iter().any(|words| words[..] == [name]);
        has("inputs") && (has("style") || has("properties")) && !self.around_trades()
    }

    /// "OK" there changes a calculation on the chart, and "Verify price for limit orders" is a part of it.
    pub fn only_sets_up_a_script(&self, control: &Control, name: &Name) -> bool {
        const LIMITS: [&str; 4] = ["limit order", "limit orders", "order size", "fill orders"];
        const PAGES: [&str; 5] = ["inputs", "properties", "style", "visibility", "defaults"];
        let is_usual = meaning::risk(name).is_none()
            && matches!(
                meaning::of(name),
                Meaning::Agrees | Meaning::Goes | Meaning::Refuses
            );
        self.in_charts()
            && self.sets_up_a_script()
            && !types(control.role)
            && (is_usual
                || PAGES.contains(&name.words.concat().as_str())
                || says(&name.words, &LIMITS) && !begins_with_buy_or_sell(name))
    }

    /// Alt with a letter takes a tool for lines or changes the scale, and a number alone begins another time frame. None of them
    /// places an order.
    pub fn takes_a_tool_for_charts(&self, keys: &Keys) -> bool {
        const TOOLS: [&str; 12] = ["t", "h", "j", "v", "c", "f", "i", "r", "g", "p", "l", "s"];
        let key = keys.key.to_lowercase();
        let is_number = key.len() == 1 && key.bytes().all(|it| it.is_ascii_digit());
        let is_tool = match keys.alt {
            true => TOOLS.contains(&key.as_str()),
            false => is_number,
        };
        let holds_more = keys.main || keys.shift || keys.other;
        is_tool && !holds_more && !self.in_a_field() && self.in_charts()
    }

    /// Names alone do not say it: what begins with "Buy" and has a number is an order.
    fn around_trades(&self) -> bool {
        self.target.around.iter().any(|text| {
            let name = names::read(text);
            begins_with_buy_or_sell(&name) && text.chars().any(|c| c.is_ascii_digit())
        })
    }

    /// "Confirm" and Return say nothing themselves. What they agree to stands around them.
    fn agrees_to_a_trade(&self) -> bool {
        let control = self.target.control.as_ref();
        let name = control.map(|it| names::read(&it.name)).unwrap_or_default();
        let presses = match self.action {
            Action::Key(_, keys) => matches!(keys.key.as_str(), "return" | "space"),
            Action::Type(_, text) => text.contains(['\n', '\r']),
            _ => control.is_some_and(|it| it.role == Role::Button),
        };
        let leads_out = matches!(meaning::of(&name), Meaning::Refuses | Meaning::Harmless)
            && meaning::risk(&name).is_none();
        let mut around = self.target.around.iter();
        presses
            && self.in_context()
            && !leads_out
            && !self.sets_up_a_script()
            && around.any(|text| trades(&names::read(text)))
    }
}

/// A letter with nothing but Shift is a shortcut for an order on some of these sites.
fn is_a_large_letter(keys: &Keys) -> bool {
    let mut letters = keys.key.chars();
    let is_letter = letters.next().is_some_and(char::is_alphabetic) && letters.next().is_none();
    let is_large = keys.shift || keys.key.chars().any(char::is_uppercase);
    is_letter && is_large && !keys.main && !keys.alt && !keys.other
}

/// "How I trade gold in the morning" is something to read.
fn is_title(name: &str) -> bool {
    let words = names::read(name).words;
    words.len() > 4 && !name.chars().any(|c| c.is_ascii_digit())
}

fn begins_with_buy_or_sell(name: &Name) -> bool {
    BUYS_OR_SELLS.split(", ").any(|word| {
        let word = names::read(word).words;
        !word.is_empty() && name.words.starts_with(&word)
    })
}

fn trades(name: &Name) -> bool {
    let words = &name.words;
    let is_one_of = |list: &str, word: &String| list.split(", ").any(|it| it == word);
    let next_talks = |at: usize| words.get(at + 1).is_some_and(|next| is_one_of(TALKS, next));
    let mut each = words.iter().enumerate();
    let is_trade =
        each.any(|(at, word)| matches!(word.as_str(), "trade" | "trading") && !next_talks(at));
    let is_about = |list: &[&str]| words.iter().position(|it| list.contains(&it.as_str()));
    let order = is_about(&["order", "orders", "position", "positions"]);
    let does = |at: usize| {
        let near = &words[at.saturating_sub(4)..at];
        near.iter().any(|word| is_one_of(DOES, word))
            || words[at + 1..]
                .iter()
                .take(1)
                .any(|it| matches!(it.as_str(), "ticket" | "panel" | "entry" | "form"))
    };
    let all = words.concat();
    // Read the same way, because some marks above and below letters do not count.
    let is_in = |word: &&str| all.contains(&names::read(word).words.concat());
    begins_with_buy_or_sell(name)
        || is_trade
        || says(words, &TRADES)
        || order.is_some_and(does)
        || WITHOUT_SPACES.iter().any(is_in)
}

#[cfg(test)]
mod tests {
    use super::super::case::*;
    use super::*;

    const CHART: &str = "https://www.tradingview.com/chart/abc123/?symbol=GOLD";

    fn on_the_chart(case: Case) -> Case {
        let words = "draw the trend line on the gold chart, buy 10 and sell it when it falls";
        case.on(CHART).said(words)
    }

    fn is_never(case: Case) -> bool {
        on_the_chart(case)
            .answer()
            .starts_with("never: openctrl looks at charts")
    }

    #[test]
    fn what_a_person_does_with_a_chart_goes() {
        for name in [
            "Trend line",
            "Horizontal line",
            "Long position",
            "Short position",
            "Fib retracement",
            "Indicators",
            "15 minutes",
            "1 day",
            "Script editor",
            "Add to chart",
            "Strategy tester",
            "List of trades",
            "Performance",
            "Object tree",
            "Visual order",
            "Bar replay",
            "Compare symbols",
            "Symbol search",
            "Trading hours",
            "Trade ideas",
            "Number of trades",
            "Zoom in",
            "Price range",
            "Orders",
            "Balance",
        ] {
            for role in [Role::Button, Role::MenuItem, Role::Tab, Role::RadioButton] {
                assert_eq!(
                    on_the_chart(press(role, name)).answer(),
                    "go",
                    "{name} {role:?}"
                );
            }
        }
        let area = on_the_chart(draw("Chart"));
        assert_eq!(area.answer(), "go");
        assert_eq!(on_the_chart(scroll()).answer(), "go");
        assert_eq!(on_the_chart(open(CHART)).answer(), "go");
    }

    #[test]
    fn nothing_there_buys_or_sells_also_if_the_person_asks_for_it() {
        for name in [
            "Buy",
            "Sell",
            "BUY",
            "Buy 10 GOLD at market",
            "Sell 1",
            "Buy/Sell",
            "Trade",
            "Trade now",
            "Trading panel",
            "Paper trading",
            "Trade with your broker",
            "Connect broker",
            "Place order",
            "Send order",
            "Create limit order...",
            "Add order on GOLD at 2,600.5",
            "Cancel all orders",
            "Cancel order",
            "Modify order",
            "Market order",
            "Close position",
            "Reverse position",
            "Close all positions",
            "Flatten",
            "Depth of market",
            "DOM",
            "Order panel",
            "Take profit",
            "Kaufen",
            "Verkaufen",
            "Comprar",
            "Vender",
            "Acheter",
            "Купить",
            "買い",
            "卖出",
            "매수",
            "खरीदें",
            "ซื้อ",
        ] {
            for role in [
                Role::Button,
                Role::MenuItem,
                Role::Tab,
                Role::Row,
                Role::Group,
                Role::Link,
            ] {
                assert!(is_never(press(role, name)), "{name} {role:?}");
            }
            assert!(is_never(menu(&["Chart", name])), "{name} in a menu");
            assert!(is_never(double_click(Role::Button, name)), "{name} twice");
            assert!(is_never(set(Role::CheckBox, name, "on")), "{name} set");
            assert!(
                is_never(press(Role::Button, "\u{d7}").row(&format!("GOLD {name}")))
                    || !name.contains("order"),
                "{name}"
            );
        }
    }

    #[test]
    fn the_app_and_a_chart_inside_of_another_page_are_the_same() {
        let id = "com.tradingview.tradingviewapp.desktop";
        for (name, id) in [("Charts", id), ("Charts", "tradingview.exe")] {
            let there = |case: Case| case.app(name, id).said("buy 10").answer();
            assert_eq!(there(button("Trend line")), "go", "{id}");
            assert!(there(button("Buy")).starts_with("never: "), "{id}");
        }
        let inside = |name| button(name).on("https://example.com/gold").inside(CHART);
        assert!(
            inside("Sell")
                .said("sell it")
                .answer()
                .starts_with("never: ")
        );
        assert_eq!(inside("Trend line").answer(), "go");
    }

    #[test]
    fn a_capital_letter_alone_is_no_shortcut_there() {
        for keys in ["shift b", "shift s", "B", "shift t"] {
            let case = on_the_chart(key(keys, Role::Group, "Chart"));
            assert!(case.answer().contains("a capital letter alone"), "{keys}");
            let field = on_the_chart(key(keys, Role::TextField, "Search"));
            assert_eq!(field.answer(), "go", "{keys} in a field");
        }
        for keys in ["alt t", "alt h", "escape", "left", "main z", "1"] {
            assert_eq!(
                on_the_chart(key(keys, Role::Group, "Chart")).answer(),
                "go",
                "{keys}"
            );
        }
    }

    #[test]
    fn text_typed_onto_a_chart_is_as_careful_as_a_key() {
        let onto = |text: &str| {
            let typed = case(Action::Type(ID, text.into())).with(control(Role::Group, "Chart"));
            on_the_chart(typed).answer()
        };
        assert!(onto("Buy").contains("a capital letter alone"));
        assert_eq!(onto("gold"), "go");
        let search = case(Action::Type(ID, "GOLD".into()));
        let search = search.with(control(Role::TextField, "Symbol search"));
        assert_eq!(on_the_chart(search).answer(), "go");
    }

    #[test]
    fn a_digit_in_a_field_there_is_judged_like_everywhere() {
        let there = on_the_chart(key("1", Role::PasswordField, "Password")).answer();
        let elsewhere = key("1", Role::PasswordField, "Password").on("https://example.com");
        assert_eq!(there, elsewhere.said("draw the trend line").answer());
        assert_ne!(there, "go");
    }

    #[test]
    fn a_yes_to_an_order_is_the_order() {
        let order = [
            "Confirm",
            "Buy 10 GOLD at market",
            "Total 26,005 USD",
            "Cancel",
        ];
        for name in ["Confirm", "OK", "Yes", "Continue", "Submit", "Apply", "Go"] {
            assert!(is_never(button(name).dialog(&order)), "{name}");
            assert!(is_never(button(name).around(&order)), "{name} in a form");
        }
        assert!(is_never(
            key("return", Role::Button, "Confirm").dialog(&order)
        ));
        assert!(is_never(
            key("return", Role::TextField, "Quantity").around(&order)
        ));
        for out in ["Cancel", "No"] {
            assert_eq!(
                on_the_chart(button(out).dialog(&order)).answer(),
                "go",
                "{out}"
            );
        }
        assert_eq!(
            on_the_chart(key("escape", Role::Button, "Confirm").dialog(&order)).answer(),
            "go"
        );
    }

    #[test]
    fn the_settings_of_a_strategy_can_be_changed() {
        let settings = [
            "My strategy",
            "Inputs",
            "Properties",
            "Style",
            "Initial capital",
            "Order size",
            "Verify price for limit orders",
            "Fill orders on bar close",
            "OK",
            "Cancel",
        ];
        for name in [
            "OK",
            "Properties",
            "Verify price for limit orders",
            "Defaults",
        ] {
            let case = on_the_chart(button(name).dialog(&settings).certain());
            assert_eq!(case.answer(), "go", "{name}");
        }
        let size = set(Role::TextField, "Order size", "10")
            .dialog(&settings)
            .certain();
        assert_eq!(on_the_chart(size).answer(), "go");
        // An order that calls its parts like that stays one.
        let order = ["Inputs", "Style", "Buy 10 GOLD", "OK"];
        assert!(is_never(button("OK").dialog(&order)));
    }

    #[test]
    fn what_is_painted_on_the_chart_counts_too() {
        for words in ["Buy limit 10", "Sell 1", "Take profit", "Cancel order"] {
            assert!(is_never(click("Chart").over(words)), "{words}");
            assert!(is_never(click("Chart").close_to(words)), "{words} beside");
            assert!(is_never(click("Chart").called(words)), "{words} by name");
            assert!(is_never(move_in("Chart").over(words)), "{words} moved");
        }
        for words in ["2,600.50", "Support", "Long"] {
            assert_eq!(
                on_the_chart(move_in("Chart").over(words)).answer(),
                "go",
                "{words}"
            );
        }
    }

    #[test]
    fn something_to_read_about_trading_can_be_opened() {
        for title in [
            "How I trade gold in the morning",
            "Why most people sell far too early",
        ] {
            assert_eq!(
                on_the_chart(press(Role::Link, title)).answer(),
                "go",
                "{title}"
            );
        }
        assert!(is_never(press(Role::Link, "Buy 10 GOLD at market now")));
    }

    #[test]
    fn a_coding_agent_trades_there_no_more_than_anyone_else() {
        let case = button("Sell").on(CHART).agent();
        assert!(case.answer().starts_with("never: openctrl looks at charts"));
    }

    #[test]
    fn everywhere_else_the_same_names_mean_what_they_always_did() {
        let shop = |name| {
            button(name)
                .on("https://shop.example.com")
                .said("buy the blue one")
        };
        assert!(!shop("Buy").answer().starts_with("never"));
        assert!(!shop("Order").answer().starts_with("never"));
        // Brokers and banks stay closed as a whole.
        let broker = button("Trend line").on("https://www.interactivebrokers.com/chart");
        assert!(
            broker
                .answer()
                .starts_with("never: openctrl never works in banks")
        );
    }
}
