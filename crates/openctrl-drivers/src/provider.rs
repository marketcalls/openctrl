//! The services that a person can choose, and their models. All of it is data, so that Settings can show it.

use crate::level;
use crate::listed::Listed;
use crate::network::Network;
use openctrl_core::ai::{AiTrouble, Usage};
use rig_core::catalog::Catalog;
use std::fmt;
use url::{Host, Url};

/// A service that openctrl knows by name.
pub struct Known {
    pub name: &'static str,
    /// Against the real service, before the last release. Everything else should work and was not tried.
    pub tested: bool,
    /// Local model servers do without.
    pub needs_key: bool,
    /// All of them see pictures and use tools. The person can use any other model too, by its name.
    pub models: &'static [Model],
    speaks: Speaks,
    address: &'static str,
}

pub struct Model {
    /// What the service calls it.
    pub id: &'static str,
    pub name: &'static str,
    pub prices: Prices,
}

/// In dollars for a million tokens, as published. A price list can be out of date, so a sum from it is an estimate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prices {
    pub sent: f64,
    /// Sent before, and the service still knew them.
    pub known: f64,
    /// Sent for the first time, and the service keeps them for a while.
    pub kept: f64,
    pub received: f64,
    /// Above so many sent tokens, everything sent costs so many times as much, and everything received too.
    pub long: Option<(u64, f64, f64)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Speaks {
    Anthropic,
    OpenAi,
    Gemini,
    OpenRouter,
    /// The format that most services and local model servers share.
    Common,
}

/// Which service to ask.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Provider {
    pub(crate) name: String,
    pub(crate) speaks: Speaks,
    pub(crate) address: Url,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BadAddress {
    NotAnAddress,
    /// Without https, everybody on the way could read along. Only this computer itself may do without.
    NeedsHttps,
    /// A name, a password or a question in it. A key belongs in the field for the key.
    HoldsMore,
}

impl fmt::Display for BadAddress {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            BadAddress::NotAnAddress => {
                "This is not an address. It should look like https://ai.example/v1."
            }
            BadAddress::NeedsHttps => {
                "An address outside of this computer has to begin with https://."
            }
            BadAddress::HoldsMore => {
                "There is more than an address in it. The key belongs in its own field."
            }
        })
    }
}

impl std::error::Error for BadAddress {}

const NOT_LONGER: Option<(u64, f64, f64)> = None;

/// From the models and pricing pages of Anthropic's documentation, read on 2026-12-28.
const ANTHROPIC: &[Model] = &[
    Model {
        id: "claude-haiku-5-5",
        name: "Claude Haiku 5.5",
        prices: prices(0.1, 0.01, 0.125, 0.5, Some((100_000, 5.0, 5.0))),
    },
    Model {
        id: "claude-sonnet-5-6",
        name: "Claude Sonnet 5.6",
        prices: prices(2.0, 0.1, 2.5, 10.0, NOT_LONGER),
    },
    Model {
        id: "claude-opus-5-6",
        name: "Claude Opus 5.6",
        prices: prices(4.0, 0.2, 5.0, 20.0, NOT_LONGER),
    },
    Model {
        id: "claude-fable-5-2",
        name: "Claude Fable 5.2",
        prices: prices(8.0, 0.2, 10.0, 40.0, NOT_LONGER),
    },
];

/// From the page of each model in OpenAI's documentation, read on 2026-12-28.
const OPENAI: &[Model] = &[
    Model {
        id: "gpt-6-luna",
        name: "GPT-6 Luna",
        prices: prices(0.1, 0.01, 0.125, 0.5, Some((272_000, 2.0, 1.5))),
    },
    Model {
        id: "gpt-6.1-terra",
        name: "GPT-6.1 Terra",
        prices: prices(1.0, 0.05, 1.25, 5.0, Some((272_000, 2.0, 1.5))),
    },
    Model {
        id: "gpt-6.2-sol",
        name: "GPT-6.2 Sol",
        prices: prices(2.0, 0.1, 2.5, 10.0, Some((272_000, 2.0, 1.5))),
    },
    Model {
        id: "gpt-6.3-astra",
        name: "GPT-6.3 Astra",
        prices: prices(8.0, 0.4, 10.0, 40.0, Some((272_000, 2.0, 1.5))),
    },
];

