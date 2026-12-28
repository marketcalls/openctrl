//! The languages that can be recognized.

/// One language, or one way to write it.
#[derive(Debug, PartialEq, Eq)]
pub struct Language {
    /// For the settings file, and what the model is told.
    pub code: &'static str,
    pub name: &'static str,
    /// The maker of the model counts it among the best ones. The others work, with more mistakes.
    pub best: bool,
}

const fn best(code: &'static str, name: &'static str) -> Language {
    Language {
        code,
        name,
        best: true,
    }
}

const fn other(code: &'static str, name: &'static str) -> Language {
    Language {
        code,
        name,
        best: false,
    }
}

/// All languages, the best ones first. The codes are the ones that the model knows.
pub static LANGUAGES: [Language; 32] = [
    best("en-US", "English"),
    best("en-GB", "English (United Kingdom)"),
    best("ar-AR", "Arabic"),
    best("nl-NL", "Dutch"),
    best("fr-FR", "French"),
    best("fr-CA", "French (Canada)"),
    best("de-DE", "German"),
    best("hi-IN", "Hindi"),
    best("it-IT", "Italian"),
    best("ja-JP", "Japanese"),
    best("ko-KR", "Korean"),
    best("pt-BR", "Portuguese (Brazil)"),
    best("pt-PT", "Portuguese (Portugal)"),
    best("ru-RU", "Russian"),
    best("es-ES", "Spanish (Spain)"),
    best("es-US", "Spanish (Americas)"),
    best("tr-TR", "Turkish"),
    best("uk-UA", "Ukrainian"),
    best("vi-VN", "Vietnamese"),
    other("bg-BG", "Bulgarian"),
    other("zh-CN", "Chinese (Mandarin)"),
    other("hr-HR", "Croatian"),
    other("cs-CZ", "Czech"),
    other("da-DK", "Danish"),
    other("et-EE", "Estonian"),
    other("fi-FI", "Finnish"),
    other("hu-HU", "Hungarian"),
    other("nb-NO", "Norwegian"),
    other("pl-PL", "Polish"),
    other("ro-RO", "Romanian"),
    other("sk-SK", "Slovak"),
    other("sv-SE", "Swedish"),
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
    fn a_region_that_is_not_in_the_list_gets_the_nearest_one() {
        assert_eq!(read("en-IN"), Some("en-US"));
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
            "ta-IN",
            "te-IN",
            "bn_IN",
            "mr-IN",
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
