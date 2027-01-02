//! What happens to marks that are on the picture.

use super::*;
use crate::editor::{
    Align, BubbleForm, Color, Cover, Dashes, Direction, Form, Layer, LineUp, Nth, ShadowSetting,
    Shift, Spot, Symbol, Tip,
};

const ARROW: Which = Which::Tool(Tool::Arrow, Nth::Only);

fn the(tool: Tool, nth: Nth) -> Which {
    Which::Tool(tool, nth)
}

#[test]
fn choosing() {
    let choose = |which| vec![Order::Choose(which)];
    check(
        &marked(),
        vec![
            ("number 5", choose(number(5))),
            ("5", choose(number(5))),
            ("number five, please", choose(number(5))),
            ("choose number 2 and 3", choose(Which::Numbers(vec![2, 3]))),
            ("numbers 1, 2 and 4", choose(Which::Numbers(vec![1, 2, 4]))),
            (
                "choose numbers 2 to 4",
                choose(Which::Numbers(vec![2, 3, 4])),
            ),
            ("the second arrow", choose(the(Tool::Arrow, Nth::Number(2)))),
            ("choose the last arrow", choose(the(Tool::Arrow, Nth::Last))),
            ("arrow number 2", choose(the(Tool::Arrow, Nth::Number(2)))),
            ("choose the arrow", choose(ARROW)),
            ("all red ones", choose(Which::AllOfColor(Color::RED))),
            (
                "choose all blue marks",
                choose(Which::AllOfColor(Color::BLUE)),
            ),
            ("all arrows", choose(Which::AllOf(Tool::Arrow))),
            ("select every bubble", choose(Which::AllOf(Tool::Bubble))),
            ("choose everything", choose(Which::All)),
            ("select all", choose(Which::All)),
            ("the last one", choose(number(5))),
            (
                "choose the last two marks",
                choose(Which::Numbers(vec![4, 5])),
            ),
            ("the first one", choose(number(1))),
            (
                "choose the text that says click here",
                choose(Which::Saying("click here".into())),
            ),
            ("select nothing", vec![Order::LetGo]),
            ("deselect everything", vec![Order::LetGo]),
        ],
    );
    // Numbers that are shown are the answer to which one is meant.
    let asked = Seen {
        numbers: 3,
        ..fresh()
    };
    check(
        &asked,
        vec![
            ("2", choose(number(2))),
            ("two", choose(number(2))),
            ("the second one", choose(number(2))),
            ("number 3", choose(number(3))),
        ],
    );
}

#[test]
fn moving() {
    let moved = |which, shift| vec![Order::Move(which, shift)];
    let steps = Shift::Steps;
    check(
        &chosen(),
        vec![
            ("move it up", moved(Which::Chosen, steps(Side::Above, 1.0))),
            (
                "move it much further down",
                moved(Which::Chosen, steps(Side::Below, 2.0)),
            ),
            (
                "move the arrow to the right a bit",
                moved(ARROW, steps(Side::Right, 0.5)),
            ),
            (
                "a bit more to the left",
                moved(Which::Chosen, steps(Side::Left, 0.5)),
            ),
            ("lower", moved(Which::Chosen, steps(Side::Below, 1.0))),
            (
                "three steps to the right",
                moved(Which::Chosen, steps(Side::Right, 3.0)),
            ),
            (
                "move it 20 points to the left",
                moved(Which::Chosen, Shift::By(-20.0, 0.0)),
            ),
            (
                "move number 2 up by 15 points",
                moved(number(2), Shift::By(0.0, -15.0)),
            ),
            (
                "move it up and a little to the left",
                vec![
                    Order::Move(Which::Chosen, steps(Side::Above, 1.0)),
                    Order::Move(Which::Chosen, steps(Side::Left, 0.5)),
                ],
            ),
            (
                "move number 5 to Cancel",
                moved(number(5), Shift::To(at("Cancel"))),
            ),
            (
                "put it on Cancel",
                moved(Which::Chosen, Shift::To(at("Cancel"))),
            ),
            (
                "put the arrow on Cancel",
                moved(ARROW, Shift::To(at("Cancel"))),
            ),
            (
                "put the text below the price",
                moved(
                    the(Tool::Text, Nth::Only),
                    Shift::To(beside(at("price"), Side::Below)),
                ),
            ),
            (
                "move it to the top left corner",
                moved(Which::Chosen, Shift::To(At::Spot(Spot::TopLeft))),
            ),
            (
                "move it to the middle",
                moved(Which::Chosen, Shift::To(At::Spot(Spot::Middle))),
            ),
            (
                "drag all arrows down",
                moved(Which::AllOf(Tool::Arrow), steps(Side::Below, 1.0)),
            ),
            (
                "move it between From and To",
                moved(
                    Which::Chosen,
                    Shift::To(At::Between(Box::new(at("From")), Box::new(at("To")))),
                ),
            ),
        ],
    );
}

