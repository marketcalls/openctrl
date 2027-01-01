//! Everything that the presentation app is known to be strict about. An app calls a file damaged for one of these and never says which.

use super::reader::{Node, Opened, parse};
use std::collections::{BTreeMap, BTreeSet};

const LIST_OF_KINDS: &str = "[Content_Types].xml";
const RELATIONS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/";

/// A file with its parts read, and with what leads where.
pub struct Deck {
    pub nodes: BTreeMap<String, Node>,
    /// From each part, by the name of the link: what it is, and the part.
    pub links: BTreeMap<String, BTreeMap<String, (String, String)>>,
}

/// The file, or all that is wrong with it.
pub fn check(opened: &Opened) -> Result<Deck, Vec<String>> {
    let mut faults = Vec::new();
    if opened.first != LIST_OF_KINDS {
        faults.push(format!("{} comes first", opened.first));
    }
    let mut nodes = BTreeMap::new();
    for (name, content) in &opened.parts {
        if name.ends_with(".xml") || name.ends_with(".rels") {
            match parse(content) {
                Ok(node) => drop(nodes.insert(name.clone(), node)),
                Err(error) => faults.push(format!("{name} is no XML: {error}")),
            }
        }
    }
    if !faults.is_empty() {
        return Err(faults);
    }
    let links = links(&nodes, &mut faults);
    let deck = Deck { nodes, links };
    deck.kinds(opened, &mut faults);
    deck.everything_is_linked(opened, &mut faults);
    deck.numbers(&mut faults);
    for (name, node) in &deck.nodes {
        let mut found = Vec::new();
        texts(node, &mut found);
        tables(node, &mut found);
        places_on_the_sheet(node, &mut found);
        orders(node, &mut found);
        if node.name == "a:theme" {
            theme(node, &mut found);
        }
        faults.extend(found.into_iter().map(|fault| format!("{name}: {fault}")));
    }
    deck.places_of_layouts(&mut faults);
    if faults.is_empty() {
        Ok(deck)
    } else {
        Err(faults)
    }
}

fn links(
    nodes: &BTreeMap<String, Node>,
    faults: &mut Vec<String>,
) -> BTreeMap<String, BTreeMap<String, (String, String)>> {
    let mut all = BTreeMap::new();
    for (name, node) in nodes.iter().filter(|(name, _)| name.ends_with(".rels")) {
        let Some((folder, file)) = name.split_once("_rels/") else {
            faults.push(format!("{name} is in the wrong folder"));
            continue;
        };
        let from = format!("{folder}{}", file.trim_end_matches(".rels"));
        let mut links = BTreeMap::new();
        for link in &node.children {
            let get = |attribute| link.get(attribute).unwrap_or_default().to_owned();
            if link.get("TargetMode").is_some() {
                faults.push(format!("{name} leads to outside"));
            }
            let to = resolved(folder, &get("Target"));
            if links.insert(get("Id"), (get("Type"), to)).is_some() {
                faults.push(format!("{name} has {} twice", get("Id")));
            }
        }
        all.insert(from, links);
    }
    all
}

fn resolved(folder: &str, target: &str) -> String {
    let mut way: Vec<&str> = folder.split('/').filter(|it| !it.is_empty()).collect();
    for step in target.split('/') {
        match step {
            ".." => drop(way.pop()),
            step => way.push(step),
        }
    }
    way.join("/")
}

impl Deck {
    /// The parts to which this one leads, by their kind.
    pub fn linked(&self, from: &str, kind: &str) -> Vec<&str> {
        let links = self.links.get(from).into_iter().flat_map(BTreeMap::values);
        let links = links.filter(|(is, _)| is.strip_prefix(RELATIONS) == Some(kind));
        links.map(|(_, to)| to.as_str()).collect()
    }

    /// In the order in which the app shows them.
    pub fn slides(&self) -> Vec<(&str, &Node)> {
        let from = "ppt/presentation.xml";
        let ids = self.nodes[from].named("p:sldId").into_iter();
        ids.map(|id| {
            let (_, to) = &self.links[from][id.get("r:id").unwrap()];
            (to.as_str(), &self.nodes[to])
        })
        .collect()
    }

