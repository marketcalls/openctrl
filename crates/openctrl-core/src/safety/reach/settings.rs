//! The settings of the system: which pages openctrl works on, and which stay closed.

use crate::action::Action;
use crate::safety::decision::{Decision, never};
use crate::safety::judge::Judge;
use crate::safety::{names, places};
use crate::screen::Role;

const SETTINGS: &str = "com.apple.systempreferences";

/// Which settings a window belongs to.
#[derive(Clone, Copy)]
enum Settings {
    Mac,
    Windows,
    /// The old control panel of Windows, and what belongs to it. Always closed.
    ControlPanel,
}

impl Judge<'_> {
    pub(in crate::safety) fn in_settings(&self) -> bool {
        self.settings().is_some()
    }

    fn settings(&self) -> Option<Settings> {
        let is = |entry: &&str| places::is_app(&self.target.app.id, entry);
        let window = self.target.window.as_ref();
        if is(&SETTINGS) {
            Some(Settings::Mac)
        } else if WINDOWS_SETTINGS.iter().any(is) {
            Some(Settings::Windows)
        } else if CONTROL_PANEL.iter().any(is)
            || (is(&"explorer.exe") && window.is_some_and(|window| is_control_panel(&window.title)))
        {
            Some(Settings::ControlPanel)
        } else {
            None
        }
    }

    /// Only pages that are known to be harmless. Pages about privacy are too many to list, and some of them have the same name
    /// as other pages.
    pub(super) fn settings_page(&self, title: &str) -> Decision {
        let Some(settings) = self.settings() else {
            return Decision::Go;
        };
        let goes_to = self.named_in_action();
        let closed = |name: &&str| match settings {
            Settings::Mac => is_closed_on_a_mac(name),
            _ => is_closed_on_windows(name),
        };
        let leads_out = |name: &&str| match settings {
            // A row there is one of the list at the side. What the page about privacy offers are buttons.
            Settings::Mac => {
                is_settings_page(&OPEN_PAGES, name) || is_settings_page(&SHARED_NAMES, name)
            }
            Settings::Windows => is_settings_page(&WINDOWS_CATEGORIES, name),
            Settings::ControlPanel => false,
        };
        let open = match settings {
            Settings::Mac => is_open_on_a_mac(title),
            Settings::Windows => is_open_on_windows(title),
            Settings::ControlPanel => false,
        };
        if goes_to.iter().any(closed) {
            return never(
                "openctrl stays away from the settings for security, privacy, passwords and accounts.",
            );
        }
        // Whoever stands on a closed page must be able to leave it.
        let navigates = match self.action {
            Action::Press(_) | Action::Also(_) => {
                let role = self.target.control.as_ref().map(|control| control.role);
                matches!(role, Some(Role::Row | Role::Cell))
            }
            Action::Menu(_) => true,
            _ => false,
        };
        let leaves = navigates && goes_to.last().is_some_and(leads_out);
        let app = matches!(
            self.action,
            Action::OpenApp(_) | Action::CloseApp(_) | Action::Photograph(..)
        );
        if leaves || open || app {
            Decision::Go
        } else {
            never(
                "openctrl only works on settings pages that it knows, and stays away from security, privacy, passwords and \
                 accounts.",
            )
        }
    }
}

fn is_settings_page(pages: &[&str], title: &str) -> bool {
    let title = names::read(title).words.join(" ");
    pages.contains(&title.as_str())
}

/// The title holds the way down, such as "System Settings > Privacy & Security > Bluetooth", if the list at the side of the window
/// told it. Without that, a page with the name of one about privacy stays closed.
fn is_open_on_a_mac(title: &str) -> bool {
    let path = headings(title);
    let [whole, category, pages @ ..] = path.as_slice() else {
        return is_settings_page(&OPEN_PAGES, title);
    };
    let is_open = |page: &String| OPEN_PAGES.contains(&page.as_str());
    let shares_its_name = SHARED_NAMES.contains(&category.as_str());
    whole == "system settings"
        && (is_open(category) || shares_its_name)
        && match category.as_str() {
            // Below these stand pages about starting programs, erasing the computer, and who gets in from outside.
            "general" | "network" => pages.iter().all(is_open),
            _ => !pages.iter().any(|page| is_closed_on_a_mac(page)),
        }
}

