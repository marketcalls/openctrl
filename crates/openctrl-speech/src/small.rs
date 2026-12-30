//! The small models. Each knows a few languages and is about 35 MB to load. The first one comes with the app.

use crate::model::{Kind, Model, Package, Packed};

/// The state of the library's repository that the models and our copy in `third-party/tinyasr` are from.
const MODELS: &str = "https://raw.githubusercontent.com/dkaraush/tinyasr/c2e03f26442ab2e4b9e14c3919a85eede2f86d84/models";

/// The licenses, and who made what, for everybody who gets one of the files.
const LICENSE: (&str, &str) = (
    "LICENSE",
    include_str!("../../../packaging/licenses/more/tinyasr.txt"),
);

/// What comes out is 37 to 48 MB. A little more than the largest one.
const UNPACKED: u64 = 50_000_000;

/// Tells speech from silence and noise. Every small model needs it, so it comes with the app, too.
pub static DETECTOR: Package = Package {
    from: MODELS,
    archive: "silero_vad.onnx.gz",
    size: 1_936_861,
    sha256: "4f4fd094f7d05a852d037c5c190c91fd2c0b87047f4f788da63ad7322e7fbc13",
    packed: Packed::Alone,
    files: &["silero_vad.onnx"],
    unpacked: 2_300_000,
    texts: &[LICENSE],
};

/// Of the two files that come with the app: the first model below and the detector.
pub const UNPACKED_SHA256: [&str; 2] = [
    "93d31b5893148bc52012611ad0075fd84d1b51eee5b32bac8fca39fa1c8afdf3",
    "f6f4407b41e05e277e7f5cfd9b9ae957b1dfe763c6076a934734c0b448e09b31",
];

const fn small(
    id: &'static str,
    archive: &'static str,
    size: u64,
    sha256: &'static str,
    files: &'static [&'static str],
    languages: &'static [&'static str],
) -> Model {
    Model {
        id,
        name: "TinyASR",
        license: "From its authors, under the Apache License 2.0. Trained mostly on YODAS v3 (CC BY 3.0). With Silero VAD, under \
                  the MIT License",
        kind: Kind::Small,
        package: Package {
            from: MODELS,
            archive,
            size,
            sha256,
            packed: Packed::Alone,
            files,
            unpacked: UNPACKED,
            texts: &[LICENSE],
        },
        languages,
    }
}

