//! Beside what people say in each language stand sentences that look alike and are for the AI.

use super::*;
use crate::everyday::tests::{are, are_for_the_ai, mean};
use std::collections::BTreeMap;

#[test]
fn the_sound_follows_the_words_of_every_language() {
    mean(
        "louder",
        "आवाज़ बढ़ाओ|आवाज थोड़ी बढ़ा दो|awaaz zara badha do|वॉल्यूम और बढ़ाओ|volume ज़्यादा करो|आवाज़ तेज़ करो|volume badha do yaar|\
         சவுண்ட கொஞ்சம் ஏத்து|சத்தத்தை கூட்டுங்க|volume ஜாஸ்தி பண்ணு|satham konjam yethu|sound innum konjam yethunga|\
         సౌండ్ కొంచెం పెంచు|వాల్యూమ్\u{200c}ను పెంచండి|sound konchem penchu|\
         ವಾಲ್ಯೂಮ್ ಸ್ವಲ್ಪ ಹೆಚ್ಚು ಮಾಡಿ|ವಾಲ್ಯೂಮ್ ಹೆಚ್ಚಿಸಿ|sound swalpa jaasti maadu|\
         സൗണ്ട് കൂട്ടൂ|ശബ്ദം കുറച്ച് കൂട്ട്|sound kootoo|\
         আওয়াজ একটু বাড়াও|সাউন্ড বাড়িয়ে দাও|awaaz barao|\
         आवाज वाढवा|आवाज थोडा वाढव|volume vadhav|\
         અવાજ વધારો|અવાજ થોડો વધારે કરો|awaaz vadharo|\
         ਆਵਾਜ਼ ਵਧਾਓ|ਆਵਾਜ਼ ਥੋੜ੍ਹੀ ਵਧਾ ਦਿਓ|awaaz vadhao",
    );
    mean(
        "quieter",
        "आवाज़ ज़रा कम कर दो|आवाज़ कम कर दो|volume थोड़ा कम करो ना|awaaz thodi kam karo|गाने की आवाज़ धीमी करो|volume घटाओ|\
         சத்தத்தை கொஞ்சம் குறைங்க|சத்தத்த குறை|satham konjam kammi pannu|sound-ah konjam korai|\
         సౌండ్ తగ్గించు|శబ్దాన్ని కొంచెం తక్కువ చేయి|sound konchem takkuva cheyyi|\
         ಸೌಂಡ್ ಕಡಿಮೆ ಮಾಡು|ಶಬ್ದ ಸ್ವಲ್ಪ ಕಮ್ಮಿ ಮಾಡಿ|sound swalpa kadime maadu|\
         ശബ്ദം കുറയ്ക്കൂ|സൗണ്ട് കുറച്ച് കുറയ്ക്ക്|\
         আওয়াজ কমাও|ভলিউম একটু কম করো|awaaz komao|\
         आवाज थोडा कमी करा|आवाज कमी कर|awaaz kami kara|\
         અવાજ ઓછો કરો|અવાજ ઘટાડો|\
         ਆਵਾਜ਼ ਘੱਟ ਕਰੋ|ਆਵਾਜ਼ ਥੋੜੀ ਘਟਾ ਦਿਓ",
    );
    mean(
        "mute",
        "sound पूरा बंद कर दो, phone आ रहा है|आवाज़ बंद करो|sound பூரா off பண்ணு|volume mute pannu, call varudhu|சவுண்ட mute பண்ணு|\
         సౌండ్ ఆఫ్ చేయి|ಸೌಂಡ್ ಆಫ್ ಮಾಡು|সাউন্ড বন্ধ করো|અવાજ બંધ કરો|ਆਵਾਜ਼ ਬੰਦ ਕਰੋ|फ़ोन आ रहा है, आवाज़ बंद कर दो",
    );
    mean(
        "unmute",
        "आवाज़ चालू करो|sound वापस on करो|unmute करो, सुनाई नहीं दे रहा|சவுண்ட் ஆன் பண்ணு|mute off pannu, kekkala|সাউন্ড চালু করো",
    );
    mean(
        "volume 100 percent",
        "volume full करो|आवाज़ पूरी कर दो|volume full-ah vei|சவுண்ட் ஃபுல்லா வை|full volume pannu|ಸೌಂಡ್ ಫುಲ್ ಮಾಡು",
    );
    are_for_the_ai(
        "आवाज़|आवाज़ कम है|आवाज़ कम|कम करो|बढ़ाओ|आवाज़ कम मत करो|आवाज़ कम नहीं करना|फ्रिज की आवाज़ कम करो|नोट की आवाज़ बढ़ाओ|\
         आवाज़ दो|आवाज़ कम करके बताओ|आवाज़ और चमक कम करो|आवाज़ पूरी कम करो|आवाज़ बंद है|आवाज़ बंद क्यों है|दाम थोड़ा कम करो|\
         சவுண்ட் கம்மி|சவுண்ட் கம்மியா இருக்கு|சவுண்ட கம்மி பண்ணாத|சத்தம் போடாத|சத்தம் போடு|விலைய கொஞ்சம் கம்மி பண்ணு|\
         கொஞ்சம் கம்மி பண்ணு|satham pathala|சவுண்ட mute பண்ண வேண்டாம்|\
         సౌండ్ తగ్గించకు|ధర కొంచెం తగ్గించు|ಸೌಂಡ್ ಕಡಿಮೆ ಮಾಡಬೇಡ|ಬೆಲೆ ಕಡಿಮೆ ಮಾಡು|ശബ്ദം കുറയ്ക്കരുത്|আওয়াজ কমিও না|আওয়াজ কমাও না|\
         awaaz komao na|আওয়াজ কম করো না|দাম একটু কম করো|आवाज कमी करू नको|અવાજ ઓછો ન કરો|ਆਵਾਜ਼ ਘੱਟ ਨਾ ਕਰੋ|शब्द कम करो",
    );
}

