//! What must never be done on the word of a few lines of code.

use super::*;

#[test]
fn what_has_to_be_thought_about() {
    check_said(
        &fresh(),
        &Said::ForTheAi,
        "explain this picture with three steps|make it look friendlier|make the arrow the color of the sky|\
         point out what is important|make this picture ready for a report|put an arrow on the most expensive one|\
         write a summary of the picture|write a title for it|mark all prices|make it nicer|draw a cat|\
         put an arrow where I have to click|highlight what has changed|put an arrow on everything except Save|\
         don't put an arrow on Save|hide everything but the price|make the picture bigger|put a friendlier color on the arrow|\
         hide the arrow if it is red|this looks boring, make it better|annotate the form|the arrow is too long|\
         can you please explain this picture with three steps|make the sky darker|put the logo and the date in a nice order|\
         write a big red hello in the middle|blur the background|make it red and blue|a thick and thin border|\
         add torn edges to the bottom and the top|cover the name with a smiley|cross out the price|add my logo|\
         highlight the first line|underline the title twice|number the three buttons|number the buttons from left to right|\
         point to the button that is broken|mark the important parts|hide my name|remove the person on the left|\
         use a thicker line|use dashed lines|type my name at the top|blur everything except the face|pick the blue color and go",
    );
    check_said(
        &chosen(),
        &Said::ForTheAi,
        "make the red one blue|delete all red arrows|delete the second circle|hide number 5|put number 3 on Save|\
         make it look like the other ones|copy the arrow|it is too big|don't delete it|underline it|\
         too big|too thick|delete the last one and the first one|select the first and the last arrow|\
         double it|closer to Save|next to Save|the same on Cancel|turn the head off|make both ends round|\
         hide the arrow|give it a yellow background|give it a red border|outline it in red|choose the next one|\
         choose the other one|\
         put it on the other side|flip it|make them all the same size",
    );
}

#[test]
fn what_is_not_about_the_picture() {
    let texts = "open the browser|play music|what is the weather|call Sam|write a mail to Sam|write Sam a message|send it to Sam|\
        what time is it|set a timer for five minutes|remind me to buy milk|stop|yes|no|thank you|never mind|cancel|\
        scroll down|click Save|press enter|go back|how are you|who is that|turn on the light|turn the volume down|louder|\
        take a picture of this window|take another picture|take a picture of the screen and save it|\
        take a picture of this window and copy it|पूरी स्क्रीन की फोटो लो और सेव करो|முழு screen-ஐயும் படம் எடுத்து சேமி|open the last picture|find the picture with the invoice|\
        show me my last pictures|delete the file|move the file to the trash|close the tab|save the document|next song|\
        make a call|search for a hotel|add milk to my shopping list|open the calculator and play music|mute|\
        what does it say|is the shop open|good morning|make me a coffee|hello|translate this mail|\
        set the volume to 40 percent|hide the browser|hide this window|move the window to the left|write Sam that I am late|\
        mark the mail as read|\
        change my password|save it on my desktop|share it|move the meeting to Friday|what can I say|how do I draw an arrow";
    check_said(&fresh(), &Said::NotForTheEditor, texts);
    check_said(&chosen(), &Said::NotForTheEditor, texts);
}

/// Letters, chats and programs are written elsewhere, also while a picture lies open.
#[test]
fn what_is_written_for_somebody_else() {
    let texts = "write my boss I am sick|write my boss: see you at five|write our landlord that the heating is broken|\
        write the team that I am late|write a draft to Kim but don't send it|write a program that sorts my photos|\
        write me a snake game|write the class that reads the file|write a prompt for a logo|\
        write to Mara that I am late|write to mara that I will be late|type to Mara: I am on my way|write to my landlord|\
        write to the team that I am late|please write to our doctor|write to her that I am late|\
        connect my headphones|change the language|\
        move it to the trash|move them to the archive|show numbers|show numbers again|fine|Fine!|thinking";
    check_said(&fresh(), &Said::NotForTheEditor, texts);
    for text in texts.split('|') {
        let said = understand(text, &chosen());
        assert!(!matches!(said, Said::Orders(_)), "{text}: {said:?}");
    }
    check_said(
        &chosen(),
        &Said::ForTheAi,
        "write it into my notes|write this into Word, please|write it down|write on the button hello|write my name|\
            close this group|write to the left of it that it is free|change the language of the caption|\
            connect this phone and that one|write to do in big letters|\
         type hello and press enter|write hello but don't send it|type Sam at example dot com|high contrast",
    );
}

/// It is about both, and nobody is to hear only half of it.
#[test]
fn a_part_of_it_is_about_the_picture() {
    check_said(
        &fresh(),
        &Said::ForTheAi,
        "put an arrow on Save and open the browser|hide the name and send it to Sam|play music and make the picture gray",
    );
}

/// Each of them lacks something, so nobody knows what was meant.
#[test]
fn half_of_a_sentence_is_no_order() {
    for text in [
        "put a",
        "put a red",
        "make it",
        "make the",
        "move it",
        "move it to",
        "turn it",
        "write",
        "write in red",
        "hide the",
        "crop to",
        "and",
        "a little",
        "set the width to",
        "from Save to",
        "put an arrow from Save",
        "line them up",
        "the",
        "save it as",
        "rename my red style",
        "replace red with",
        "draw a line between Save and",
        "10 percent",
        "and do it again",
        "and do that",
        "next to Save",
    ] {
        for seen in [fresh(), chosen(), with_part()] {
            let said = understand(text, &seen);
            assert!(!matches!(said, Said::Orders(_)), "{text}: {said:?}");
        }
    }
}

/// Without any mark, "bigger" can mean the picture, how it is shown, or the letters in it.
#[test]
fn nobody_guesses_what_it_is() {
    for text in [
        "bigger",
        "make it bigger",
        "put a box around it",
        "a little higher",
        "7",
        "number them",
        "forward",
    ] {
        let said = understand(text, &fresh());
        assert!(!matches!(said, Said::Orders(_)), "{text}: {said:?}");
    }
}
