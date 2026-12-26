use serde::{Deserialize, Serialize};
use url::{Host, Url};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Search {
    DuckDuckGo,
    Google,
    Bing,
}
impl Search {
    pub fn name(self) -> &'static str {
        match self {
            Self::DuckDuckGo => "DuckDuckGo",
            Self::Google => "Google",
            Self::Bing => "Bing",
        }
    }
    fn endpoint(self) -> &'static str {
        match self {
            Self::DuckDuckGo => "https://duckduckgo.com/",
            Self::Google => "https://www.google.com/search",
            Self::Bing => "https://www.bing.com/search",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddressError {
    Empty,
    Invalid,
    Scheme,
}

pub fn allowed(address: &str) -> bool {
    Url::parse(address).is_ok_and(|url| {
        matches!(url.scheme(), "https" | "http")
            && url.has_host()
            && url.username().is_empty()
            && url.password().is_none()
    })
}

/// The host with an unusual port, the same as `URL.host` in the panel.
pub fn site(address: &str) -> Option<String> {
    let url = Url::parse(address).ok()?;
    let host = url.host_str()?;
    Some(match url.port() {
        Some(port) => format!("{host}:{port}"),
        None => host.into(),
    })
}

/// A page translated by Google. The service opens the address itself, so local pages do not work.
pub fn translate_page(address: &str, language: &str) -> Option<Url> {
    let url = Url::parse(address)
        .ok()
        .filter(|url| allowed(url.as_str()))?;
    match url.host()? {
        Host::Domain(name)
            if name.contains('.') && !name.ends_with(".localhost") && !name.ends_with(".local") => {
        }
        _ => return None,
    }
    Url::parse_with_params(
        "https://translate.google.com/translate",
        &[("sl", "auto"), ("tl", language), ("u", url.as_str())],
    )
    .ok()
}

pub fn translate_text(text: &str, language: &str) -> Option<Url> {
    // Longer addresses are refused by the service.
    let text: String = text.trim().chars().take(1500).collect();
    if text.is_empty() {
        return None;
    }
    Url::parse_with_params(
        "https://translate.google.com/",
        &[
            ("sl", "auto"),
            ("tl", language),
            ("op", "translate"),
            ("text", &text),
        ],
    )
    .ok()
}

/// Schemes that are an address even though Rux never opens them.
/// Reporting them keeps local paths and scripts away from the search engine.
const FOREIGN: [&str; 10] = [
    "about",
    "blob",
    "chrome",
    "data",
    "edge",
    "file",
    "javascript",
    "mailto",
    "vbscript",
    "view-source",
];

/// Opens addresses and turns everything else into a search.
pub fn resolve(input: &str, engine: Search) -> Result<Url, AddressError> {
    let value = input.trim();
    if value.is_empty() {
        return Err(AddressError::Empty);
    }
    if value.len() > 8192 || value.chars().any(char::is_control) {
        return Err(AddressError::Invalid);
    }
    let lower = value.to_ascii_lowercase();
    if lower.starts_with("https:") || lower.starts_with("http:") {
        return Url::parse(value)
            .ok()
            .filter(|url| allowed(url.as_str()))
            .ok_or(AddressError::Invalid);
    }
    let bytes = value.as_bytes();
    let drive =
        bytes.len() > 2 && bytes[0].is_ascii_alphabetic() && matches!(&bytes[1..3], b":\\" | b":/");
    let scheme = lower.split(':').next().unwrap_or_default();
    if drive
        || value.starts_with("//")
        || value.starts_with("\\\\")
        || (scheme.len() < lower.len() && FOREIGN.contains(&scheme))
    {
        return Err(AddressError::Scheme);
    }
    if !value.chars().any(char::is_whitespace) {
        if value[scheme.len()..].starts_with("://") && Url::parse(value).is_ok() {
            return Err(AddressError::Scheme);
        }
        let authority = value.split(['/', '?', '#']).next().unwrap_or_default();
        if let Some((login, _)) = authority.rsplit_once('@') {
            // Never send something that looks like a password to a search engine.
            if login.contains(':') {
                return Err(AddressError::Invalid);
            }
        } else if let Some(url) = host_address(value, authority) {
            return Ok(url);
        }
    }
    Url::parse_with_params(engine.endpoint(), &[("q", value)]).map_err(|_| AddressError::Invalid)
}

fn host_address(value: &str, authority: &str) -> Option<Url> {
    let name = authority.split(':').next().unwrap_or_default();
    if value.contains('\\')
        || !(name.contains('.')
            || name.eq_ignore_ascii_case("localhost")
            || authority.starts_with('['))
    {
        return None;
    }
    let url = Url::parse(&format!("https://{value}")).ok()?;
    let local = match url.host()? {
        // "3.14" is a number, not the address 3.0.0.14.
        Host::Ipv4(_) if name.matches('.').count() != 3 => return None,
        Host::Ipv4(_) | Host::Ipv6(_) => true,
        Host::Domain(host) => host == "localhost" || host.ends_with(".localhost"),
    };
    // Development servers and routers rarely have a certificate.
    let url = if local {
        Url::parse(&format!("http://{value}")).ok()?
    } else {
        url
    };
    allowed(url.as_str()).then_some(url)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn translation_keeps_local_pages_and_foreign_schemes_away() {
        let url = translate_page("https://example.org/a?b=1&c=2", "ru").unwrap();
        assert_eq!(
            url.query_pairs().last().unwrap().1,
            "https://example.org/a?b=1&c=2"
        );
        for local in [
            "http://localhost:3000/",
            "http://127.0.0.1/",
            "http://[::1]/",
            "http://printer.local/",
            "http://router/",
            "file:///C:/a.txt",
            "",
        ] {
            assert!(translate_page(local, "ru").is_none(), "{local}");
        }
        assert!(translate_text("  ", "ru").is_none());
        let long = translate_text(&"я&".repeat(2000), "ru").unwrap();
        assert_eq!(long.query_pairs().last().unwrap().1.chars().count(), 1500);
    }
    #[test]
    fn address_and_port() {
        for (input, expected) in [
            ("example.org", "https://example.org/"),
            ("localhost:8080/a", "http://localhost:8080/a"),
            ("[::1]:8000", "http://[::1]:8000/"),
            (
                "localhost:3000/?u=http://a.org",
                "http://localhost:3000/?u=http://a.org",
            ),
            ("localhost:443", "http://localhost:443/"),
            ("192.168.0.1", "http://192.168.0.1/"),
            ("app.localhost:3000", "http://app.localhost:3000/"),
            ("https://localhost/", "https://localhost/"),
            (
                "example.org:8443/a?b=c:d",
                "https://example.org:8443/a?b=c:d",
            ),
            ("пример.рф", "https://xn--e1afmkfd.xn--p1ai/"),
            (" HTTP://Example.org ", "http://example.org/"),
        ] {
            assert_eq!(
                resolve(input, Search::DuckDuckGo).unwrap().as_str(),
                expected
            );
        }
    }

    #[test]
    fn search_is_encoded_once() {
        let value = "язык Rust & C++ #1";
        let result = resolve(value, Search::Google).unwrap();
        assert_eq!(result.host_str(), Some("www.google.com"));
        assert_eq!(result.query_pairs().next().unwrap().1, value);
        assert!(result.fragment().is_none());
    }

    #[test]
    fn text_with_address_characters_is_a_search() {
        for value in [
            "site:example.com rust",
            "site:example.com",
            "rust: ошибка",
            "user@mail.com",
            r"a\b",
            r"путь C:\Windows",
            "1+1=2.5",
            "3.14",
            "что такое 3.14?",
            "std::fs",
            "C++",
        ] {
            let url = resolve(value, Search::Bing).unwrap_or_else(|e| panic!("{value}: {e:?}"));
            assert_eq!(url.host_str(), Some("www.bing.com"), "{value}");
            assert_eq!(url.query_pairs().next().unwrap().1, value);
        }
    }

    #[test]
    fn blocks_local_schemes_and_credentials() {
        for address in [
            "file:///C:/Windows",
            "javascript:alert(1)",
            "data:text/html,test",
            "mailto:a@b",
            "https://name:secret@example.com",
            "name:secret@example.com",
            "name:secret@example.com/path",
            "ftp://example.com/",
            "FILE:///C:/a b.txt",
            r"\\server\share",
            "//example.com",
            "C:/file",
            "https://",
            "C:\\file",
            "about:blank",
            "",
        ] {
            assert!(resolve(address, Search::Bing).is_err(), "{address}");
            assert!(!allowed(address));
        }
    }
}
