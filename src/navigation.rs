use serde::{Deserialize, Serialize};
use url::Url;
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

pub fn resolve(input: &str, engine: Search) -> Result<Url, AddressError> {
    let value = input.trim();
    if value.is_empty() {
        return Err(AddressError::Empty);
    }
    if value.len() > 8192 || value.chars().any(char::is_control) || value.contains('\\') {
        return Err(AddressError::Invalid);
    }
    let lower = value.to_ascii_lowercase();
    let explicit = lower.starts_with("https:") || lower.starts_with("http:");
    let authority = value.split(['/', '?', '#']).next().unwrap_or_default();
    let host = authority.split(':').next().unwrap_or_default();
    let host_like = !value.chars().any(char::is_whitespace)
        && (host.contains('.')
            || host.eq_ignore_ascii_case("localhost")
            || authority.starts_with('['));
    if explicit || host_like {
        let candidate = if explicit {
            value.to_owned()
        } else {
            format!("https://{value}")
        };
        let url = Url::parse(&candidate).map_err(|_| AddressError::Invalid)?;
        return allowed(url.as_str())
            .then_some(url)
            .ok_or(AddressError::Invalid);
    }
    if Url::parse(value).is_ok() || value.starts_with("//") {
        return Err(AddressError::Scheme);
    }
    Url::parse_with_params(engine.endpoint(), &[("q", value)]).map_err(|_| AddressError::Invalid)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn address_and_port() {
        for (input, expected) in [
            ("example.org", "https://example.org/"),
            ("localhost:8080/a", "https://localhost:8080/a"),
            ("[::1]:8000", "https://[::1]:8000/"),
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
    fn blocks_local_schemes_and_credentials() {
        for address in [
            "file:///C:/Windows",
            "javascript:alert(1)",
            "data:text/html,test",
            "mailto:a@b",
            "https://name:secret@example.com",
            "C:\\file",
            "about:blank",
            "",
        ] {
            assert!(resolve(address, Search::Bing).is_err(), "{address}");
            assert!(!allowed(address));
        }
    }
}