    fn kinds(&self, opened: &Opened, faults: &mut Vec<String>) {
        let list = &self.nodes[LIST_OF_KINDS].children;
        let of = |tag: &str, key: &str| -> BTreeMap<&str, &str> {
            let nodes = list.iter().filter(|it| it.name == tag);
            nodes
                .filter_map(|it| Some((it.get(key)?, it.get("ContentType")?)))
                .collect()
        };
        let (endings, names) = (of("Default", "Extension"), of("Override", "PartName"));
        for name in opened.parts.keys().filter(|it| *it != LIST_OF_KINDS) {
            let ending = name.rsplit('.').next().unwrap_or_default();
            let kind = names.get(&*format!("/{name}"));
            if kind.is_none() && (ending == "xml" || !endings.contains_key(ending)) {
                faults.push(format!("{name} has no kind"));
            }
            let kind = kind.or(endings.get(ending)).copied().unwrap_or_default();
            if ["macro", "vba", "ole", "external"]
                .iter()
                .any(|it| kind.contains(it))
            {
                faults.push(format!("{name} is a {kind}"));
            }
        }
        for name in names.keys() {
            if !opened.parts.contains_key(name.trim_start_matches('/')) {
                faults.push(format!("{name} has a kind and is not there"));
            }
        }
    }

    fn everything_is_linked(&self, opened: &Opened, faults: &mut Vec<String>) {
        let mut linked = BTreeSet::new();
        for (from, links) in &self.links {
            if !from.is_empty() && !opened.parts.contains_key(from) {
                faults.push(format!("{from} has links and is not there"));
            }
            for (_, to) in links.values() {
                if !opened.parts.contains_key(to) {
                    faults.push(format!("{from} leads to {to}, which is not there"));
                }
                linked.insert(to);
            }
        }
        let is_list = |name: &str| name == LIST_OF_KINDS || name.ends_with(".rels");
        for name in opened.parts.keys().filter(|name| !is_list(name)) {
            if !linked.contains(name) {
                faults.push(format!("nobody leads to {name}"));
            }
        }
        for (name, node) in &self.nodes {
            let attributes = node.all().into_iter().flat_map(|it| &it.attributes);
            for (_, link) in attributes.filter(|(key, _)| key.starts_with("r:")) {
                if !self.links.get(name).is_some_and(|it| it.contains_key(link)) {
                    faults.push(format!("{name} uses {link}, which leads nowhere"));
                }
            }
            let one = |kind: &str| {
                let many = self.linked(name, kind).len();
                (many != 1).then(|| format!("{name} leads to {many} parts of the kind {kind}"))
            };
            let needed: &[&str] = match &*node.name {
                "p:sld" => &["slideLayout"],
                "p:sldLayout" => &["slideMaster"],
                "p:sldMaster" | "p:notesMaster" => &["theme"],
                "p:notes" => &["notesMaster", "slide"],
                "p:presentation" => &["slideMaster", "notesMaster", "theme", "presProps"],
                _ => &[],
            };
            faults.extend(needed.iter().filter_map(|kind| one(kind)));
        }
        let themes = ["p:sldMaster", "p:notesMaster"].map(|kind| {
            let masters = self.nodes.iter().filter(|(_, node)| node.name == kind);
            masters
                .flat_map(|(name, _)| self.linked(name, "theme"))
                .collect::<Vec<_>>()
        });
        if themes[0] == themes[1] {
            faults.push("two masters share a theme".into());
        }
    }

    /// Every number is there once, and in the range that the format keeps for it.
    fn numbers(&self, faults: &mut Vec<String>) {
        let ids = |tag: &str| -> Vec<u64> {
            let nodes = self.nodes.values().flat_map(|node| node.named(tag));
            nodes.filter_map(|it| it.get("id")?.parse().ok()).collect()
        };
        let masters = [ids("p:sldMasterId"), ids("p:sldLayoutId")].concat();
        for (what, ids, range) in [
            ("slide", ids("p:sldId"), 256..1 << 31),
            ("master", masters, 1 << 31..1 << 32),
        ] {
            let different: BTreeSet<_> = ids.iter().collect();
            if different.len() != ids.len() || ids.iter().any(|id| !range.contains(id)) {
                faults.push(format!("numbers for each {what}: {ids:?}"));
            }
        }
        for (name, node) in &self.nodes {
            let shapes = node.named("p:cNvPr");
            let ids: BTreeSet<_> = shapes.iter().filter_map(|it| it.get("id")).collect();
            if ids.len() != shapes.len() || ids.contains("0") {
                faults.push(format!("{name} has a number for a shape twice"));
            }
        }
    }

