//! Which links of a page are advertisements. The page says so in a small word above them, and in the list for the AI that word
//! can stand far away from its link.

use super::tree::{Node, above};
use super::words::Part;
use openctrl_core::screen::Role;
use std::collections::HashSet;

/// Those that also stand above all the entries of a page for small ads, such as "Anzeigen" or "Annonces", are left out.
const WORDS: &str = "ad, ads, sponsored, sponsored result, sponsored results, sponsored link, sponsored links, advertisement, \
    advertisements, promoted, promoted result, promoted results, anzeige, gesponsert, gesponserte ergebnisse, werbung, annonce, \
    sponsorisé, sponsorisée, sponsorisés, sponsorisées, résultats sponsorisés, publicité, anuncio, patrocinado, patrocinados, \
    resultados patrocinados, publicidad, publicidade, anúncio, annuncio, sponsorizzato, sponsorizzati, risultati sponsorizzati, \
    pubblicità, advertentie, gesponsord, annons, sponsrad, sponsrade, sponsoreret, annonse, sponset, mainos, sponsoroitu, \
    reklama, sponsorowane, sponzorováno, sponsorizat, hirdetés, szponzorált, reklam, sponsorlu, διαφήμιση, χορηγούμενη, \
    реклама, спонсоровано, إعلان, إعلانات, ممول, מודעה, ממומן, विज्ञापन, प्रायोजित, স্পনসর করা, বিজ্ঞাপন, விளம்பரம், ప్రకటన, \
    जाहिरात, જાહેરાત, ಜಾಹೀರಾತು, പരസ്യം, ਇਸ਼ਤਿਹਾਰ, اشتہار, 広告, スポンサー, プロモーション, 广告, 廣告, 赞助, 贊助, 推广, 광고, \
    스폰서, iklan, bersponsor, quảng cáo, được tài trợ, โฆษณา, ได้รับการสนับสนุน";

fn is_the_word(text: &str) -> bool {
    let text = text.trim().to_lowercase();
    let text = text
        .trim_matches(|it: char| it.is_whitespace() || it.is_ascii_punctuation() || it == '\u{b7}');
    !text.is_empty() && WORDS.split(", ").any(|it| it == text)
}

/// The links that a page calls so.
pub fn advertisements(nodes: &[Node]) -> HashSet<usize> {
    let mut found = HashSet::new();
    for (it, node) in nodes.iter().enumerate() {
        if !is_the_word(&node.name) || !above(nodes, it).any(|it| nodes[it].part == Part::Page) {
            continue;
        }
        match node.role {
            Role::Text | Role::Heading => found.extend(named_by(nodes, it)),
            Role::Group | Role::List if !node.named_by_content => found.extend(links(nodes, it)),
            _ => {}
        }
    }
    found
}

/// All links inside of it, and itself if it is one.
fn links(nodes: &[Node], inside: usize) -> impl Iterator<Item = usize> {
    (inside..nodes[inside].end).filter(|&it| nodes[it].role == Role::Link)
}

/// The links that this word stands for.
fn named_by(nodes: &[Node], word: usize) -> Vec<usize> {
    const MOST_IN_A_BLOCK: usize = 8;
    if let Some(link) = above(nodes, word).find(|&it| nodes[it].role == Role::Link) {
        // "Ads" in a menu
        let is_more = nodes[link].name.trim() != nodes[word].name.trim();
        return is_more.then_some(link).into_iter().collect();
    }
    let has_links = |it: usize| links(nodes, it).next().is_some();
    let Some(block) = above(nodes, word).find(|&it| has_links(it)) else {
        return Vec::new();
    };
    let headings = |it: usize| {
        let inside = it + 1..nodes[it].end;
        inside.filter(|&it| nodes[it].role == Role::Heading).count()
    };
    // It stands in a thing of its own. If that is the place of an advertisement that did not load, everything around it is not one.
    if nodes[word].parent != Some(block) {
        let is_one =
            headings(block) == 1 || headings(block) == 0 && links(nodes, block).count() == 1;
        let all = is_one.then(|| links(nodes, block).collect());
        return all.unwrap_or_default();
    }
    // The title of a result leads to it. Above a list of links beside the page or at its foot, the heading leads nowhere.
    let leads_somewhere = |heading: usize| {
        let is_link = |it: usize| nodes[it].role == Role::Link;
        above(nodes, heading).any(is_link) || links(nodes, heading).next().is_some()
    };
    let has_titles = |it: usize| {
        let mut inside = it + 1..nodes[it].end;
        let is_only_one = headings(it) == 1 && links(nodes, it).count() == 1;
        is_only_one || inside.any(|it| nodes[it].role == Role::Heading && leads_somewhere(it))
    };
    // Below each other, or side by side as cards of one size.
    let is_in_line = |it: usize| {
        let (one, other) = (nodes[block].place, nodes[it].place);
        let overlap = (one.x + one.width).min(other.x + other.width) - one.x.max(other.x);
        overlap * 2.0 > one.width.min(other.width)
            || (one.width - other.width).abs() * 10.0 < one.width
    };
    // Beside it stand the real results.
    let is_a_result = |it: usize| {
        let is_beside = it != block && nodes[it].parent == nodes[block].parent;
        is_beside
            && has_links(it)
            && is_in_line(it)
            && (has_titles(it) || nodes[it].part == Part::Row)
    };
    let is_whole = nodes[block].part != Part::Page
        && headings(block) <= MOST_IN_A_BLOCK
        && (0..nodes.len()).any(is_a_result);
    if is_whole {
        return links(nodes, block).collect();
    }
    // The results themselves stand in this block too, so only the next thing is meant.
    let next = (word..nodes[block].end)
        .find(|&it| nodes[it].parent == Some(block) && it > word && has_links(it));
    next.map_or(Vec::new(), |it| links(nodes, it).collect())
}