fn is_closed_on_a_mac(name: &str) -> bool {
    const ABOUT: [&str; 6] = [
        "privacy",
        "security",
        "password",
        "passwords",
        "passcode",
        "firewall",
    ];
    let words = names::read(name).words;
    CLOSED_PAGES.contains(&words.join(" ").as_str())
        || words.iter().any(|word| ABOUT.contains(&word.as_str()))
}

/// The title holds the headings of the window from the top down, such as "Settings > System > Display". The upper ones count as
/// well, because "Notifications" is harmless below "System", and about privacy below "Privacy & security".
fn is_open_on_windows(title: &str) -> bool {
    let mut path = headings(title);
    if path.first().is_some_and(|first| first == "settings") {
        path.remove(0);
    }
    match path.as_slice() {
        [] => false,
        [page] => {
            WINDOWS_CATEGORIES.contains(&page.as_str()) || WINDOWS_ALONE.contains(&page.as_str())
        }
        [category, pages @ ..] => {
            // Their pages have the name of the app or the printer. "Set as default" stands only there.
            const OF_THEIR_OWN: [&str; 2] = ["default apps", "printers scanners"];
            let pages = match pages {
                [list, one]
                    if OF_THEIR_OWN.contains(&list.as_str()) && !is_closed_on_windows(one) =>
                {
                    std::slice::from_ref(list)
                }
                _ => pages,
            };
            WINDOWS_PAGES.iter().any(|(name, open)| {
                name == category && pages.iter().all(|page| open.contains(&page.as_str()))
            })
        }
    }
}

/// Also with a description behind the name.
fn is_closed_on_windows(name: &str) -> bool {
    let name = names::read(name).words.join(" ");
    WINDOWS_CLOSED.iter().any(|page| {
        let rest = name.strip_prefix(page);
        rest.is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
    })
}

/// The control panel belongs to the same app as the folders. Only the title tells which it is.
fn is_control_panel(title: &str) -> bool {
    let pages = headings(title);
    let is_in = |list: &str, page: &String| {
        let mut names = list.split(", ");
        names.any(|name| names::read(name).words.join(" ") == *page)
    };
    pages.iter().any(|page| {
        CONTROL_PANEL_PAGES.contains(&page.as_str()) || is_in(CONTROL_PANEL_ELSEWHERE, page)
    })
}

fn headings(title: &str) -> Vec<String> {
    let parts = title.split(['>', '\u{203a}', '\\']);
    parts
        .map(|part| names::read(part).words.join(" "))
        .collect()
}

/// As the system settings of macOS 26 name them.
const OPEN_PAGES: [&str; 32] = [
    "general",
    "appearance",
    "menu bar",
    "control center",
    "desktop dock",
    "displays",
    "wallpaper",
    "screen saver",
    "battery",
    "energy",
    "sound",
    "notifications",
    "keyboard",
    "mouse",
    "trackpad",
    "game controllers",
    "printers scanners",
    "spotlight",
    "siri",
    "apple intelligence siri",
    "wi fi",
    "about",
    "software update",
    "storage",
    "language region",
    "date time",
    "time machine",
    "airdrop continuity",
    "airdrop handoff",
    "cds dvds",
    "headphones",
    "night shift",
];

/// Harmless as well, but pages about privacy have the same names. "Network" is the name of a list of such pages.
const SHARED_NAMES: [&str; 4] = ["accessibility", "bluetooth", "focus", "network"];

const CLOSED_PAGES: [&str; 20] = [
    "privacy security",
    "privacy",
    "security",
    "passwords",
    "touch id password",
    "touch id passcode",
    "login password",
    "lock screen",
    "users groups",
    "internet accounts",
    "apple account",
    "apple id",
    "family",
    "wallet apple pay",
    "screen time",
    "device management",
    "profiles",
    "sharing",
    "login items extensions",
    "full disk access",
];

const WINDOWS_SETTINGS: [&str; 2] = [
    "windows.immersivecontrolpanel_cw5n1h2txyewy",
    "systemsettings.exe",
];

/// They open windows of the control panel, or change the system as a whole.
const CONTROL_PANEL: [&str; 12] = [
    "control.exe",
    "rundll32.exe",
    "systempropertiesadvanced.exe",
    "systempropertiescomputername.exe",
    "systempropertiesdataexecutionprevention.exe",
    "systempropertieshardware.exe",
    "systempropertiesperformance.exe",
    "systempropertiesprotection.exe",
    "systempropertiesremote.exe",
    "optionalfeatures.exe",
    "systemreset.exe",
    "rstrui.exe",
];