    /// Whatever fills a place on a slide finds that place in its layout.
    fn places_of_layouts(&self, faults: &mut Vec<String>) {
        let places = |node: &Node| -> Vec<(String, String)> {
            let places = node.named("p:ph").into_iter().map(|place| {
                let get = |key, usual: &str| place.get(key).unwrap_or(usual).to_owned();
                (get("type", "obj"), get("idx", "0"))
            });
            places.collect()
        };
        for (name, node) in &self.nodes {
            let (own, kind) = match &*node.name {
                "p:sld" => (places(node), "slideLayout"),
                "p:sldLayout" | "p:sldMaster" => (places(node), ""),
                _ => continue,
            };
            let indices: BTreeSet<_> = own.iter().map(|(_, index)| index).collect();
            if indices.len() != own.len() {
                faults.push(format!("{name} has a place twice: {own:?}"));
            }
            for layout in self.linked(name, kind) {
                let there = self.nodes.get(layout).map(places).unwrap_or_default();
                for place in own.iter().filter(|place| !there.contains(place)) {
                    faults.push(format!(
                        "{name} fills {place:?}, and {layout} has {there:?}"
                    ));
                }
            }
        }
    }
}

/// A box without a paragraph is a damaged one.
fn texts(node: &Node, faults: &mut Vec<String>) {
    let all = node.all().into_iter();
    for body in all.filter(|it| matches!(&*it.name, "p:txBody" | "a:txBody")) {
        let names: Vec<&str> = body.children.iter().map(|it| &*it.name).collect();
        let begins_well = names.starts_with(&["a:bodyPr", "a:lstStyle", "a:p"]);
        if !begins_well || names[2..].iter().any(|name| *name != "a:p") {
            faults.push(format!("a text consists of {names:?}"));
        }
    }
    for run in node.named("a:r") {
        let is_marked = run
            .at(&["a:rPr"])
            .is_some_and(|it| it.get("lang").is_some());
        if !is_marked || run.child("a:t").is_none_or(|it| it.text.is_empty()) {
            faults.push("a text without a language, or without letters".into());
        }
    }
}

fn tables(node: &Node, faults: &mut Vec<String>) {
    for frame in node.named("p:graphicFrame") {
        let sizes = |tag: &str, key: &str| -> Vec<i64> {
            let nodes = frame.named(tag).into_iter();
            nodes.filter_map(|it| it.get(key)?.parse().ok()).collect()
        };
        let (widths, heights) = (sizes("a:gridCol", "w"), sizes("a:tr", "h"));
        let cells: Vec<usize> = frame
            .named("a:tr")
            .iter()
            .map(|it| it.named("a:tc").len())
            .collect();
        if widths.is_empty() || cells.iter().any(|many| *many != widths.len()) {
            faults.push(format!("{} columns, and cells: {cells:?}", widths.len()));
        }
        let size = frame.at(&["p:xfrm", "a:ext"]);
        let size = |key| {
            size.and_then(|it| it.get(key)?.parse::<i64>().ok())
                .unwrap_or(0)
        };
        for (parts, whole) in [(widths, size("cx")), (heights, size("cy"))] {
            // Each part is rounded by itself.
            if (parts.iter().sum::<i64>() - whole).abs() > 20 {
                faults.push(format!("{parts:?} are not {whole} together"));
            }
        }
    }
}

/// Nothing stands outside, and nothing has no size.
fn places_on_the_sheet(node: &Node, faults: &mut Vec<String>) {
    let (width, height) = match &*node.name {
        "p:sld" | "p:sldLayout" | "p:sldMaster" => (12_192_000, 6_858_000),
        _ => (6_858_000, 9_144_000),
    };
    let shapes = node
        .all()
        .into_iter()
        .filter(|it| matches!(&*it.name, "p:sp" | "p:pic" | "p:graphicFrame"));
    for shape in shapes {
        let all = shape.all().into_iter();
        for place in all.filter(|it| matches!(&*it.name, "a:xfrm" | "p:xfrm")) {
            let get = |tag, key| -> i64 {
                let value = place.child(tag).and_then(|it| it.get(key)?.parse().ok());
                value.unwrap_or(-1)
            };
            let (x, y) = (get("a:off", "x"), get("a:off", "y"));
            let (right, bottom) = (x + get("a:ext", "cx"), y + get("a:ext", "cy"));
            let is_inside = x >= 0 && y >= 0 && right <= width && bottom <= height;
            if !is_inside || right <= x || bottom <= y {
                faults.push(format!("a shape stands outside: {x} {y} {right} {bottom}"));
            }
        }
    }
}

