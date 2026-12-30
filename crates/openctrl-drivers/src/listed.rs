//! Many more services and their newest models. They come from a public list, and `third-party/models.dev/README.md` says how.
//! It stays one long text, and only the lines that somebody asks for are read.

use crate::offers::Offer;
use crate::provider::{KNOWN, Prices, Provider};

const LIST: &str = include_str!("../../../third-party/models.dev/models.tsv");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Listed {
    pub(crate) name: &'static str,
    /// What the list calls it, such as "moonshotai".
    id: &'static str,
    pub(crate) address: &'static str,
    models: &'static str,
}

fn all() -> impl Iterator<Item = Listed> {
    LIST.split("\n= ").skip(1).filter_map(|service| {
        let (head, models) = service.split_once('\n')?;
        let mut head = head.trim_end().split('\t');
        Some(Listed {
            name: head.next()?,
            id: head.next()?,
            address: head.next()?,
            models,
        })
    })
}

fn same(one: &str, other: &str) -> bool {
    one.trim_end_matches('/')
        .eq_ignore_ascii_case(other.trim_end_matches('/'))
}

impl Listed {
    pub(crate) fn named(name: &str) -> Option<Listed> {
        all().find(|service| service.name == name)
    }

    /// A service is where its address is, whatever the person calls it.
    pub(crate) fn at(address: &str) -> Option<Listed> {
        all().find(|service| same(service.address, address))
    }

    /// The newest first.
    fn models(self) -> impl Iterator<Item = Offer> {
        self.models.lines().filter_map(|line| Some(read(line)?.0))
    }

    fn prices(self, model: &str) -> Option<Prices> {
        let is_it = |line: &&str| line.split('\t').next() == Some(model);
        read(self.models.lines().find(is_it)?)?.1
    }
}

/// `scripts/new-models.sh` says what stands where.
fn read(line: &str) -> Option<(Offer, Option<Prices>)> {
    let mut parts = line.trim_end().split('\t');
    let id = parts.next().filter(|id| !id.is_empty())?;
    let name = parts.next().filter(|name| !name.is_empty()).unwrap_or(id);
    let sees = parts.next() == Some("sees");
    let numbers: Vec<f64> = parts.map_while(|part| part.parse().ok()).collect();
    let prices = match numbers[..] {
        [sent, known, kept, received, ref long @ ..] => Some(Prices {
            sent,
            known,
            kept,
            received,
            long: match *long {
                [above, sent, received] => Some((above as u64, sent, received)),
                _ => None,
            },
        }),
        _ => None,
    };
    let offer = Offer {
        id: id.into(),
        name: name.into(),
        sees: Some(sees),
        uses_tools: Some(true),
        price: prices.map(|prices| (prices.sent, prices.received)),
    };
    Some((offer, prices))
}

/// The names of all services that these words can mean and that are not in the short list. What begins with them comes first.
pub fn find_services(words: &str) -> Vec<&'static str> {
    let plain = |text: &str| -> String {
        let letters = text.chars().filter(|letter| letter.is_alphanumeric());
        letters.flat_map(char::to_lowercase).collect()
    };
    let words = plain(words);
    if words.is_empty() {
        return vec![];
    }
    let mut found: Vec<_> = all()
        .filter(|service| KNOWN.iter().all(|known| !known.is_at(service.address)))
        .filter_map(|service| {
            let names = [plain(service.name), plain(service.id)];
            let place = names.iter().filter_map(|name| name.find(&words)).min()?;
            Some((place > 0, service.name))
        })
        .collect();
    found.sort_by_key(|(inside, _)| *inside);
    found.into_iter().map(|(_, name)| name).collect()
}

/// How many services openctrl knows by name beside the short list.
pub fn more_services() -> usize {
    all()
        .filter(|service| KNOWN.iter().all(|known| !known.is_at(service.address)))
        .count()
}

impl Provider {
    pub(crate) fn listed(&self) -> Option<Listed> {
        Listed::at(self.address.as_str())
    }

    /// What the public list knows about its models. The newest come first, and all of them can work an app.
    pub fn newest(&self) -> Vec<Offer> {
        self.listed()
            .map(|service| service.models().collect())
            .unwrap_or_default()
    }

    /// What the list knows about one model of a service, by the short name that the list has for it.
    pub(crate) fn listed_model(service: &str, model: &str) -> Option<Offer> {
        let service = all().find(|listed| listed.id == service)?;
        service.models().find(|offer| offer.id == model)
    }