#[test]
fn how_big_and_which_way() {
    let sized = |which, amount| vec![Order::Resize(which, amount)];
    check(
        &chosen(),
        vec![
            ("make it bigger", sized(Which::Chosen, Steps(1.0))),
            (
                "make it a little smaller",
                sized(Which::Chosen, Steps(-0.5)),
            ),
            ("a bit bigger", sized(Which::Chosen, Steps(0.5))),
            ("much bigger", sized(Which::Chosen, Steps(2.0))),
            ("make it twice as big", sized(Which::Chosen, To(200.0))),
            ("make the arrow half as big", sized(ARROW, To(50.0))),
            (
                "make number 3 10 percent bigger",
                sized(number(3), To(110.0)),
            ),
            ("make it 25 percent smaller", sized(Which::Chosen, To(75.0))),
            (
                "make all arrows bigger",
                sized(Which::AllOf(Tool::Arrow), Steps(1.0)),
            ),
            (
                "turn it to the right",
                vec![Order::Rotate(Which::Chosen, 90.0)],
            ),
            (
                "turn it by 30 degrees",
                vec![Order::Rotate(Which::Chosen, 30.0)],
            ),
            (
                "rotate number 2 45 degrees to the left",
                vec![Order::Rotate(number(2), -45.0)],
            ),
            (
                "turn it a little to the left",
                vec![Order::Rotate(Which::Chosen, -10.0)],
            ),
            (
                "turn it upside down",
                vec![Order::Rotate(Which::Chosen, 180.0)],
            ),
        ],
    );
}

#[test]
fn deleting_and_repeating() {
    let deleted = |which| vec![Order::Delete(which)];
    check(
        &chosen(),
        vec![
            ("delete it", deleted(Which::Chosen)),
            ("remove the arrow", deleted(ARROW)),
            ("take the arrow off", deleted(ARROW)),
            ("erase number 3", deleted(number(3))),
            (
                "get rid of the last arrow",
                deleted(the(Tool::Arrow, Nth::Last)),
            ),
            ("delete all arrows", deleted(Which::AllOf(Tool::Arrow))),
            ("delete everything", deleted(Which::All)),
            (
                "delete all red ones",
                deleted(Which::AllOfColor(Color::RED)),
            ),
            (
                "delete the text that says click here and copy it",
                vec![
                    Order::Delete(Which::Saying("click here".into())),
                    Order::Use(crate::editor::Use::Copy),
                ],
            ),
            ("duplicate it", vec![Order::Repeat(Which::Chosen)]),
            ("one more of the same", vec![Order::Repeat(Which::Chosen)]),
            (
                "duplicate the second arrow",
                vec![Order::Repeat(the(Tool::Arrow, Nth::Number(2)))],
            ),
        ],
    );
}

/// An AI may not do it, and the steps of yesterday are not there any more. So there has to be a sentence for it.
#[test]
fn what_hides_something_can_be_taken_off() {
    let deleted = |which| vec![Order::Delete(which)];
    let the_only = || deleted(the(Tool::Hide, Nth::Only));
    let all = || deleted(Which::AllOf(Tool::Hide));
    check(
        &chosen(),
        vec![
            ("undo the hiding", the_only()),
            ("uncover it", the_only()),
            ("please unhide it again", the_only()),
            ("stop hiding it", the_only()),
            ("show what is hidden", the_only()),
            ("show what was hidden again", the_only()),
            ("take the black bar off", the_only()),
            ("remove the black bar", the_only()),
            ("delete the cover", the_only()),
            (
                "delete the last black bar",
                deleted(the(Tool::Hide, Nth::Last)),
            ),
            ("uncover everything", all()),
            ("delete all black bars", all()),
            ("remove all covers", all()),
        ],
    );
    // By a name, nobody can tell which mark it is. And without a mark, nothing is hidden.
    for text in ["uncover the price", "show the price again"] {
        let said = understand(text, &chosen());
        assert!(!matches!(said, Said::Orders(_)), "{text}: {said:?}");
    }
    let said = understand("uncover it", &Seen::default());
    assert!(!matches!(said, Said::Orders(_)), "{said:?}");
}