/// The first one that knows a language is the best for it.
pub static SMALL: [Model; 28] = [
    small(
        "small-en-es-it-pt",
        "en-es-it-pt.tzf.gz",
        32_201_841,
        "7f2dcfcf16abd076769291aff538afa48ae08697c1ec69b90c7b9896f28b2e20",
        &["en-es-it-pt.tzf"],
        &[
            "en-US", "en-IN", "en-GB", "es-ES", "es-US", "it-IT", "pt-BR", "pt-PT",
        ],
    ),
    small(
        "small-hi-mr-ur",
        "hi-mr-ur.tzf.gz",
        31_845_599,
        "5f537351717b1770462a9d5b5c073e02a8f861b7610afcf517f7b7127cff3840",
        &["hi-mr-ur.tzf"],
        &["hi-IN", "mr-IN", "ur-IN"],
    ),
    small(
        "small-ta-te-kn-ml",
        "ta-te-kn-ml.tzf.gz",
        38_749_394,
        "650a602c38c3472f0edc7aed79419fa059dc1b8887dc2e49e2333503add04853",
        &["ta-te-kn-ml.tzf"],
        &["ta-IN", "te-IN", "kn-IN", "ml-IN"],
    ),
    small(
        "small-bn",
        "bn.tzf.gz",
        35_834_382,
        "acf676cdf33b97072f83224a5af7af105f1a4d86d7e448b6a4afc5d387cba791",
        &["bn.tzf"],
        &["bn-IN"],
    ),
    small(
        "small-gu-bn-pa-si-or-as",
        "gu-bn-pa-si-or-as.tzf.gz",
        38_290_793,
        "5199fb8981ed019731d7baa1b078043607814b9c10ee76f0ef741a4583d9c83d",
        &["gu-bn-pa-si-or-as.tzf"],
        &["gu-IN", "bn-IN", "pa-IN", "si-LK", "or-IN", "as-IN"],
    ),
    small(
        "small-en-ru-uk",
        "en-ru-uk.tzf.gz",
        33_400_935,
        "5215d4e6c90b9c119f1267862d83833ba5b6ea9c28c5df4ebefe4265e26f2f53",
        &["en-ru-uk.tzf"],
        &["ru-RU", "uk-UA", "en-US", "en-IN", "en-GB"],
    ),
    small(
        "small-fr-de",
        "fr-de.tzf.gz",
        32_274_593,
        "bad824503ae2250abab9004e36e863746e540209e01200a2294314e185a6b226",
        &["fr-de.tzf"],
        &["fr-FR", "fr-CA", "de-DE"],
    ),
    small(
        "small-ar",
        "ar.tzf.gz",
        31_288_207,
        "5fe1ead077de58c3ad899b9ca8f25bf64797872ca8f8a380d41a8ed927e8cbb4",
        &["ar.tzf"],
        &["ar-AR"],
    ),
    small(
        "small-nl-sv-no-da-is-af",
        "nl-sv-no-da-is-af.tzf.gz",
        38_278_216,
        "f3953e13b986071c11fc333ae6d9ca973fc0a67e9364fb5203e4ac7082e8d234",
        &["nl-sv-no-da-is-af.tzf"],
        &["nl-NL", "sv-SE", "nb-NO", "da-DK", "is-IS", "af-ZA"],
    ),
    small(
        "small-ja",
        "ja.tzf.gz",
        38_764_152,
        "a45ae9ceefd835f445129186d305162ee40a2c7603b2c8bd762e4a51cbb303d7",
        &["ja.tzf"],
        &["ja-JP"],
    ),
    small(
        "small-ko",
        "ko.tzf.gz",
        37_771_646,
        "90628502ceb88b0d06f7d47a0d01f2a2c5be7ff5df940050c8a58837396a24f0",
        &["ko.tzf"],
        &["ko-KR"],
    ),
    small(
        "small-yue",
        "yue.tzf.gz",
        39_728_127,
        "8e7cce5aed5c546930259bb7f0eb5073b72194c2a403775b5b30e00c32fec29e",
        &["yue.tzf"],
        &["yue-HK"],
    ),
    small(
        "small-id-ms",
        "id-ms.tzf.gz",
        31_307_751,
        "6182c427226c7ac59e92690fb86cde8414eba8ecb41af1d048bfb19d0e552756",
        &["id-ms.tzf"],
        &["id-ID", "ms-MY"],
    ),
    small(
        "small-hu-fi-et",
        "hu-fi-et.tzf.gz",
        37_774_766,
        "1a9748a89206e1dd0d34111d36e9c26e6ce81118da9258287601adcaaebca353",
        &["hu-fi-et.tzf"],
        &["hu-HU", "fi-FI", "et-EE"],
    ),
    small(
        "small-ro-sq",
        "ro-sq.tzf.gz",
        36_809_390,
        "3ded1e7a2330cf38ebabbf1521d90f91ab6f3c32fbf01be009910fc190546d91",
        &["ro-sq.tzf"],
        &["ro-RO", "sq-AL"],
    ),
    small(
        "small-bg-sr-hr-bs-sl-mk",
        "bg-sr-hr-bs-sl-mk.tzf.gz",
        36_792_926,
        "633afa5ce0d5f8395bf340c40d74135e8c688e9039d7a29b2f3793ceb1fe55a9",
        &["bg-sr-hr-bs-sl-mk.tzf"],
        &["bg-BG", "sr-RS", "hr-HR", "bs-BA", "sl-SI", "mk-MK"],
    ),
    small(
        "small-lt-lv",
        "lt-lv.tzf.gz",
        36_807_639,
        "908d833e27a77289c20ff114b9567e45836d33eb7b79af037df649906b7d6991",
        &["lt-lv.tzf"],
        &["lt-LT", "lv-LV"],
    ),
    small(
        "small-el",
        "el.tzf.gz",
        35_845_004,
        "d3f8672c1908d2bcc34c92ee33b32ea89deea0c0e94559b923d5b4a7f3cc2361",
        &["el.tzf"],
        &["el-GR"],
    ),
    small(
        "small-he",
        "he.tzf.gz",
        37_799_563,
        "dcda824d137c690816796803af6dfccaab82beb3a1d9387e446803b12aa2d365",
        &["he.tzf"],
        &["he-IL"],
    ),
    small(
        "small-fa",
        "fa.tzf.gz",
        35_815_700,
        "aaec798b1752cac92070a21f76ade1eb5773d118990345006f92891978a81514",
        &["fa.tzf"],
        &["fa-IR"],
    ),
    small(
        "small-am",
        "am.tzf.gz",
        36_730_123,
        "51a75b6df8bdc1b1d220015c5a9849499dfe63b8e1c59b7e9d4fa5777f6bb827",
        &["am.tzf"],
        &["am-ET"],
    ),
    small(
        "small-be",
        "be.tzf.gz",
        36_771_925,
        "550c75a2e67f7d9a8f9a294a30d174ea3d4e6823035ce7905581f034c406f744",
        &["be.tzf"],
        &["be-BY"],
    ),
    small(
        "small-ka-hy",
        "ka-hy.tzf.gz",
        36_813_389,
        "28977ea8f4dae34968e1bc8f717dc8c34773fdbad97e5991c4fa369e22e5d73b",
        &["ka-hy.tzf"],
        &["ka-GE", "hy-AM"],
    ),
    small(
        "small-kk-ky",
        "kk-ky.tzf.gz",
        37_766_871,
        "8cebf29c2f128fbbeed46a93681f47303dc80d0418a723671ba56fe2c2da1f06",
        &["kk-ky.tzf"],
        &["kk-KZ", "ky-KG"],
    ),
    small(
        "small-en-km",
        "en-km.tzf.gz",
        30_127_841,
        "3c967ecf85208ef859f8610084df306b844f01a82f072aeda1413f960774d590",
        &["en-km.tzf"],
        &["km-KH", "en-US", "en-IN", "en-GB"],
    ),
    small(
        "small-mn",
        "mn.tzf.gz",
        36_715_471,
        "4ad0c074a4996f2e7de27a96504b5967fb53dc218b1c701c7c7b34d87f50f295",
        &["mn.tzf"],
        &["mn-MN"],
    ),
    small(
        "small-my",
        "my.tzf.gz",
        35_838_550,
        "d0deec7b8c745e5f66424c3b98e745d300b0c5f881372a040216dfcbdffda7ce",
        &["my.tzf"],
        &["my-MM"],
    ),
    small(
        "small-tk",
        "tk.tzf.gz",
        36_778_359,
        "17c8a03f92f6a80f3d20536fea81b685b8fe801f7b2226c767cf0f27fb27c967",
        &["tk.tzf"],
        &["tk-TM"],
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    /// A model of another state may need another library, and the notices name the state, too.
    #[test]
    fn the_library_the_models_and_the_notices_are_from_the_same_state() {
        let commit = MODELS.rsplit('/').nth(1).unwrap();
        assert_eq!(commit.len(), 40);
        let readme = include_str!("../../../third-party/tinyasr/README.md");
        assert!(readme.contains(&format!("commit `{commit}`")));
        assert!(LICENSE.1.contains(&format!("the state {commit},")));
    }

    /// The published 0.1.0 is under another license, which openctrl cannot use.
    #[test]
    fn the_library_is_the_one_under_the_apache_license() {
        let about = include_str!("../../../third-party/tinyasr/Cargo.toml");
        assert!(about.contains("license = \"Apache-2.0\""));
        let lock = include_str!("../../../Cargo.lock").replace('\r', "");
        let ours = lock
            .split("\n\n")
            .filter(|it| it.contains("name = \"tinyasr\""));
        let ours: Vec<_> = ours.collect();
        assert_eq!(ours.len(), 1);
        assert!(
            !ours[0].contains("source ="),
            "it is not from the package store"
        );
    }

    #[test]
    fn every_archive_is_a_single_file_of_the_same_name() {
        for package in SMALL.iter().map(|model| &model.package).chain([&DETECTOR]) {
            assert!(matches!(package.packed, Packed::Alone));
            assert_eq!(
                [package.archive.strip_suffix(".gz").unwrap()],
                package.files
            );
        }
    }
}