    pub(crate) fn listed_prices(&self, model: &str) -> Option<Prices> {
        self.listed()?.prices(model)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use url::Url;

    #[test]
    fn the_whole_list_can_be_read() {
        let lines = |sign: bool| {
            LIST.lines()
                .filter(move |line| line.starts_with("= ") == sign)
        };
        assert_eq!(all().count(), lines(true).count());
        let models: Vec<Offer> = all().flat_map(Listed::models).collect();
        let written = lines(false).filter(|line| !line.starts_with('#')).count();
        assert_eq!(models.len(), written);
        assert!(all().count() >= 90, "{}", all().count());
        assert!(models.len() >= 1000, "{}", models.len());
        let priced = models.iter().filter(|model| model.price.is_some()).count();
        assert!(priced * 10 > models.len() * 8, "{priced}");
        for service in all() {
            assert!(service.models().next().is_some(), "{}", service.name);
            for model in service.models() {
                let price = service.prices(&model.id).map(|it| (it.sent, it.received));
                assert_eq!(price, model.price, "{} {}", service.name, model.id);
                // Nothing in there can be wrong by a factor of a million.
                assert!(price.is_none_or(|(a, b)| a + b > 0.0 && a + b < 2_000.0));
            }
        }
    }

    /// Whoever uses a service sends a key there, and what is on the screen.
    #[test]
    fn every_service_is_one_place_that_nobody_can_listen_to() {
        let mut names = HashSet::new();
        let mut addresses = HashSet::new();
        for service in all() {
            let address = Url::parse(service.address).unwrap();
            assert_eq!(address.scheme(), "https", "{}", service.name);
            assert!(address.host_str().is_some_and(|host| host.contains('.')));
            assert!(address.query().is_none() && address.username().is_empty());
            assert!(
                names.insert(service.name.to_lowercase()),
                "{}",
                service.name
            );
            assert!(addresses.insert(service.address), "{}", service.name);
        }
    }

    /// Whoever chooses such a name gets the agent, so the service could never be chosen.
    #[test]
    fn no_service_is_called_like_an_agent() {
        for service in all() {
            let agent = crate::AgentKind::named(service.name);
            assert!(agent.is_none(), "{}", service.name);
        }
    }

    #[test]
    fn a_service_is_found_by_a_part_of_its_name() {
        assert_eq!(find_services("cerebras"), ["Cerebras"]);
        assert_eq!(find_services(" CEREB "), ["Cerebras"]);
        assert_eq!(find_services("deep infra"), ["Deep Infra"]);
        assert_eq!(find_services("deepinfra"), ["Deep Infra"]);
        // Its id in the list says more than its name.
        assert!(find_services("zai").contains(&"Z.AI"));
        let found = find_services("in");
        let begins = |name: &&str| name.to_lowercase().starts_with("in");
        let first = found.iter().take_while(|name| begins(name)).count();
        assert!(first > 1 && first < found.len());
        assert!(!found[first..].iter().any(begins));
        for nothing in ["", "  ", "...", "no such service"] {
            assert!(find_services(nothing).is_empty(), "{nothing}");
        }
        // These are in the short list already.
        for known in &KNOWN {
            assert!(
                !find_services(known.name).contains(&known.name),
                "{}",
                known.name
            );
        }
        assert!(more_services() >= 75, "{}", more_services());
    }

    #[test]
    fn what_is_found_can_be_used() {
        let provider = Provider::known("Cerebras").unwrap();
        assert!(provider.needs_key());
        assert_eq!(provider.whose_key(), "https://api.cerebras.ai");
        // Its address is right, so nothing has to be tried.
        assert!(!provider.is_own() && provider.further().is_none());
        let newest = provider.newest();
        let model = newest.iter().find(|model| model.price.is_some()).unwrap();
        assert!(provider.tells_cost(&model.id));
        assert!(!provider.tells_cost("a-newer-one"));
        // Whoever enters the address gets the same.
        let same = Provider::at("https://api.cerebras.ai/v1/").unwrap();
        assert!(same.tells_cost(&model.id) && same.newest() == newest);
        let other = Provider::at("https://ai.example/v1").unwrap();
        assert!(!other.tells_cost(&model.id) && other.newest().is_empty());
    }

    #[test]
    fn a_line_says_what_a_model_can_do_and_costs() {
        let (offer, prices) = read("a/b\tThe B\tsees\t2\t0.5\t2.5\t6\t200000\t2\t1.5").unwrap();
        assert_eq!((&*offer.id, &*offer.name), ("a/b", "The B"));
        assert_eq!((offer.sees, offer.uses_tools), (Some(true), Some(true)));
        assert_eq!(offer.price, Some((2.0, 6.0)));
        let prices = prices.unwrap();
        assert_eq!((prices.known, prices.kept), (0.5, 2.5));
        assert_eq!(prices.long, Some((200_000, 2.0, 1.5)));
        let (offer, prices) = read("c").unwrap();
        assert_eq!((&*offer.name, offer.sees, prices), ("c", Some(false), None));
        assert_eq!(read("c\t\t\t1\t2\t3\t4").unwrap().1.unwrap().long, None);
        assert_eq!(read(""), None);
    }
}