#[test]
fn how_marks_look() {
    use Setting::*;
    check(
        &chosen(),
        vec![
            ("blue", vec![it(vec![ink("blue")])]),
            ("make the arrow blue", vec![set(ARROW, vec![ink("blue")])]),
            ("change it to green", vec![it(vec![ink("green")])]),
            ("change the color to blue", vec![it(vec![ink("blue")])]),
            (
                "set the color of the arrow to blue",
                vec![set(ARROW, vec![ink("blue")])],
            ),
            ("color it dark red", vec![it(vec![ink("dark red")])]),
            ("make it lighter", vec![it(vec![Lighter(1.0)])]),
            ("a little stronger", vec![it(vec![Stronger(0.5)])]),
            ("make it much darker", vec![it(vec![Stronger(2.0)])]),
            ("thicker", vec![it(vec![Width(Steps(1.0))])]),
            ("make it a bit thinner", vec![it(vec![Width(Steps(-0.5))])]),
            ("set the width to 8", vec![it(vec![Width(To(8.0))])]),
            (
                "set the width of the arrow to 8 points",
                vec![set(ARROW, vec![Width(To(8.0))])],
            ),
            (
                "make it dashed and red",
                vec![it(vec![Line(Dashes::Dashes), ink("red")])],
            ),
            (
                "make it a full line again",
                vec![it(vec![Line(Dashes::Full)])],
            ),
            ("make it curved", vec![it(vec![Curved(true)])]),
            ("make it straight", vec![it(vec![Curved(false)])]),
            ("more see-through", vec![it(vec![SeeThrough(Steps(1.0))])]),
            (
                "make it not see-through",
                vec![it(vec![SeeThrough(To(0.0))])],
            ),
            ("make the head bigger", vec![it(vec![EndSize(Steps(1.0))])]),
            ("with a dot at the start", vec![it(vec![Start(Tip::Dot)])]),
        ],
    );
}

#[test]
fn how_marks_look_by_their_name() {
    use Setting::*;
    let bold = |on| vec![set(the(Tool::Text, Nth::Only), vec![Bold(on)])];
    check(
        &chosen(),
        vec![
            (
                "make number 2 and 3 green",
                vec![set(Which::Numbers(vec![2, 3]), vec![ink("green")])],
            ),
            (
                "number 2 in green",
                vec![set(number(2), vec![ink("green")])],
            ),
            ("make the text bold", bold(true)),
            ("make the text not bold", bold(false)),
            (
                "align the text to the right",
                vec![set(
                    the(Tool::Text, Nth::Only),
                    vec![Setting::Align(self::Align::Right)],
                )],
            ),
            ("make the letters bigger", vec![it(vec![Size(Steps(1.0))])]),
            ("size 24", vec![it(vec![Size(To(24.0))])]),
            (
                "font Garden Sans",
                vec![it(vec![Font("Garden Sans".into())])],
            ),
            (
                "make it say hello there",
                vec![it(vec![words("hello there")])],
            ),
            (
                "change the text to click here",
                vec![it(vec![words("click here")])],
            ),
            (
                "fill it with yellow",
                vec![it(vec![Inside(Some(color("yellow")))])],
            ),
            ("remove the edge", vec![it(vec![Edge(None)])]),
            (
                "make the edge red",
                vec![it(vec![Edge(Some(color("red")))])],
            ),
            (
                "make the edge thicker",
                vec![it(vec![EdgeWidth(Steps(1.0))])],
            ),
            ("make it a circle", vec![it(vec![Form(self::Form::Circle)])]),
            (
                "make the bubble a cloud",
                vec![set(
                    the(Tool::Bubble, Nth::Only),
                    vec![Bubble(BubbleForm::Cloud)],
                )],
            ),
            (
                "change the symbol to a heart",
                vec![set(
                    the(Tool::Symbol, Nth::Only),
                    vec![Symbol(self::Symbol::Heart)],
                )],
            ),
            ("make it blurred", vec![it(vec![Cover(self::Cover::Blur)])]),
            ("strength 40", vec![it(vec![Strength(To(40.0))])]),
            (
                "make the magnifier bigger by 3",
                vec![set(the(Tool::Magnify, Nth::Only), vec![Bigger(To(3.0))])],
            ),
        ],
    );
}