const fn prices(
    sent: f64,
    known: f64,
    kept: f64,
    received: f64,
    long: Option<(u64, f64, f64)>,
) -> Prices {
    Prices {
        sent,
        known,
        kept,
        received,
        long,
    }
}

/// The ones that most people look for. `listed.rs` knows many more.
///
/// The addresses are from the documentation of the services and of the provider library. None was tried with a real key yet.
pub const KNOWN: [Known; 12] = [
    Known {
        models: &[],
        ..service(
            "OpenRouter",
            Speaks::OpenRouter,
            "https://openrouter.ai/api/v1",
        )
    },
    Known {
        models: ANTHROPIC,
        ..service("Anthropic", Speaks::Anthropic, "https://api.anthropic.com")
    },
    Known {
        models: OPENAI,
        ..service("OpenAI", Speaks::OpenAi, "https://api.openai.com/v1")
    },
    service(
        "Google Gemini",
        Speaks::Gemini,
        "https://generativelanguage.googleapis.com",
    ),
    service("xAI", Speaks::Common, "https://api.x.ai/v1"),
    service("DeepSeek", Speaks::Common, "https://api.deepseek.com"),
    service("Mistral", Speaks::Common, "https://api.mistral.ai/v1"),
    service("Groq", Speaks::Common, "https://api.groq.com/openai/v1"),
    service("Together", Speaks::Common, "https://api.together.ai/v1"),
    Known {
        needs_key: false,
        ..service("Ollama", Speaks::Common, "http://localhost:11434/v1")
    },
    Known {
        needs_key: false,
        ..service("LM Studio", Speaks::Common, "http://localhost:1234/v1")
    },
    Known {
        needs_key: false,
        ..service("llama.cpp", Speaks::Common, "http://localhost:8080/v1")
    },
];

const fn service(name: &'static str, speaks: Speaks, address: &'static str) -> Known {
    Known {
        name,
        tested: false,
        needs_key: true,
        models: &[],
        speaks,
        address,
    }
}

impl Known {
    pub(crate) fn is_at(&self, address: &str) -> bool {
        self.address == address
    }

    pub fn provider(&self) -> Provider {
        Provider {
            name: self.name.into(),
            speaks: self.speaks,
            address: Url::parse(self.address).expect("an address in the list above"),
        }
    }
}

impl Provider {
    pub fn known(name: &str) -> Option<Provider> {
        if let Some(known) = KNOWN.iter().find(|known| known.name == name) {
            return Some(known.provider());
        }
        let listed = Listed::named(name)?;
        Some(Provider {
            name: listed.name.into(),
            speaks: Speaks::Common,
            address: Url::parse(listed.address).ok()?,
        })
    }

    /// Any other service, or a model server on this computer, by its address such as `http://localhost:8080/v1`.
    pub fn at(address: &str) -> Result<Provider, BadAddress> {
        let address = address.trim().trim_end_matches('/');
        // Some services show the whole address of one request.
        let address = address.trim_end_matches("/chat/completions");
        let address = Url::parse(address).map_err(|_| BadAddress::NotAnAddress)?;
        let host = address.host_str().ok_or(BadAddress::NotAnAddress)?;
        if address.scheme() != "https" && !(address.scheme() == "http" && is_here(&address)) {
            return Err(BadAddress::NeedsHttps);
        }
        let named = !address.username().is_empty() || address.password().is_some();
        if named || address.query().is_some() || address.fragment().is_some() {
            return Err(BadAddress::HoldsMore);
        }
        Ok(Provider {
            name: host.into(),
            speaks: Speaks::Common,
            address,
        })
    }

