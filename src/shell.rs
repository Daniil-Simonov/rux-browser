use crate::{
    engine::{self, Result},
    events::{Event, Proxy, post},
};
use std::borrow::Cow;
use tao::window::Window;
use wry::{NewWindowResponse, WebContext, WebView, WebViewBuilderExtWindows, http::Response};

const DOCUMENT: &str = "https://rux.localhost/";
const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

pub fn create(window: &Window, context: &mut WebContext, proxy: &Proxy) -> Result<WebView> {
    let events = proxy.clone();
    let shell = engine::base(context)
        .with_https_scheme(true)
        .with_custom_protocol("rux".into(), |_, request| {
            let resource: Option<(&str, &[u8])> = match (request.uri().host(), request.uri().path())
            {
                (Some("localhost"), "/") => Some((
                    "text/html; charset=utf-8",
                    include_bytes!("../ui/shell.html"),
                )),
                (Some("localhost"), "/shell.css") => {
                    Some(("text/css; charset=utf-8", include_bytes!("../ui/shell.css")))
                }
                (Some("localhost"), "/shell.js") => Some((
                    "text/javascript; charset=utf-8",
                    include_bytes!("../ui/shell.js"),
                )),
                (Some("localhost"), "/tabs.js") => Some((
                    "text/javascript; charset=utf-8",
                    include_bytes!("../ui/tabs.js"),
                )),
                (Some("localhost"), "/tabs.css") => {
                    Some(("text/css; charset=utf-8", include_bytes!("../ui/tabs.css")))
                }
                (Some("localhost"), "/themes.css") => Some((
                    "text/css; charset=utf-8",
                    include_bytes!("../ui/themes.css"),
                )),
                _ => None,
            };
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
    Ok(shell)
}
