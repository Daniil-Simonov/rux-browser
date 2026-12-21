use crate::{
    engine::{self, Result},
    events::{Event, Proxy, post},
};
use std::borrow::Cow;
use tao::window::Window;
use wry::{NewWindowResponse, WebContext, WebView, WebViewBuilderExtWindows, http::Response};

const DOCUMENT: &str = "https://rux.localhost/";
const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

fn asset(path: &str) -> Option<(&'static str, &'static [u8])> {
    const JS: &str = "text/javascript; charset=utf-8";
    const CSS: &str = "text/css; charset=utf-8";
    Some(match path {
        "/" => (
            "text/html; charset=utf-8",
            include_bytes!("../ui/shell.html"),
        ),
        "/shell.js" => (JS, include_bytes!("../ui/shell.js")),
        "/tabs.js" => (JS, include_bytes!("../ui/tabs.js")),
        "/dashboard.js" => (JS, include_bytes!("../ui/dashboard.js")),
        "/shell.css" => (CSS, include_bytes!("../ui/shell.css")),
        "/tabs.css" => (CSS, include_bytes!("../ui/tabs.css")),
        "/themes.css" => (CSS, include_bytes!("../ui/themes.css")),
        "/dashboard.css" => (CSS, include_bytes!("../ui/dashboard.css")),
        "/commands.js" => (JS, include_bytes!("../ui/commands.js")),
        "/commands.css" => (CSS, include_bytes!("../ui/commands.css")),
        "/themes.js" => (JS, include_bytes!("../ui/themes.js")),
        "/widgets.js" => (JS, include_bytes!("../ui/widgets.js")),
        "/spaces.js" => (JS, include_bytes!("../ui/spaces.js")),
        "/spaces.css" => (CSS, include_bytes!("../ui/spaces.css")),
        "/options.js" => (JS, include_bytes!("../ui/options.js")),
        "/options.css" => (CSS, include_bytes!("../ui/options.css")),
        "/split.js" => (JS, include_bytes!("../ui/split.js")),
        _ => return None,
    })
}

pub fn create(window: &Window, context: &mut WebContext, proxy: &Proxy) -> Result<WebView> {
    let events = proxy.clone();
    let shell = engine::base(context)
        .with_https_scheme(true)
        .with_custom_protocol("rux".into(), |_, request| {
            let resource = (request.uri().host() == Some("localhost"))
                .then(|| asset(request.uri().path()))
                .flatten();
            let (kind, bytes) = resource.unwrap_or(("text/plain", b""));
            Response::builder()
                .status(if resource.is_some() { 200 } else { 404 })
                .header("Content-Type", kind)
                .header("Content-Security-Policy", CSP)
                .header("X-Content-Type-Options", "nosniff")
                .header("Cache-Control", "no-store")
                .body(Cow::Borrowed(bytes))
                .expect("static response headers")
        })
        .with_navigation_handler(|address| address == DOCUMENT)
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_download_started_handler(|_, _| false)
        .with_hotkeys_zoom(false)
        .with_ipc_handler(move |request| {
            if request.uri() == DOCUMENT
                && request.body().len() <= 65536
                && let Ok(command) = serde_json::from_str(request.body())
            {
                post(&events, Event::Command(command));
            }
        })
        .with_url("rux://localhost/")
        .build_as_child(window)?;
    engine::shortcuts(&shell, proxy)?;
    let failed = proxy.clone();
    engine::on_failure(&shell, move |engine| {
        post(&failed, Event::ShellLost(engine))
    })?;
    Ok(shell)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_embedded_shell_assets_are_served() {
        for path in [
            "/",
            "/shell.js",
            "/commands.js",
            "/themes.js",
            "/widgets.js",
            "/dashboard.js",
            "/tabs.js",
            "/shell.css",
            "/dashboard.css",
            "/commands.css",
            "/themes.css",
            "/tabs.css",
            "/options.js",
            "/options.css",
        ] {
            assert!(!asset(path).unwrap().1.is_empty());
        }
        for path in [
            "/../Cargo.toml",
            "/RuxData/settings.sqlite3",
            "/shell.js/..",
            "/unknown",
        ] {
            assert!(asset(path).is_none());
        }
    }
}
