use crate::{
    engine::{self, Result},
    events::{Event, Proxy, post},
};
use std::{borrow::Cow, path::Path};
use tao::window::Window;
use wry::{NewWindowResponse, WebContext, WebView, WebViewBuilderExtWindows, http::Response};

const DOCUMENT: &str = "https://rux.localhost/";
/// The menu and suggestions, a small view above the page.
const POPUP: &str = "https://rux.localhost/popup.html";
const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data:; media-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

fn asset(path: &str) -> Option<(&'static str, &'static [u8])> {
    const JS: &str = "text/javascript; charset=utf-8";
    const CSS: &str = "text/css; charset=utf-8";
    Some(match path {
        "/" => (
            "text/html; charset=utf-8",
            include_bytes!("../ui/shell.html"),
        ),
        "/popup.html" => (
            "text/html; charset=utf-8",
            include_bytes!("../ui/popup.html"),
        ),
        "/style.css" => (CSS, include_bytes!("../ui/style.css")),
        "/shell.js" => (JS, include_bytes!("../ui/shell.js")),
        "/tabs.js" => (JS, include_bytes!("../ui/tabs.js")),
        "/dashboard.js" => (JS, include_bytes!("../ui/dashboard.js")),
        "/commands.js" => (JS, include_bytes!("../ui/commands.js")),
        "/themes.js" => (JS, include_bytes!("../ui/themes.js")),
        "/widgets.js" => (JS, include_bytes!("../ui/widgets.js")),
        "/spaces.js" => (JS, include_bytes!("../ui/spaces.js")),
        "/options.js" => (JS, include_bytes!("../ui/options.js")),
        "/split.js" => (JS, include_bytes!("../ui/split.js")),
        "/icons.js" => (JS, include_bytes!("../ui/icons.js")),
        "/suggest.js" => (JS, include_bytes!("../ui/suggest.js")),
        "/scenes.js" => (JS, include_bytes!("../ui/scenes.js")),
        "/extensions.js" => (JS, include_bytes!("../ui/extensions.js")),
        "/hold.js" => (JS, include_bytes!("../ui/hold.js")),
        "/guard.js" => (JS, include_bytes!("../ui/guard.js")),
        "/permissions.js" => (JS, include_bytes!("../ui/permissions.js")),
        "/popup.js" => (JS, include_bytes!("../ui/popup.js")),
        _ => return None,
    })
}

fn view(
    window: &Window,
    context: &mut WebContext,
    proxy: &Proxy,
    root: &Path,
    document: &'static str,
) -> Result<WebView> {
    let events = proxy.clone();
    let root = root.to_owned();
    let view = engine::base(context)
        .with_https_scheme(true)
        .with_custom_protocol("rux".into(), move |_, request| {
            let path = request.uri().path();
            let mut range = None;
            let resource = if request.uri().host() != Some("localhost") {
                None
            } else if path == "/wallpaper" {
                let asked = request.headers().get("Range").and_then(|r| r.to_str().ok());
                crate::wallpaper::read(&root, asked).map(|part| {
                    range = part.range;
                    (part.kind, Cow::Owned(part.data))
                })
            } else {
                asset(path).map(|(kind, data)| (kind, Cow::Borrowed(data)))
            };
            let found = resource.is_some();
            let (kind, bytes) = resource.unwrap_or(("text/plain", Cow::Borrowed(b"")));
            let status = match (found, &range) {
                (false, _) => 404,
                (true, None) => 200,
                (true, Some(_)) => 206,
            };
            let mut response = Response::builder();
            if let Some(range) = range {
                response = response.header("Content-Range", range);
            }
            response
                .status(status)
                .header("Accept-Ranges", "bytes")
                .header("Content-Type", kind)
                .header("Content-Security-Policy", CSP)
                .header("X-Content-Type-Options", "nosniff")
                .header("Cache-Control", "no-store")
                .body(bytes)
                .expect("static response headers")
        })
        .with_navigation_handler(move |address| address == document)
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_download_started_handler(|_, _| false)
        .with_hotkeys_zoom(false)
        .with_ipc_handler(move |request| {
            if request.uri() == document
                && request.body().len() <= 65536
                && let Ok(command) = serde_json::from_str(request.body())
            {
                post(&events, Event::Command(command));
            }
        })
        .build_as_child(window)?;
    engine::shortcuts(&view, proxy)?;
    Ok(view)
}

pub fn create(
    window: &Window,
    context: &mut WebContext,
    proxy: &Proxy,
    root: &Path,
) -> Result<WebView> {
    let shell = view(window, context, proxy, root, DOCUMENT)?;
    engine::draggable(&shell)?;
    let failed = proxy.clone();
    engine::on_failure(&shell, move |engine| {
        post(&failed, Event::ShellLost(engine))
    })?;
    shell.load_url(DOCUMENT)?;
    Ok(shell)
}

pub fn popup(
    window: &Window,
    context: &mut WebContext,
    proxy: &Proxy,
    root: &Path,
) -> Result<WebView> {
    let popup = view(window, context, proxy, root, POPUP)?;
    popup.set_visible(false)?;
    let failed = proxy.clone();
    engine::on_failure(&popup, move |engine| {
        // The panel shares this engine and restores both views after its failure.
        if !engine {
            post(&failed, Event::PopupLost);
        }
    })?;
    popup.load_url(POPUP)?;
    Ok(popup)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_embedded_shell_assets_are_served() {
        for path in [
            "/",
            "/shell.js",
            "/tabs.js",
            "/dashboard.js",
            "/commands.js",
            "/themes.js",
            "/widgets.js",
            "/spaces.js",
            "/options.js",
            "/split.js",
            "/icons.js",
            "/suggest.js",
            "/popup.js",
            "/scenes.js",
            "/extensions.js",
            "/popup.html",
            "/style.css",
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