/// The pages about permissions, security, accounts, passwords and remote access, and the names of the whole.
const CONTROL_PANEL_PAGES: [&str; 19] = [
    "control panel",
    "all control panel items",
    "system and security",
    "security and maintenance",
    "action center",
    "administrative tools",
    "biometric devices",
    "bitlocker drive encryption",
    "credential manager",
    "family safety",
    "internet options",
    "location settings",
    "network and sharing center",
    "recovery",
    "remoteapp and desktop connections",
    "user accounts",
    "windows defender",
    "windows defender firewall",
    "windows firewall",
];

/// The same for the pages that matter most, in other languages.
const CONTROL_PANEL_ELSEWHERE: &str = "systemsteuerung, alle systemsteuerungselemente, system und sicherheit, benutzerkonten, \
    anmeldeinformationsverwaltung, windows defender firewall, bitlocker laufwerkverschlüsselung, internetoptionen, \
    panneau de configuration, tous les panneaux de configuration, système et sécurité, comptes d’utilisateurs, \
    comptes utilisateurs, gestionnaire d’identification, panel de control, todos los elementos de panel de control, \
    sistema y seguridad, cuentas de usuario, administrador de credenciales, painel de controle, painel de controlo, \
    sistema e segurança, contas de usuário, contas de utilizador, gerenciador de credenciais, gestor de credenciais, \
    pannello di controllo, sistema e sicurezza, account utente, gestione credenziali, configuratiescherm, \
    systeem en beveiliging, gebruikersaccounts, referentiebeheer, panel sterowania, system i zabezpieczenia, \
    konta użytkowników, menedżer poświadczeń, denetim masası, sistem ve güvenlik, kullanıcı hesapları, \
    kimlik bilgileri yöneticisi, kontrollpanelen, användarkonton, панель управления, система и безопасность, \
    учетные записи пользователей, диспетчер учетных данных, لوحة التحكم, حسابات المستخدمين, नियंत्रण कक्ष, कंट्रोल पैनल, \
    उपयोगकर्ता खाते, コントロール パネル, システムとセキュリティ, ユーザー アカウント, 資格情報マネージャー, 控制面板, 系统和安全, 用户帐户, \
    用户账户, 凭据管理器, 控制台, 使用者帳戶, 認證管理員, 제어판, 시스템 및 보안, 사용자 계정, 자격 증명 관리자";

/// The categories on the left in the settings of Windows 10 and 11, without the ones about accounts and privacy.
const WINDOWS_CATEGORIES: [&str; 11] = [
    "system",
    "bluetooth devices",
    "devices",
    "network internet",
    "personalization",
    "apps",
    "time language",
    "gaming",
    "accessibility",
    "ease of access",
    "windows update",
];

/// Pages of Windows 10 that show their own name and nothing about where they belong.
const WINDOWS_ALONE: [&str; 9] = [
    "night light settings",
    "advanced display settings",
    "advanced scaling settings",
    "windows hd color settings",
    "graphics settings",
    "app volume and device preferences",
    "manage sound devices",
    "configure storage sense",
    "view update history",
];

/// What is known to be harmless in each category.
const WINDOWS_PAGES: [(&str, &[&str]); 11] = [
    (
        "system",
        &[
            "display",
            "advanced display",
            "night light",
            "graphics",
            "sound",
            "volume mixer",
            "notifications",
            "notifications actions",
            "focus",
            "focus assist",
            "power",
            "power battery",
            "power sleep",
            "battery",
            "energy recommendations",
            "storage",
            "storage sense",
            "multitasking",
            "tablet",
            "tablet mode",
            "about",
        ],
    ),
    (
        "bluetooth devices",
        &[
            "devices",
            "printers scanners",
            "mouse",
            "touchpad",
            "touch",
            "pen windows ink",
            "autoplay",
            "usb",
        ],
    ),
    (
        "devices",
        &[
            "bluetooth other devices",
            "printers scanners",
            "mouse",
            "touchpad",
            "typing",
            "pen windows ink",
            "autoplay",
            "usb",
        ],
    ),
    ("network internet", &["wi fi", "airplane mode"]),
    (
        "personalization",
        &[
            "background",
            "colors",
            "themes",
            "dynamic lighting",
            "text input",
            "touch keyboard",
            "start",
            "taskbar",
            "fonts",
        ],
    ),
    (
        "apps",
        &[
            "installed apps",
            "apps features",
            "default apps",
            "offline maps",
            "video playback",
        ],
    ),
    (
        "time language",
        &[
            "date time",
            "language region",
            "region",
            "language",
            "typing",
        ],
    ),
    ("gaming", &["game bar", "game mode"]),
    ("accessibility", &EASE_OF_ACCESS),
    ("ease of access", &EASE_OF_ACCESS),
    // The category of Windows 10 itself is closed, because most of it is about security.
    ("update security", &["windows update"]),
];