    /// The name of its key in the key store. A key belongs to a place, not to a name that somebody can choose.
    pub fn whose_key(&self) -> String {
        self.address.origin().ascii_serialization()
    }

    /// Whether it certainly does nothing without one. Of an address that the person entered, nobody knows that.
    pub fn needs_key(&self) -> bool {
        let known = KNOWN.iter().find(|known| known.provider() == *self);
        known.map_or(self.listed().is_some(), |known| known.needs_key)
    }

    /// Opens the line to it, so that the first request does not have to wait for that. Returns at once.
    ///
    /// Asks for the front page of the service, without a key. The answer does not matter, only that the line is open then.
    /// The first use of the network takes some hundredths of a second, so that happens in a thread of its own.
    pub fn warm_up(&self) {
        let local = self.is_local();
        let mut address = self.address.clone();
        address.set_path("/");
        let warm = move || {
            if let Ok(network) = Network::get() {
                let request = network.client(local).head(address);
                network.runtime.spawn(request.send());
            }
            Catalog::builtin();
        };
        // If there is no thread for it, the first request is a little slower.
        let _ = std::thread::Builder::new().spawn(warm);
    }

    /// Without asking the service.
    pub(crate) fn check_key(&self, key: &str) -> Result<(), AiTrouble> {
        if key.is_empty() && self.speaks != Speaks::Common {
            return Err(AiTrouble::KeyMissing);
        }
        // Such a key could not even be sent, and the message about it might repeat it.
        match key.bytes().all(|letter| letter.is_ascii_graphic()) {
            true => Ok(()),
            false => Err(AiTrouble::KeyRefused),
        }
    }

    /// Nothing if the model is not in the list, because then nobody read its price.
    pub(crate) fn prices(&self, model: &str) -> Option<Prices> {
        let services = KNOWN.iter().filter(|known| known.speaks == self.speaks);
        let mut models = services.flat_map(|known| known.models);
        let known = models.find(|known| known.id == model);
        known.map_or_else(|| self.listed_prices(model), |known| Some(known.prices))
    }

    /// Whether openctrl learns what this model costs: from the service, from the price list, or because it runs here for nothing.
    /// If not, everything seems to cost nothing, and no limit can hold.
    pub fn tells_cost(&self, model: &str) -> bool {
        self.speaks == Speaks::OpenRouter || self.is_local() || self.prices(model).is_some()
    }

    /// Whether it makes a difference how long the person wants this model to think.
    pub fn lets_choose_effort(&self, model: &str) -> bool {
        level::can_be_chosen(self.speaks, model)
    }

    /// Whether it takes back what the AI thought. DeepSeek refuses requests without it. Of the others that share its format,
    /// some would refuse a field that they do not know, and none asks for it as strictly.
    pub(crate) fn wants_thinking(&self) -> bool {
        self.speaks != Speaks::Common || self.address.host_str() == Some("api.deepseek.com")
    }

    pub(crate) fn is_local(&self) -> bool {
        is_here(&self.address)
    }

    /// A model server at home gets only text, whatever its model can do.
    pub fn gets_pictures(&self) -> bool {
        !self.is_near()
    }

    /// A model server in the same house, such as on another computer. Nobody else runs one there.
    pub(crate) fn is_near(&self) -> bool {
        let name_is_near = |name: &str| {
            !name.contains('.')
                || [".local", ".lan", ".home"]
                    .iter()
                    .any(|it| name.ends_with(it))
        };
        self.is_local()
            || match self.address.host() {
                Some(Host::Domain(name)) => name_is_near(name),
                Some(Host::Ipv4(ip)) => ip.is_private() || ip.is_link_local(),
                Some(Host::Ipv6(ip)) => ip.is_unique_local() || ip.is_unicast_link_local(),
                None => false,
            }
    }

