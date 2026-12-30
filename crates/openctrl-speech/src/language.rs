//! The languages that can be recognized.

/// One language, or one way to speak or write it.
#[derive(Debug, PartialEq, Eq)]
pub struct Language {
    /// For the settings file, and what the engines are told.
    pub code: &'static str,
    pub name: &'static str,
}

const fn language(code: &'static str, name: &'static str) -> Language {
    Language { code, name }
}

/// All that some model knows: English, the languages of India, and the others by name.
pub static LANGUAGES: [Language; 70] = [
    language("en-US", "English"),
    language("en-IN", "English (India)"),
    language("en-GB", "English (United Kingdom)"),
    language("hi-IN", "Hindi"),
    language("as-IN", "Assamese"),
    language("bn-IN", "Bengali"),
    language("gu-IN", "Gujarati"),
    language("kn-IN", "Kannada"),
    language("ml-IN", "Malayalam"),
    language("mr-IN", "Marathi"),
    language("or-IN", "Odia"),
    language("pa-IN", "Punjabi"),
    language("ta-IN", "Tamil"),
    language("te-IN", "Telugu"),
    language("ur-IN", "Urdu"),
    language("af-ZA", "Afrikaans"),
    language("sq-AL", "Albanian"),
    language("am-ET", "Amharic"),
    language("ar-AR", "Arabic"),
    language("hy-AM", "Armenian"),
    language("be-BY", "Belarusian"),
    language("bs-BA", "Bosnian"),
    language("bg-BG", "Bulgarian"),
    language("my-MM", "Burmese"),
    language("yue-HK", "Cantonese"),
    language("zh-CN", "Chinese (Mandarin)"),
    language("hr-HR", "Croatian"),
    language("cs-CZ", "Czech"),
    language("da-DK", "Danish"),
    language("nl-NL", "Dutch"),
    language("et-EE", "Estonian"),
    language("fi-FI", "Finnish"),
    language("fr-FR", "French"),
    language("fr-CA", "French (Canada)"),
    language("ka-GE", "Georgian"),
    language("de-DE", "German"),
    language("el-GR", "Greek"),
    language("he-IL", "Hebrew"),
    language("hu-HU", "Hungarian"),
    language("is-IS", "Icelandic"),
    language("id-ID", "Indonesian"),
    language("it-IT", "Italian"),
    language("ja-JP", "Japanese"),
    language("kk-KZ", "Kazakh"),
    language("km-KH", "Khmer"),
    language("ko-KR", "Korean"),
    language("ky-KG", "Kyrgyz"),
    language("lv-LV", "Latvian"),
    language("lt-LT", "Lithuanian"),
    language("mk-MK", "Macedonian"),
    language("ms-MY", "Malay"),
    language("mn-MN", "Mongolian"),
    language("nb-NO", "Norwegian"),
    language("fa-IR", "Persian"),
    language("pl-PL", "Polish"),
    language("pt-BR", "Portuguese (Brazil)"),
    language("pt-PT", "Portuguese (Portugal)"),
    language("ro-RO", "Romanian"),
    language("ru-RU", "Russian"),
    language("sr-RS", "Serbian"),
    language("si-LK", "Sinhala"),
    language("sk-SK", "Slovak"),
    language("sl-SI", "Slovenian"),
    language("es-ES", "Spanish (Spain)"),
    language("es-US", "Spanish (Americas)"),
    language("sv-SE", "Swedish"),
    language("tr-TR", "Turkish"),
    language("tk-TM", "Turkmen"),
    language("uk-UA", "Ukrainian"),
    language("vi-VN", "Vietnamese"),
];

impl Language {
    /// Reads what a system or a settings file says, such as "hi_IN.UTF-8" or "de-AT". Nothing if it cannot be recognized.
    pub fn read(text: &str) -> Option<&'static Language> {
        let text = text.to_lowercase();
        let mut parts = text.split(['.', '@']).next()?.split(['-', '_']);
        let base = match parts.next()? {
            "no" | "nn" => "nb",
            base => base,
        };
        let parts: Vec<&str> = parts.collect();
        if base == "zh"
            && ["hant", "tw", "hk", "mo"]
                .iter()
                .any(|other| parts.contains(other))
        {
            return None;
        }
        let near: Vec<&Language> = LANGUAGES
            .iter()
            .filter(|language| language.parts().0 == base)
            .collect();
        let same = near.iter().find(|language| {
            let region = language.parts().1.to_lowercase();
            parts.contains(&region.as_str())
        });
        // Without a region it is the first one. With a region that is not in the list, some are nearer than that.
        let nearest = match base {
            "es" | "pt" if !parts.is_empty() => near.last(),
            _ => near.first(),
        };
        same.or(nearest).copied()
    }

    fn parts(&self) -> (&'static str, &'static str) {
        self.code.split_once('-').unwrap_or((self.code, ""))
    }

    pub fn english() -> &'static Language {
        Language::read("en").expect("it is in the list")
    }

    pub fn is_english(&self) -> bool {
        self.code.starts_with("en-")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Option<&'static str> {
        Language::read(text).map(|language| language.code)
    }

    #[test]
    fn a_language_of_the_list_is_read_as_itself() {
        for language in &LANGUAGES {
            assert_eq!(read(language.code), Some(language.code));
        }
    }

    #[test]
    fn the_way_a_system_writes_a_language_is_understood() {
        assert_eq!(read("hi_IN.UTF-8"), Some("hi-IN"));
        assert_eq!(read("EN-gb"), Some("en-GB"));
        assert_eq!(read("zh-Hans-CN"), Some("zh-CN"));
        assert_eq!(read("de"), Some("de-DE"));
        assert_eq!(read("no"), Some("nb-NO"));
        assert_eq!(read("nn-NO"), Some("nb-NO"));
    }

    #[test]
    fn whoever_lives_in_india_finds_english_and_their_own_language() {
        for code in [
            "en-IN", "hi-IN", "mr-IN", "ur-IN", "ta-IN", "te-IN", "kn-IN", "ml-IN", "bn-IN",
            "gu-IN", "pa-IN", "or-IN", "as-IN",
        ] {
            assert_eq!(read(code), Some(code));
        }
        // Tamil is also spoken in Sri Lanka, and Bengali in Bangladesh.
        assert_eq!(read("ta-LK"), Some("ta-IN"));
        assert_eq!(read("bn_BD.UTF-8"), Some("bn-IN"));
    }

    #[test]
    fn a_region_that_is_not_in_the_list_gets_the_nearest_one() {
        assert_eq!(read("en-AU"), Some("en-US"));
        assert_eq!(read("de-AT"), Some("de-DE"));
        assert_eq!(read("fr-CH"), Some("fr-FR"));
        assert_eq!(read("es-MX"), Some("es-US"));
        assert_eq!(read("es-419"), Some("es-US"));
        assert_eq!(read("pt-AO"), Some("pt-PT"));
    }

    #[test]
    fn a_language_that_no_model_knows_is_not_replaced_by_another_one() {
        // The last three write Chinese in another script, or speak another Chinese language.
        for text in [
            "sa-IN",
            "ne_NP",
            "th-TH",
            "cy-GB",
            "C",
            "",
            "-",
            "x",
            "english",
            "zh-TW",
            "zh-Hant-SG",
            "zh-HK",
        ] {
            assert_eq!(read(text), None, "{text:?}");
        }
    }
}