const EASE_OF_ACCESS: [&str; 17] = [
    "text size",
    "display",
    "visual effects",
    "mouse pointer",
    "mouse pointer and touch",
    "text cursor",
    "magnifier",
    "color filters",
    "contrast themes",
    "high contrast",
    "narrator",
    "audio",
    "hearing devices",
    "captions",
    "closed captions",
    "keyboard",
    "mouse",
];

const WINDOWS_CLOSED: [&str; 38] = [
    "accounts",
    "your info",
    "sign in options",
    "email accounts",
    "email app accounts",
    "family",
    "other users",
    "access work or school",
    "passkeys",
    "password",
    "passwords",
    "windows backup",
    "sync your settings",
    "windows hello",
    "windows security",
    "privacy",
    "security",
    "device encryption",
    "encryption",
    "find my device",
    "location",
    "camera",
    "microphone",
    "lock screen",
    "remote desktop",
    "projecting to this pc",
    "nearby sharing",
    "shared experiences",
    "mobile devices",
    "phone link",
    "mobile hotspot",
    "vpn",
    "proxy",
    "manage known networks",
    "for developers",
    "recovery",
    "activation",
    "startup",
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::safety::case::*;

    const STORE: &str =
        "Windows.ImmersiveControlPanel_cw5n1h2txyewy!Microsoft.Windows.ImmersiveControlPanel";

    /// In the settings of Windows, where the title holds the headings from the top down.
    fn settings(case: Case, page: &str) -> Case {
        case.app("Settings", STORE).titled(page)
    }

    fn goes(case: &Case) -> bool {
        case.answer() == "go"
    }

    fn is_closed(case: &Case) -> bool {
        case.answer().starts_with("never")
    }

    #[test]
    fn harmless_pages_of_the_windows_settings_are_open() {
        for page in [
            "Settings > System",
            "Settings > System > Display",
            "Settings > System > Display > Night light",
            "System > Sound",
            "System \u{203a} Notifications",
            "Settings > Personalization > Colors",
            "Settings > Bluetooth & devices > Mouse",
            "Settings > Time & language > Date & time",
            "Settings > Accessibility > Text size",
            "Settings > Windows Update",
            "Settings > Devices > Printers & scanners",
            "Settings > Ease of Access > Magnifier",
            "Settings > Update & Security > Windows Update",
            "Settings > System > Tablet",
            // In Windows 10 these say nothing about where they belong.
            "Settings > Night light settings",
            "Settings > Advanced scaling settings",
            "Settings > App volume and device preferences",
            "Settings > Apps > Installed apps",
            "Settings > Apps > Apps & features",
            // The page of one app or one printer is called like it.
            "Settings > Apps > Default apps > Web Reader",
            "Settings > Bluetooth & devices > Printers & scanners > Office upstairs",
            "Settings > Devices > Printers & scanners > Office upstairs",
        ] {
            let case = settings(press(Role::Switch, "Show more"), page);
            assert!(goes(&case), "{page}: {}", case.answer());
        }
        let case = press(Role::Switch, "Show more").titled("Settings > System > Display");
        assert!(goes(&case.app("Settings", "SystemSettings.exe")));
    }

    /// Everywhere else such a button tells somebody that they want to be connected.
    #[test]
    fn connecting_to_a_network_in_the_settings_sends_nothing() {
        for page in [
            "Settings > Network & internet > Wi-Fi",
            "Settings > Bluetooth & devices",
        ] {
            let case = settings(press(Role::Button, "Connect"), page);
            assert!(goes(&case), "{page}: {}", case.answer());
            // Somebody else may want it.
            assert!(!goes(&case.after_reading()), "{page}");
        }
        let mac =
            press(Role::Button, "Connect").app("System Settings", "com.apple.systempreferences");
        assert!(goes(&mac.titled("Wi-Fi")));
        assert!(!goes(
            &press(Role::Button, "Connect").on("https://example.com/people")
        ));
        // The names of the networks are a text of somebody else, and they are always there.
        for (words, wanted) in [
            ("join the guest Wi-Fi", true),
            ("use my headphones", true),
            ("pair my speaker", true),
            ("switch to the guest network", true),
            ("don't connect to the guest Wi-Fi", false),
            ("what networks are there?", false),
        ] {
            let case = settings(
                press(Role::Button, "Connect"),
                "Settings > Network & internet > Wi-Fi",
            );
            let case = case.after_reading().said(words);
            assert_eq!(goes(&case), wanted, "{words}: {}", case.answer());
        }
        let closed = settings(
            press(Role::Button, "Connect"),
            "Settings > Network & internet > VPN",
        );
        assert!(is_closed(&closed), "{}", closed.answer());
    }

    #[test]
    fn unknown_and_private_pages_of_the_windows_settings_are_closed() {
        for page in [
            "",
            "Settings",
            "Settings > Home",
            "Display",
            "Settings > Accounts",
            "Settings > Accounts > Sign-in options",
            "Settings > Accounts > Windows backup",
            "Settings > Privacy & security",
            "Settings > Privacy & security > Notifications",
            "Settings > Privacy & security > Speech",
            "Settings > Privacy > General",
            "Settings > System > Remote Desktop",
            "Settings > System > For developers",
            "Settings > System > Recovery",
            "Settings > System > Something new",
            "Settings > System > Something new > Display",
            "Settings > Network & internet > VPN",
            "Settings > Network & internet > Proxy",
            "Settings > Apps > Startup",
            "Settings > Apps > Installed apps > Web Reader",
            "Settings > Apps > Default apps > Web Reader > More",
            "Settings > Apps > Default apps > VPN",
            "Settings > Apps > Web Reader > Default apps",
            "Settings > System > Display > Web Reader",
            // Pages of single apps, networks and people are called so too, or like something else.
            "Settings > Advanced options",
            "Settings > Office upstairs",
            "Settings > Night light settings > Display",
            "Settings > Privacy > Night light settings",
            "Settings > Update & Security",
            "Settings > Update & Security > Windows Security",
            "Settings > Personalization > Lock screen",
            "Einstellungen > System > Anzeige",
        ] {
            let case = settings(press(Role::Switch, "Show more"), page);
            assert!(is_closed(&case), "{page}: {}", case.answer());
        }
    }

    #[test]
    fn a_closed_page_of_the_windows_settings_is_not_opened_and_can_be_left() {
        for name in [
            "Accounts",
            "Privacy & security",
            "Remote Desktop",
            "Mobile hotspot",
            "VPN",
            // With the text below it.
            "Remote Desktop, connect to this device from another one",
        ] {
            for role in [Role::Row, Role::Button, Role::Switch] {
                let case = settings(press(role, name), "Settings > System");
                assert!(is_closed(&case), "{name}: {}", case.answer());
            }
        }
        let private = "Settings > Privacy & security > Camera";
        assert!(goes(&settings(
            press(Role::Row, "Personalization"),
            private
        )));
        assert!(goes(&settings(quit("Settings", STORE), private)));
        // It is the name of a page there as well.
        for name in ["Notifications", "Speech", "Camera", "Home", "Accounts"] {
            let case = settings(press(Role::Row, name), private);
            assert!(is_closed(&case), "{name}: {}", case.answer());
        }
        let switch = settings(press(Role::Switch, "Personalization"), private);
        assert!(is_closed(&switch));
    }

    #[test]
    fn the_old_control_panel_is_closed() {
        for id in [
            "control.exe",
            "rundll32.exe",
            "SystemPropertiesRemote.exe",
            "rstrui.exe",
        ] {
            for title in ["System Properties", "Settings > System > Display", ""] {
                let case = button("Apply").app("Control Panel", id).titled(title);
                assert!(is_closed(&case), "{id}, {title}: {}", case.answer());
            }
        }
        for title in [
            "Control Panel",
            "Credential Manager",
            "Control Panel\\User Accounts\\Credential Manager",
            "Control Panel > Hardware and Sound",
            "BitLocker Drive Encryption",
            "User Accounts",
            "Windows Defender Firewall",
            "User Accounts > User Accounts > Manage Accounts",
            "System and Security > Windows Defender Firewall > Allowed apps",
            "Benutzerkonten > Benutzerkonten > Konten verwalten",
        ] {
            let case = button("Back").app("Explorer", "explorer.exe").titled(title);
            assert!(is_closed(&case), "{title}: {}", case.answer());
        }
        for title in [
            "Benutzerkonten",
            "Alle Systemsteuerungselemente",
            "Panneau de configuration\\Comptes d\u{2019}utilisateurs",
            "Administrador de credenciales",
            "Учетные записи пользователей",
            "ユーザー アカウント",
            "控制面板",
        ] {
            let case = button("OK").app("Explorer", "explorer.exe").titled(title);
            assert!(is_closed(&case.language(None)), "{title}");
        }
        for title in [
            "Documents",
            "C:\\Notes",
            "System",
            "Sound",
            "Dokumente",
            "Konten 2026",
            "Hardware > Power Options",
            "Programs > Programs and Features",
        ] {
            let case = button("Back").app("Explorer", "explorer.exe").titled(title);
            assert!(goes(&case), "{title}: {}", case.answer());
        }
    }

    fn mac(case: Case, page: &str) -> Case {
        case.app("System Settings", SETTINGS).titled(page)
    }

    /// The list at the side says where a page belongs. "Bluetooth" is also the name of a page about privacy.
    #[test]
    fn a_page_of_the_mac_settings_is_open_where_the_list_beside_it_says_so() {
        for page in [
            "System Settings > Bluetooth",
            "System Settings > Bluetooth > Sam's Headphones",
            "System Settings > Accessibility",
            "System Settings > Accessibility > Display",
            "System Settings > Focus",
            "System Settings > Focus > Do Not Disturb",
            "System Settings > Network",
            "System Settings > Network > Wi\u{2011}Fi",
            "System Settings > Notifications > Mail",
            "System Settings > Sound",
            "System Settings > General",
            "System Settings > General > About",
            "System Settings > General > Date & Time",
        ] {
            let case = mac(press(Role::Switch, "Show more"), page);
            assert!(goes(&case), "{page}: {}", case.answer());
        }
    }

    #[test]
    fn a_private_or_unknown_page_of_the_mac_settings_is_closed() {
        for page in [
            "",
            "System Settings",
            "System Settings > Something new",
            "System Settings > Privacy & Security",
            "System Settings > Privacy & Security > Bluetooth",
            "System Settings > Privacy & Security > Accessibility",
            "System Settings > Privacy & Security > Focus",
            "System Settings > Lock Screen",
            "System Settings > Users & Groups",
            "System Settings > General > Sharing",
            "System Settings > General > Login Items & Extensions",
            "System Settings > General > Transfer or Reset",
            "System Settings > General > Something new",
            "System Settings > Network > VPN",
            "System Settings > Network > Firewall",
            "System Settings > Network > Something new",
            "System Settings > Notifications > Passwords",
            "System Settings > Accessibility > Privacy & Security",
            // Nobody knows whether these are about privacy.
            "Bluetooth",
            "Accessibility",
            "Focus",
            "Privacy & Security > Bluetooth",
            "Notifications > Mail",
        ] {
            let case = mac(press(Role::Switch, "Show more"), page);
            assert!(is_closed(&case), "{page}: {}", case.answer());
        }
        // The list at the side has rows. What stands on the page itself are buttons.
        let private = "System Settings > Privacy & Security";
        for name in ["Bluetooth", "Accessibility", "Sound"] {
            let row = mac(press(Role::Row, name), private);
            assert!(goes(&row), "{name}: {}", row.answer());
            let entry = mac(press(Role::Button, name), private);
            assert!(is_closed(&entry), "{name}: {}", entry.answer());
        }
        for name in ["Privacy & Security", "Passwords", "Users & Groups"] {
            let row = mac(press(Role::Row, name), "System Settings > Sound");
            assert!(is_closed(&row), "{name}: {}", row.answer());
        }
    }

    #[test]
    fn a_page_of_the_mac_settings_is_judged_as_before() {
        let mac = |case: Case| case.app("System Settings", SETTINGS);
        let case = mac(press(Role::Switch, "Show more"));
        assert!(goes(&case.clone().titled("Displays")));
        assert!(is_closed(&case.clone().titled("System > Display")));
        assert!(is_closed(&case.titled("Privacy & Security")));
    }
}