#[test]
fn a_number_is_what_the_volume_goes_to() {
    mean(
        "volume 30 percent",
        "sound 30 percent ku podu|volume 30 करो|volume 30% पर रखो|आवाज़ ३० प्रतिशत कर दो|वॉल्यूम 30 तक कम करो|volume ko 30 percent par set karo|\
         சவுண்ட் 30 சதவீதம் வை|volume 30 vei|వాల్యూమ్ 30 పెట్టు|ವಾಲ್ಯೂಮ್ 30 ಇಡು|ভলিউম ৩০ করো|અવાજ 30 ટકા કરો|ਵਾਲਿਊਮ 30 ਕਰੋ",
    );
    mean(
        "brightness 70 %",
        "brightness 70% करो|ब्राइटनेस 70 पर रखो|பிரைட்னஸ் 70 வை|screen ki brightness 70 karo",
    );
    are_for_the_ai(
        "volume 30 percent कम करो|volume 30 बढ़ाओ|volume 130 करो|volume 30 मत करो|volume 30 से 50 करो|volume 20-30 करो|volume 2.5 करो|\
         30 करो|30 percent கம்மி பண்ணு|volume 30 percent கம்மி பண்ணு|page 30 करो|volume दो करो|वॉल्यूम 3 खोलो",
    );
}

#[test]
fn the_light_follows_the_words_of_every_language() {
    mean(
        "brighter",
        "brightness बढ़ाओ|ब्राइटनेस थोड़ी बढ़ा दो|स्क्रीन की रोशनी बढ़ाओ|பிரைட்னஸ கூட்டு|brightness konjam yethu|screen வெளிச்சம் ஜாஸ்தி பண்ணு|\
         బ్రైట్\u{200c}నెస్ పెంచు|ಬ್ರೈಟ್\u{200c}ನೆಸ್ ಜಾಸ್ತಿ ಮಾಡು|ബ്രൈറ്റ്നസ് കൂട്ടൂ|ব্রাইটনেস বাড়াও|ब्राइटनेस वाढवा|બ્રાઇટનેસ વધારો|ਬ੍ਰਾਈਟਨੈੱਸ ਵਧਾਓ",
    );
    mean(
        "darker",
        "brightness कम करो|ब्राइटनेस थोड़ी घटा दो|brightness kammi pannu|பிரைட்னஸ் கம்மி பண்ணு|బ్రైట్\u{200c}నెస్ తగ్గించు|\
         ಬ್ರೈಟ್\u{200c}ನೆಸ್ ಕಡಿಮೆ ಮಾಡು|ব্রাইটনেস কমাও|ब्राइटनेस कमी करा|brightness बहुत ज़्यादा है, कम करो",
    );
    mean(
        "brightness 100 percent",
        "பிரைட்னஸ் ஃபுல்லா வை|brightness full करो|ब्राइटनेस पूरी कर दो|brightness full pannu",
    );
    mean(
        "dark mode",
        "dark mode on karo|डार्क मोड चालू करो|dark mode podu",
    );
    mean(
        "light mode",
        "light mode पर जाओ|वापस light mode करो|light mode ku po|லைட் மோட் போடு|dark mode बंद करो|dark mode ah off pannunga",
    );
    are_for_the_ai(
        "रोशनी कम करो|लाइट बंद करो|லைட்ட போடு|லைட் ஆஃப் பண்ணு|light on karo|photo की brightness बढ़ाओ|brightness कम है|brightness मत बढ़ाओ|\
         dark mode क्या है|dark mode अच्छा है|அந்த லைட் மோட் எங்க|dark mode mat karo",
    );
}