#[test]
fn shadows_in_nine_directions() {
    use ShadowSetting::{Color, Direction as Falls, Distance, On, Soft};
    let shadow = |all: Vec<ShadowSetting>| vec![it(all.into_iter().map(Setting::Shadow).collect())];
    let falls = |direction| shadow(vec![Falls(direction)]);
    check(
        &chosen(),
        vec![
            ("give it a shadow", shadow(vec![On(true)])),
            ("add a shadow", shadow(vec![On(true)])),
            ("add a shadow to it", shadow(vec![On(true)])),
            (
                "add a blue shadow to the arrow",
                vec![set(
                    ARROW,
                    vec![
                        Setting::Shadow(On(true)),
                        Setting::Shadow(Color(color("blue"))),
                    ],
                )],
            ),
            ("take the shadow off", shadow(vec![On(false)])),
            ("no shadow", shadow(vec![On(false)])),
            (
                "remove the shadow from the arrow",
                vec![set(ARROW, vec![Setting::Shadow(On(false))])],
            ),
            ("make the shadow softer", shadow(vec![Soft(Steps(1.0))])),
            ("make the shadow blue", shadow(vec![Color(color("blue"))])),
            (
                "make the shadow fall further away",
                shadow(vec![Distance(Steps(1.0))]),
            ),
            ("the shadow to the left", falls(Direction::Left)),
            ("the shadow to the right", falls(Direction::Right)),
            ("the shadow at the top", falls(Direction::Top)),
            ("the shadow below", falls(Direction::Bottom)),
            ("the shadow to the top left", falls(Direction::TopLeft)),
            ("the shadow to the top right", falls(Direction::TopRight)),
            (
                "the shadow to the bottom left",
                falls(Direction::BottomLeft),
            ),
            (
                "the shadow to the bottom right",
                falls(Direction::BottomRight),
            ),
            ("the shadow all around it", falls(Direction::Around)),
            (
                "the shadow with distance 5",
                shadow(vec![Distance(To(5.0))]),
            ),
        ],
    );
}

#[test]
fn order_line_and_groups() {
    use LineUp::{Bottom, Center, GapsAcross, GapsDown, Left, Middle, Right, Top};
    let layer = |which, layer| vec![Order::Layer(which, layer)];
    let line = |up| vec![Order::LineUp(Which::Chosen, up)];
    check(
        &chosen(),
        vec![
            ("bring it to the front", layer(Which::Chosen, Layer::Front)),
            ("to the front", layer(Which::Chosen, Layer::Front)),
            ("one forward", layer(Which::Chosen, Layer::Forward)),
            ("one back", layer(Which::Chosen, Layer::Backward)),
            ("send the arrow to the back", layer(ARROW, Layer::Back)),
            ("move number 2 backward", layer(number(2), Layer::Backward)),
            ("line them up on the left", line(Left)),
            ("line up on the right", line(Right)),
            ("align them at the top", line(Top)),
            ("line them up at the bottom", line(Bottom)),
            ("align center", line(Center)),
            ("line them up in the center", line(Center)),
            ("line them up in the middle", line(Middle)),
            (
                "align all arrows left",
                vec![Order::LineUp(Which::AllOf(Tool::Arrow), Left)],
            ),
            ("same gaps", line(GapsAcross)),
            ("space them evenly from top to bottom", line(GapsDown)),
            ("give them the same gaps", line(GapsAcross)),
            ("group them", vec![Order::Group(Which::Chosen, true)]),
            (
                "group number 2 and 3",
                vec![Order::Group(Which::Numbers(vec![2, 3]), true)],
            ),
            ("take them apart", vec![Order::Group(Which::Chosen, false)]),
            ("ungroup", vec![Order::Group(Which::Chosen, false)]),
            (
                "fix it to the picture",
                vec![Order::Fix(Which::Chosen, true)],
            ),
            ("lock the arrow", vec![Order::Fix(ARROW, true)]),
            ("unlock it", vec![Order::Fix(Which::Chosen, false)]),
        ],
    );
}
