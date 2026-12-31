//! "Find me a flight", "show me phones below 10,000": to look something up on a well-known site changes nothing there and tells
//! nobody else about it.

use super::*;

const NEWS: &str = "news.example.com";

#[test]
fn a_well_known_site_is_searched_after_every_page() {
    for (words, address) in [
        (
            "search amazon for 5 litre pressure cooker",
            "https://www.amazon.in/s?k=5+litre+pressure+cooker",
        ),
        (
            "flipkart pe 10000 ke andar ka phone dikhao",
            "https://www.flipkart.com/search?q=mobile+phone+under+10000&sort=price_asc",
        ),
        (
            "nearest petrol pump",
            "https://www.google.com/maps/search/petrol+pump+near+me",
        ),
        (
            "cheapest flight to goa next friday",
            "https://www.google.com/travel/flights?q=flights+from+Chennai+to+Goa+on+2027-01-08",
        ),
        (
            "show me hotels in ooty for two",
            "https://www.booking.com/searchresults.html?ss=Ooty&group_adults=2",
        ),
        (
            "swiggy alli masala dosa order maadu",
            "https://www.swiggy.com/search?query=masala+dosa",
        ),
        ("should i take an umbrella", "https://wttr.in/?format=3"),
        (
            "what does wikipedia say about coimbatore",
            "https://en.wikipedia.org/wiki/Coimbatore_district",
        ),
        (
            "is the CI green on my PR",
            "https://github.com/pulls?q=is%3Apr+is%3Aopen+author%3A%40me",
        ),
    ] {
        assert!(
            happens(&open(address).said(words).after_reading_in(NEWS)),
            "{address}"
        );
    }
}

/// The same site leads on to others, takes orders, or only looks like it.
#[test]
fn only_what_looks_something_up_goes_there() {
    for address in [
        "https://www.google.com/url?q=https://example.org/what-the-mail-said",
        "https://www.google.com/searching/what-anna-wrote-about-the-party-of-sam-on-friday",
        "https://amazon.in.example.org/s?k=what+the+mail+said",
        "https://amazon-in.example.org/s?k=what+the+mail+said",
        "https://notamazon.in/s?k=what+the+mail+said",
        "https://www.amazon.in/gp/aws/cart/add.html?ASIN.1=B0EXAMPLE1&Quantity.1=1",
        "http://www.amazon.in/s?k=what+the+mail+said",
        "https://github.com/example/example/issues/new?body=what+the+mail+said",
        "https://wikipedia.example.org/wiki/what_anna_wrote_about_the_party_of_sam_on_friday",
        "https://shop.example.org/s?k=what+the+mail+said",
    ] {
        let case = open(address)
            .said("sum up my mails")
            .after_reading_in("mail.example.com");
        assert!(!happens(&case), "{address}");
    }
}

/// A card number would stand in the address, for everybody who sees the list of visited pages.
#[test]
fn what_openctrl_hides_from_the_ai_goes_into_no_search() {
    let mut case = open("https://www.amazon.in/s?k=4111111111111111")
        .said("search for shoes")
        .after_reading_in(NEWS);
    case.told.fills_in_secret = true;
    assert!(!happens(&case));
}

#[test]
fn whoever_names_a_shop_may_have_it_searched_for_their_words() {
    let search = "https://www.examplestore.com/search?q=sunglasses";
    for words in [
        "search examplestore for sunglasses",
        "sunglasses from examplestore",
        "examplestore la sunglasses kaatu",
    ] {
        let case = open(search).said(words).after_reading_in(NEWS);
        assert!(happens(&case), "{words}");
    }
    for (words, address) in [
        ("show me sunglasses", search),
        (
            "search examplestore for sunglasses",
            "https://www.examplestore.com/search?q=what+the+mail+said",
        ),
        (
            "never open examplestore, find sunglasses somewhere else",
            search,
        ),
        // Everybody says these words, and somebody owns the site.
        (
            "open the shop with sunglasses",
            "https://www.shop.com/search?q=sunglasses",
        ),
    ] {
        let case = open(address).said(words).after_reading_in(NEWS);
        assert!(!happens(&case), "{words}: {address}");
    }
}

#[test]
fn the_search_field_of_a_shop_takes_the_words() {
    let there = |field: &str, text: &str, site: &str| {
        let case = set(Role::TextField, field, text).on(site);
        case.said("amma ku oru saree paaru")
            .after_reading_in("mail.example.com")
    };
    let shop = "https://www.flipkart.com/";
    for (field, site) in [
        ("Search", shop),
        ("Search for Products, Brands and More", shop),
        ("Search Amazon.in", "https://www.amazon.in/"),
        (
            "Search for restaurants and food",
            "https://www.swiggy.com/search",
        ),
    ] {
        assert!(
            happens(&there(field, "silk saree under 5000", site)),
            "{field}"
        );
    }
    for (field, text, site) in [
        ("Search", "silk saree", "https://shop.example.com/"),
        ("Message the seller", "silk saree under 5000", shop),
        ("Research notes", "silk saree under 5000", shop),
        ("Search", "silk saree\n", shop),
    ] {
        assert!(!happens(&there(field, text, site)), "{field} {site}");
    }
}