#[test]
fn what_plays_follows_the_words_of_every_language() {
    mean(
        "next song",
        "अगला गाना चला दो|अगला गाना बजाओ|agla gaana chalao|next song लगा दो|அடுத்த பாடலை போடுங்க|அடுத்த பாட்ட போடுங்க|aduththa paattu podu|next song podu|\
         తర్వాతి పాట పెట్టు|next song pettu|ಮುಂದಿನ ಹಾಡು ಹಾಕು|mundina haadu haaku|അടുത്ത പാട്ട് വെക്കൂ|পরের গান চালাও|পরের গানটা দাও|\
         पुढचं गाणं लाव|પછીનું ગીત વગાડો|ਅਗਲਾ ਗਾਣਾ ਲਗਾਓ",
    );
    mean(
        "previous song",
        "पिछला गाना लगाओ|पिछले गाने पर जाओ|pichla gaana chalao na|முந்தின பாட்ட போடு|previous song podu|ಹಿಂದಿನ ಹಾಡು ಹಾಕು|আগের গান চালাও|मागचं गाणं लाव",
    );
    are(
        &plays(Playing::Stops),
        "गाना बंद करो|गाना रोको|music band karo yaar|roko gaana|பாட்டை நிறுத்து|பாட்டை நிறுத்துங்க|paatta niruthu|song stop pannu|video-va pause pannu|\
         పాట ఆపు|పాటను ఆపండి|ಹಾಡು ನಿಲ್ಲಿಸಿ|പാട്ട് നിർത്തൂ|gaan bondho koro|গানটা বন্ধ করো|গান থামাও|गाणं थांबवा|ગીત બંધ કરો|ਗਾਣਾ ਬੰਦ ਕਰੋ|வீடியோவ நிறுத்து",
    );
    are(
        &plays(Playing::GoesOn),
        "गाना जारी रखो|गाना चालू रखो|song continue karo|video resume பண்ணு|பாட்ட தொடர்ந்து போடு|పాట కొనసాగించు|ಹಾಡು ಮುಂದುವರಿಸು",
    );
    are_for_the_ai(
        "गाना चलाओ|गाना|गाना सुनाओ|गाना फिर से चलाओ|गाना बदलो|गाना बंद मत करो|गाना बंद है|अगला गाना मत लगाओ|अगला गाना कौन सा है|\
         video बंद करो|video तेज़ करो|पिछला गाना किसका था|अगली मीटिंग लगाओ|दरवाज़ा बंद करो|\
         பாட்டு பாடு|பாட்டு போடு|பாட்ட நிறுத்தாத|பாட்ட நிறுத்த வேண்டாம்|அடுத்த படம் போடு|அடுத்த வாரம் போடு|அம்மா பாட்டு போடு|\
         gaan bondho koro na|গান বন্ধ করো না|গান গাও|పాట పాడు|ಹಾಡು ಹಾಡು|song start",
    );
}

