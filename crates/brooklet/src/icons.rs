//! Optional merchant logos, off unless you turn on "Merchant logos" (Settings > General, or the Columns menu).
//! Each entry is (pattern in the description, the merchant's own website). When the option is on, the page
//! loads that site's icon (https://<site>/favicon.ico) straight from the merchant, so the merchant's server
//! sees an icon request from this computer; nothing about your transactions is sent.
//! Only sites checked to serve an icon at that address are listed. Add well-known merchants in the same form.
//!
//! Your own merchants: put a logos.json file in the data folder, in the form
//!   { "text in the description": "www.the-merchant.com" }
//! The text is matched without regard to capitals, and your entries are tried before the list below.

use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

use crate::js;
use crate::jsre::re;

// The last few are sites that keep their icon somewhere other than /favicon.ico: the address their own
// home page declares.
const ICONS: &[(&str, &str)] = &[
    (r#"wealthsimple"#, "www.wealthsimple.com"),
    (r#"dollarama"#, "www.dollarama.com"),
    (r#"costco"#, "www.costco.ca"),
    (r#"walmart"#, "www.walmart.ca"),
    (r#"\biga\b"#, "www.iga.net"),
    (r#"bulk barn"#, "www.bulkbarn.ca"),
    (r#"starbucks"#, "www.starbucks.ca"),
    (r#"canadian tire"#, "www.canadiantire.ca"),
    (r#"home depot"#, "www.homedepot.ca"),
    (r#"ikea"#, "www.ikea.com"),
    (r#"best buy"#, "www.bestbuy.ca"),
    (r#"apple\.com|apple store|icloud"#, "www.apple.com"),
    (r#"google play|google ?\*|google one"#, "play.google.com"),
    (r#"youtube"#, "www.youtube.com"),
    (r#"netflix"#, "www.netflix.com"),
    (r#"spotify"#, "www.spotify.com"),
    (r#"amazon|amzn"#, "www.amazon.ca"),
    (r#"cineplex"#, "www.cineplex.com"),
    (r#"ubisoft"#, "www.ubisoft.com"),
    (r#"virgin plus"#, "www.virginplus.ca"),
    (r#"videotron|vid[ée]otron"#, "www.videotron.com"),
    (r#"\bbell\b"#, "www.bell.ca"),
    (r#"hydro-?qu[ée]bec"#, "www.hydroquebec.com"),
    (r#"\brbc\b"#, "www.rbcroyalbank.com"),
    (r#"\bcibc\b"#, "www.cibc.com"),
    (r#"\buber\b"#, "www.uber.com"),
    (r#"air canada"#, "www.aircanada.com"),
    (r#"airbnb"#, "www.airbnb.ca"),
    (
        r#"super ?c\b"#,
        "https://www.superc.ca/images/main/favicon/superc/apple-touch-icon-57x57.png",
    ),
    (r#"tesla"#, "www.tesla.com"),
    (
        r#"tim hortons"#,
        "https://www.timhortons.ca/assets/th/favicon.ico",
    ),
    (
        r#"impark"#,
        "https://impark.com/wp-content/uploads/2018/05/cropped-favicon-impark-p-512x512-32x32.png",
    ),
    (
        r#"canada life"#,
        "https://www.canadalife.com/content/dam/canadalife/favicons/favicon-32x32.png",
    ),
    (
        r#"giant tiger"#,
        "https://www.gianttiger.com/cdn/shop/files/favicon.png?crop=center&height=32&v=1664396633&width=32",
    ),
    (
        r#"desjardins"#,
        "https://www.desjardins.com/etc.clientlibs/dcom/clientlibs/clientlib-base/resources/favicon.ico",
    ),
    (
        r#"interac"#,
        "https://www.interac.ca/wp-content/smush-webp/2023/01/cropped-Interac_Two-Colour_RGB-favicon512x512-32x32.png.webp",
    ),
];

static COMPILED: LazyLock<Vec<(Regex, &'static str)>> = LazyLock::new(|| {
    ICONS
        .iter()
        .map(|(pattern, site)| (re(pattern, ""), *site))
        .collect()
});
static FULL: LazyLock<Regex> = LazyLock::new(|| re(r#"^https:\/\/[^\s"'<>]+$"#, ""));
static SITE: LazyLock<Regex> = LazyLock::new(|| re(r"^[a-z0-9.-]+\.[a-z]{2,}$", "i"));

fn address(site: &str) -> Option<String> {
    if FULL.is_match(site) {
        Some(site.to_string())
    } else if SITE.is_match(site) {
        Some(format!("https://{site}/favicon.ico"))
    } else {
        None
    }
}

/// own: the person's logos.json, { "text in the description": "site" }.
pub fn icon_for(text: &str, own: Option<&Value>) -> Option<String> {
    let s = text.to_lowercase();
    if let Some(own) = own.and_then(Value::as_object) {
        for (key, site) in own.iter().take(500) {
            let find = key.to_lowercase();
            let find = js::trim(&find);
            if js::len(find) >= 2
                && s.contains(find)
                && let Some(site) = site.as_str()
                && let Some(at) = address(js::trim(site))
            {
                return Some(at);
            }
        }
    }
    COMPILED
        .iter()
        .find(|(pattern, _)| pattern.is_match(&s))
        .and_then(|(_, site)| address(site))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn known_merchants_get_their_sites_icon() {
        assert_eq!(
            icon_for("Dollarama 0044 - Purchase Dollarama 0044", None).as_deref(),
            Some("https://www.dollarama.com/favicon.ico")
        );
        assert_eq!(
            icon_for("TIM HORTONS #12", None).as_deref(),
            Some("https://www.timhortons.ca/assets/th/favicon.ico")
        );
        assert_eq!(icon_for("Corner Shop 77", None), None);
    }

    #[test]
    fn a_persons_own_entries_come_first_and_must_be_web_addresses() {
        let own = json!({ "CORNER SHOP 77": "www.example.com", "dollarama": "javascript:alert(1)", "x": "www.too-short.com" });
        assert_eq!(
            icon_for("Corner Shop 77", Some(&own)).as_deref(),
            Some("https://www.example.com/favicon.ico")
        );
        assert_eq!(
            icon_for("Dollarama", Some(&own)).as_deref(),
            Some("https://www.dollarama.com/favicon.ico")
        );
        assert_eq!(icon_for("x marks", Some(&own)), None);
    }
}