/// The app reads the parts of a tag in one order only.
fn orders(node: &Node, faults: &mut Vec<String>) {
    const IN_ORDER: [(&str, &[&str]); 7] = [
        ("p:sp", &["p:nvSpPr", "p:spPr", "p:txBody"]),
        ("p:pic", &["p:nvPicPr", "p:blipFill", "p:spPr"]),
        ("a:p", &["a:pPr", "a:r", "a:endParaRPr"]),
        (
            "a:pPr",
            &[
                "a:lnSpc", "a:spcBef", "a:buClr", "a:buFont", "a:buNone", "a:buChar", "a:defRPr",
            ],
        ),
        ("a:rPr", &["a:solidFill", "a:latin", "a:ea", "a:cs"]),
        ("a:tcPr", &["a:lnL", "a:lnR", "a:lnT", "a:lnB", "a:noFill"]),
        (
            "p:presentation",
            &[
                "p:sldMasterIdLst",
                "p:notesMasterIdLst",
                "p:sldIdLst",
                "p:sldSz",
                "p:notesSz",
                "p:defaultTextStyle",
            ],
        ),
    ];
    for node in node.all() {
        let Some((_, order)) = IN_ORDER.iter().find(|(name, _)| *name == node.name) else {
            continue;
        };
        let place = |child: &Node| {
            // Fields and new lines stand among the texts.
            let name = match &*child.name {
                "a:fld" | "a:br" => "a:r",
                name => name,
            };
            order.iter().position(|it| *it == name)
        };
        let places: Vec<_> = node.children.iter().map(place).collect();
        if places.contains(&None) || !places.is_sorted() {
            faults.push(format!("the parts of {} are in a wrong order", node.name));
        }
    }
}

/// The published description lets much of this be left out, and the app then repairs the file.
fn theme(theme: &Node, faults: &mut Vec<String>) {
    const COLORS: [&str; 12] = [
        "a:dk1",
        "a:lt1",
        "a:dk2",
        "a:lt2",
        "a:accent1",
        "a:accent2",
        "a:accent3",
        "a:accent4",
        "a:accent5",
        "a:accent6",
        "a:hlink",
        "a:folHlink",
    ];
    let parts = ["a:clrScheme", "a:fontScheme", "a:fmtScheme"];
    let parts = parts.map(|name| theme.at(&["a:themeElements", name]));
    let [Some(colors), Some(fonts), Some(shapes)] = parts else {
        faults.push("the theme lacks a part".into());
        return;
    };
    for part in [theme, colors, fonts, shapes] {
        if part.get("name").is_none_or(str::is_empty) {
            faults.push(format!("{} has no name", part.name));
        }
    }
    if !colors.children.iter().map(|it| &*it.name).eq(COLORS) {
        faults.push("the theme lacks a color".into());
    }
    for font in ["a:majorFont", "a:minorFont"] {
        let has = |tag: &str| {
            fonts
                .at(&[font, tag])
                .is_some_and(|it| it.get("typeface").is_some())
        };
        if !["a:latin", "a:ea", "a:cs"].into_iter().all(has) {
            faults.push(format!("{font} lacks one of its three fonts"));
        }
    }
    for list in [
        "a:fillStyleLst",
        "a:lnStyleLst",
        "a:effectStyleLst",
        "a:bgFillStyleLst",
    ] {
        if shapes.child(list).is_none_or(|it| it.children.len() != 3) {
            faults.push(format!("{list} does not have three"));
        }
    }
    for line in shapes.named("a:ln") {
        if ["w", "cap", "cmpd", "algn"]
            .iter()
            .any(|key| line.get(key).is_none())
        {
            faults.push("a line of the theme lacks something".into());
        }
    }
}