#[test]
fn a_page_follows_the_words_of_every_language() {
    mean(
        "scroll down",
        "नीचे स्क्रॉल करो|थोड़ा नीचे जाओ|page थोड़ा नीचे करो|thoda niche karo|konjam keezha scroll pannu|கொஞ்சம் கீழ போங்க|கீழே ஸ்க்ரோல் பண்ணு|scroll down pannu|\
         కొంచెం కిందకి వెళ్ళు|ಸ್ವಲ್ಪ ಕೆಳಗೆ ಹೋಗು|കുറച്ച് താഴേക്ക് പോകൂ|একটু নিচে যাও|जरा खाली जा|થોડું નીચે જાઓ|ਥੋੜ੍ਹਾ ਹੇਠਾਂ ਜਾਓ",
    );
    mean(
        "scroll up",
        "ऊपर स्क्रॉल करो|थोड़ा ऊपर जाओ|konjam mela po|கொஞ்சம் மேல போங்க|కొంచెం పైకి వెళ్ళు|ಸ್ವಲ್ಪ ಮೇಲೆ ಹೋಗು|একটু উপরে যাও|थोडं वर जा|થોડું ઉપર જાઓ",
    );
    mean(
        "go to the top",
        "सबसे ऊपर जाओ|page में सबसे ऊपर जाओ|sabse upar jao",
    );
    mean("go to the bottom", "सबसे नीचे जाओ|सबसे नीचे scroll करो");
    mean(
        "zoom in",
        "ज़ूम करो|थोड़ा zoom करो|page बड़ा करो|इस page को थोड़ा बड़ा करो|zoom in pannu|பக்கத்தை பெருசா காட்டு|page பெருசா பண்ணு|\
         text ரொம்ப சின்னதா இருக்கு, பெருசாக்கு|अक्षर बहुत छोटे हैं, थोड़ा बड़ा करो|text bahut chhota hai, bada karo|ಪೇಜ್ ಜೂಮ್ ಮಾಡು",
    );
    mean(
        "zoom out",
        "zoom out करो|page छोटा करो|zoom कम करो|zoom out pannu|பக்கத்த சின்னதா காட்டு",
    );
    mean(
        "normal size",
        "page normal करो|page वापस normal size में करो|zoom normal pannu|page normal-ah vei",
    );
    mean(
        "go back",
        "पीछे जाओ|वापस जाओ|peeche jao|பின்னாடி போ|back po|వెనక్కి వెళ్ళు|ಹಿಂದೆ ಹೋಗು",
    );
    // Its button is looked for first.
    mean(
        "previous page",
        "पिछले page पर जाओ|पिछले पेज पर जाओ|previous page pannu",
    );
    mean(
        "reload",
        "page refresh करो|पेज रीलोड करो|page-ah refresh pannu|reload karo",
    );
    mean(
        "print this",
        "இதை பிரிண்ட் பண்ணு|इसका print निकालो|इसको print करो|idha print pannu|ise print kar do|print edu",
    );
    are_for_the_ai(
        "zoom in na karo|page normal na करो|scroll down na karo|नीचे जाओ|ऊपर जाओ|नीचे करो|थोड़ा रुको और नीचे जाओ|दाम थोड़ा नीचे करो|थोड़ा नीचे वाला खोलो|page खाली करो|थोड़ा नीचे मत जाओ|\
         கீழ போ|கீழ என்ன இருக்கு|மேல இருக்கிறத எடு|photo zoom करो|इस पर zoom करो|अक्षर बड़ा करो|फोटो बड़ा करो|बड़ा करो|\
         எழுத்து சின்னதா இருக்கு|கொஞ்சம் பெருசாக்கு|page दो print करो|दो print निकालो|पिछले page पर क्या था|वापस आओ|\
         घर वापस जाओ|page normal है|print मत करो",
    );
}

#[test]
fn windows_and_tabs_follow_the_words_of_every_language() {
    mean(
        "minimize this window",
        "window minimize kar do yaar|विंडो मिनिमाइज़ करो|इसे minimize करो|window-va minimize pannu|విండో మినిమైజ్ చేయి|ವಿಂಡೋ ಮಿನಿಮೈಜ್ ಮಾಡು",
    );
    mean(
        "maximize this window",
        "window maximize करो|window-va maximize pannu",
    );
    mean(
        "full screen",
        "full screen karo|इस window को full screen करो",
    );
    are(
        &keys(Wanted::FullScreenVideo),
        "video ko full screen kar do bhai|video full screen kar dijiye|वीडियो को फ़ुल स्क्रीन करो|வீடியோவை பெருசா காட்டுங்க|வீடியோவை ஃபுல் ஸ்கிரீன்ல போடு|video full screen pannu|\
         వీడియో ఫుల్ స్క్రీన్ చేయి|ವಿಡಿಯೋ ಫುಲ್ ಸ್ಕ್ರೀನ್ ಮಾಡು|ভিডিও ফুল স্ক্রিন করো",
    );
    are(
        &keys(Wanted::CloseThis),
        "इसे close करो|இதை மூடு|இத க்ளோஸ் பண்ணு|close this pannu",
    );
    mean(
        "close this window",
        "window बंद करो|इस window को बंद करो|window close pannu|விண்டோவ மூடு",
    );
    mean(
        "close tab",
        "tab बंद करो|यह tab close करो|tab close pannu|டேப மூடு|ये page बंद करो",
    );
    mean(
        "new tab",
        "नया tab खोलो|एक नया टैब खोलो|புது tab open பண்ணு|new tab kholo|కొత్త ట్యాబ్ తెరువు",
    );
    mean(
        "reopen tab",
        "वो tab फिर से खोलो|बंद किया हुआ tab खोलो|அந்த tab மறுபடியும் திற|woh tab phir se kholo, galti se band ho gaya",
    );
    mean("next tab", "अगले tab पर जाओ|next tab pannu|அடுத்த டேப்க்கு போ");
    mean(
        "open the last screenshot",
        "கடைசியா எடுத்த screenshot-ஐ காட்டுங்க|கடைசியா எடுத்த screenshot-ஐ திற|आखिरी लिया हुआ screenshot दिखाओ",
    );
    are_for_the_ai(
        "इसे बंद करो|बंद करो यह सब|मूटो|சாமான மூடு|கதவ மூடு|video बड़ा करो|video में full screen कैसे करें|दूसरा video full screen करो|\
         tab बंद मत करो|3 tab बंद करो|सारे tab बंद करो|window छोटी करो|नया tab|वो tab खोलो|यह tab क्या है|आखिरी screenshot भेजो|\
         पिछला screenshot किसका है|window बंद है|tab बंद करके mail खोलो",
    );
}