    /// Whether the person entered the address, so that it can be wrong.
    pub(crate) fn is_own(&self) -> bool {
        self.speaks == Speaks::Common
            && KNOWN.iter().all(|known| known.provider() != *self)
            && self.listed().is_none()
    }

    /// The same place with what most services of this kind have at the end of their address. Nothing if it is there already.
    pub(crate) fn further(&self) -> Option<Provider> {
        let path = self.address.path().trim_end_matches('/');
        if !self.is_own() || path.ends_with("/v1") {
            return None;
        }
        let mut address = self.address.clone();
        address.set_path(&format!("{path}/v1"));
        Some(Provider {
            address,
            ..self.clone()
        })
    }
}

/// Only names and numbers that can never lead to another computer.
fn is_here(address: &Url) -> bool {
    match address.host() {
        Some(Host::Domain(name)) => name == "localhost",
        Some(Host::Ipv4(ip)) => ip.is_loopback(),
        Some(Host::Ipv6(ip)) => ip.is_loopback(),
        None => false,
    }
}

impl Prices {
    /// `kept` is the part of the sent tokens that the service now keeps.
    pub(crate) fn of(&self, usage: &Usage, kept: u64) -> f64 {
        let new = usage.sent_tokens.saturating_sub(usage.known_tokens + kept);
        let sent = new as f64 * self.sent
            + usage.known_tokens as f64 * self.known
            + kept as f64 * self.kept;
        let received = usage.received_tokens as f64 * self.received;
        let (sent_times, received_times) = match self.long {
            Some((above, sent, received)) if usage.sent_tokens > above => (sent, received),
            _ => (1.0, 1.0),
        };
        (sent * sent_times + received * received_times) / 1_000_000.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_this_computer_may_do_without_https() {
        for fine in [
            "https://ai.example/v1",
            "https://192.168.1.20:8080/v1",
            "http://localhost:11434/v1",
            "http://127.0.0.1:8080",
            "http://127.1.2.3/v1",
            "http://[::1]:8080/v1",
            "HTTP://LOCALHOST:8080/v1",
        ] {
            assert!(Provider::at(fine).is_ok(), "{fine}");
        }
        for open in [
            "http://ai.example/v1",
            "http://192.168.1.20:8080/v1",
            "http://localhost.ai.example/v1",
            "http://127.0.0.1.ai.example/v1",
            "http://0.0.0.0:8080/v1",
            "http://[::ffff:192.168.1.20]/v1",
            "ws://localhost:8080",
            "ftp://localhost/v1",
        ] {
            assert_eq!(Provider::at(open), Err(BadAddress::NeedsHttps), "{open}");
        }
        assert!(
            Provider::at("http://localhost:11434/v1")
                .unwrap()
                .is_local()
        );
        assert!(!Provider::at("https://ai.example/v1").unwrap().is_local());
    }

    #[test]
    fn an_address_holds_nothing_but_the_address() {
        let named = ["https://sam:secret", "ai.example/v1"].join("@");
        for more in [
            named.as_str(),
            "https://ai.example/v1?key=secret",
            "https://ai.example/v1#a",
        ] {
            assert_eq!(Provider::at(more), Err(BadAddress::HoldsMore), "{more}");
        }
        for wrong in ["", "ai.example/v1", "https://", "not an address"] {
            assert_eq!(
                Provider::at(wrong),
                Err(BadAddress::NotAnAddress),
                "{wrong}"
            );
        }
    }

    #[test]
    fn only_an_address_of_the_person_can_lack_its_end() {
        let further = |address| {
            Some(
                Provider::at(address)
                    .unwrap()
                    .further()?
                    .address
                    .to_string(),
            )
        };
        for (address, expected) in [
            ("https://ai.example", Some("https://ai.example/v1")),
            ("https://ai.example/api/", Some("https://ai.example/api/v1")),
            ("http://localhost:9000", Some("http://localhost:9000/v1")),
            ("https://ai.example/v1", None),
            ("https://ai.example/v1/", None),
            // The key of a place never leaves it.
            (
                "https://ai.example//other.example",
                Some("https://ai.example//other.example/v1"),
            ),
        ] {
            assert_eq!(further(address).as_deref(), expected, "{address}");
        }
        for known in &KNOWN {
            assert_eq!(known.provider().further(), None, "{}", known.name);
        }
    }

    #[test]
    fn a_space_or_a_slash_too_many_does_no_harm() {
        let plain = Provider::at("https://ai.example/v1").unwrap();
        assert_eq!(Provider::at(" https://ai.example/v1/ \n"), Ok(plain));
    }

    #[test]
    fn every_known_service_can_be_chosen_by_its_name() {
        for known in &KNOWN {
            let provider = Provider::known(known.name).unwrap();
            assert_eq!(provider, known.provider());
            assert_eq!(provider.is_local(), !known.needs_key, "{}", known.name);
            assert!(provider.is_local() || provider.address.scheme() == "https");
        }
        for name in ["OpenRouter", "Anthropic", "OpenAI"] {
            assert!(Provider::known(name).is_some(), "{name}");
        }
        assert_eq!(Provider::known("Somebody else"), None);
    }

    #[test]
    fn what_nobody_tells_the_price_of_is_known() {
        let tells = |name: &str, model| Provider::known(name).unwrap().tells_cost(model);
        for known in &KNOWN {
            for model in known.models {
                assert!(tells(known.name, model.id), "{}", model.id);
            }
        }
        for name in ["Anthropic", "OpenAI"] {
            assert!(!tells(name, "a-newer-one"), "{name}");
        }
        for name in ["DeepSeek", "Groq", "Mistral", "Together"] {
            assert!(!tells(name, "small"), "{name}");
        }
        assert!(tells("xAI", "grok-4.7") && tells("Google Gemini", "gemini-4-neon"));
        for name in ["OpenRouter", "Ollama", "LM Studio", "llama.cpp"] {
            assert!(tells(name, "small"), "{name}");
        }
        let at = |address| {
            Provider::at(address)
                .unwrap()
                .tells_cost("claude-haiku-5-5")
        };
        assert!(at("http://localhost:9000/v1"));
        assert!(!at("https://ai.example/v1"), "nobody knows who that is");
    }

    #[test]
    fn a_long_prompt_costs_what_the_price_list_says() {
        let prices = Prices {
            sent: 1.0,
            known: 0.1,
            kept: 1.25,
            received: 5.0,
            long: Some((100_000, 5.0, 2.0)),
        };
        let mut usage = Usage {
            sent_tokens: 100_000,
            known_tokens: 60_000,
            received_tokens: 1_000,
            dollars: None,
        };
        let close = |a: f64, b: f64| assert!((a - b).abs() < 1e-9, "{a} is not {b}");
        close(prices.of(&usage, 20_000), 0.02 + 0.006 + 0.025 + 0.005);
        usage.sent_tokens += 1;
        close(
            prices.of(&usage, 20_001),
            5.0 * (0.02 + 0.006 + 0.025_001_25) + 2.0 * 0.005,
        );
    }

    /// Its page says: above 272,000 sent tokens everything sent costs twice as much and everything received half more.
    #[test]
    fn a_very_long_request_to_any_model_of_openai_costs_more() {
        let long = Usage {
            sent_tokens: 300_000,
            known_tokens: 200_000,
            received_tokens: 1_000,
            dollars: None,
        };
        for model in OPENAI {
            let Prices {
                sent,
                known,
                received,
                ..
            } = model.prices;
            let expected = 2.0 * (0.1 * sent + 0.2 * known) + 1.5 * 0.001 * received;
            let real = model.prices.of(&long, 0);
            assert!(
                (real - expected).abs() < 1e-9,
                "{}: {real} is not {expected}",
                model.id
            );
        }
    }
}