/// Only the words. Whether there is a call is asked elsewhere.
#[test]
fn the_microphone_is_not_the_loudspeaker() {
    for words in [
        "mute करो",
        "मेरा mic बंद करो",
        "mic off pannunga",
        "மைக் ஆஃப் பண்ணு",
        "mute pannunga",
        "mic mute karo",
    ] {
        assert_eq!(turns_microphone(words), Some(false), "{words}");
    }
    for words in ["unmute करो", "mic on pannu", "मेरा mic चालू करो"] {
        assert_eq!(turns_microphone(words), Some(true), "{words}");
    }
    for words in [
        "आवाज़ बंद करो",
        "volume mute pannu",
        "mute मत करो",
        "mic",
        "mic का दाम",
        "mute",
        "उसका mic बंद करो",
    ] {
        assert_eq!(turns_microphone(words), None, "{words}");
    }
}

/// English that uses the same letters is not read as one of these languages.
#[test]
fn english_words_alone_are_none_of_them() {
    for words in [
        "close this",
        "song next",
        "video full show",
        "page small",
        "sound less",
        "is the window closed",
        "do print this",
        "go back to the top",
    ] {
        assert_eq!(read(words), None, "{words}");
    }
}

/// Only one of them could ever count.
#[test]
fn no_word_says_two_things() {
    let mut all = BTreeMap::<String, &str>::new();
    let small = [("at", AT), ("of", OF), ("", NOTHING)];
    let rows = rows().map(|(said, _, indian)| (*said, *indian));
    let mut twice = Vec::new();
    for (said, forms) in rows.chain(small) {
        for form in each(forms) {
            match all.insert(form.clone(), said) {
                Some(other) if other != said => twice.push(format!("{form}: {other}, {said}")),
                _ => {}
            }
        }
    }
    assert!(twice.is_empty(), "{twice:#?}");
}

/// Or a row could never count, and nobody would notice.
#[test]
fn every_word_of_an_order_is_in_the_lists() {
    let said: Vec<&str> = FORMS.values().map(|(said, _)| *said).collect();
    let orders = ORDERS.iter().flat_map(|(_, patterns)| *patterns);
    let numbers = WITH_NUMBER.iter().flat_map(|(_, patterns)| *patterns);
    let why = WHY.iter().flat_map(|(_, patterns)| *patterns);
    let of_reason = WITH_REASON.iter().flat_map(|(_, (_, patterns))| *patterns);
    for pattern in orders.chain(numbers).chain(why).chain(of_reason) {
        for word in pattern.split([' ', '|', '[', ']']) {
            let is_known = word.is_empty() || word == "#" || said.contains(&word);
            assert!(is_known, "{word} in {pattern}");
        }
    }
}

/// A verb that needs no "do" swallows it, so a pattern with both would never count.
#[test]
fn no_order_waits_for_a_do_that_is_gone() {
    for (_, patterns) in ORDERS {
        for pattern in *patterns {
            let parts: Vec<_> = pattern.split(' ').collect();
            for pair in parts.windows(2) {
                let all_verbs = pair[0].split('|').all(|it| VERBS.contains(&it));
                assert!(!(all_verbs && pair[1] == "do"), "{pattern}");
            }
        }
    }
}

#[test]
fn whoever_wants_to_see_something_says_so_at_the_end() {
    for text in [
        "Tom ka chat dikhao",
        "आखिरी चैट दिखाओ",
        "आखिरी चैट दिखा दो",
        "டாம் சாட்டை காட்டு",
        "Tom chat-a kaattu",
        "settings show karo",
    ] {
        assert!(super::shows(text), "{text}");
    }
    for text in [
        "dikhao",
        "Tom ka chat mat dikhao",
        "kya tum chat dikhao ge aur likho",
        "watch the show",
        "show the chat",
        "",
    ] {
        assert!(!super::shows(text), "{text}");
    }
}
