//! Blocks advertising and tracking. The rules come from public filter lists,
//! the matching is done by the engine of the Brave browser.
use crate::{
    engine::Result,
    events::{Event, Proxy, post},
    navigation,
    tabs::Id,
    update,
};
use adblock::{Engine, FilterSet, lists::ParseOptions, request::Request};
use serde::Serialize;
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    fs,
    path::Path,
    rc::Rc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::core::{HSTRING, Interface, PCWSTR, PWSTR, w};
use wry::{WebView, WebViewExtWindows};

/// The last one covers sites in Russian, Ukrainian, Kazakh and Uzbek.
const LISTS: [(&str, &str); 3] = [
    ("easylist.txt", "https://easylist.to/easylist/easylist.txt"),
    (
        "easyprivacy.txt",
        "https://easylist.to/easylist/easyprivacy.txt",
    ),
    (
        "ruadlist.txt",
        "https://easylist-downloads.adblockplus.org/advblock.txt",
    ),
];
/// Parsed rules, so that the next start does not parse the lists again.
const CACHE: &str = "rules.dat";
const LIMIT: usize = 16 << 20;
/// A shorter answer is an error page, not a list.
const SHORTEST: usize = 20_000;
/// The lists ask not to be loaded more often.
const AGE: Duration = Duration::from_secs(4 * 24 * 60 * 60);
/// Names of classes and ids taken from one page.
const NAMES: usize = 20_000;

/// Rules ready for use and the time of the oldest list, in seconds since 1970.
pub struct Rules {
    engine: Engine,
    pub updated: u64,
    /// Some list could not be loaded or is out of date.
    pub incomplete: bool,
}

impl std::fmt::Debug for Rules {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Rules({})", self.updated)
    }
}

/// Shared by the window and the handlers of its pages.
#[derive(Default)]
pub struct Guard {
    engine: RefCell<Option<Engine>>,
    /// Sites where the user turned the protection off.
    off: RefCell<Vec<String>>,
    counts: RefCell<HashMap<Id, u32>>,
    /// The window already knows that the numbers have changed.
    told: Cell<bool>,
}

#[derive(Serialize)]
pub struct View {
    site: String,
    off: bool,
    /// The protection is off everywhere.
    all: bool,
    count: u32,
    pub open: bool,
}

/// The site an exception is made for.
pub fn site(address: &str) -> Option<String> {
    let url = url::Url::parse(address)
        .ok()
        .filter(|_| navigation::allowed(address))?;
    let host = url.host_str()?;
    Some(host.strip_prefix("www.").unwrap_or(host).to_owned())
}

fn covers(exception: &str, site: &str) -> bool {
    site.strip_suffix(exception)
        .is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
}

fn modified(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).ok()?.modified().ok()
}

fn seconds(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs())
}

/// Times of the saved lists, `None` for a missing one.
fn times(folder: &Path) -> [Option<SystemTime>; LISTS.len()] {
    LISTS.map(|(name, _)| modified(&folder.join(name)))
}

fn stale(time: Option<SystemTime>) -> bool {
    time.is_none_or(|time| time.elapsed().is_ok_and(|age| age > AGE))
}

fn describe(engine: Engine, folder: &Path) -> Rules {
    let times = times(folder);
    Rules {
        engine,
        updated: times
            .iter()
            .flatten()
            .min()
            .map_or(0, |time| seconds(*time)),
        incomplete: times.into_iter().any(stale),
    }
}

/// Rules prepared by an earlier start. Quick enough to be read before the first page opens.
pub fn saved(folder: &Path) -> Option<Rules> {
    let path = folder.join(CACHE);
    let time = modified(&path)?;
    if times(folder).into_iter().flatten().any(|list| list > time) {
        return None;
    }
    let mut engine = Engine::new_with_filter_set(FilterSet::new(false));
    // The data is checked inside. Another version of the engine refuses it.
    engine.deserialize(&fs::read(path).ok()?).ok()?;
    Some(describe(engine, folder))
}

/// A half-written file must never replace a good one.
fn write(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let part = path.with_extension("part");
    fs::write(&part, data)?;
    fs::rename(part, path)
}

fn is_list(data: &[u8]) -> bool {
    data.len() >= SHORTEST && data.starts_with(b"[Adblock") && std::str::from_utf8(data).is_ok()
}

/// Loads missing and old lists, or all of them, and prepares the rules. Takes a while.
pub fn refresh(folder: &Path, all: bool) -> Option<Rules> {
    fs::create_dir_all(folder).ok()?;
    for (name, address) in LISTS {
        let path = folder.join(name);
        if all || stale(modified(&path)) {
            // A failure leaves the previous list in use.
            if let Ok(data) = update::get(address, LIMIT)
                && is_list(&data)
            {
                let _ = write(&path, &data);
            }
        }
    }
    let mut set = FilterSet::new(false);
    let mut found = false;
    for (name, _) in LISTS {
        if let Ok(text) = fs::read_to_string(folder.join(name)) {
            set.add_filter_list(text, ParseOptions::default());
            found = true;
        }
    }
    if !found {
        return None;
    }
    let engine = Engine::new_with_filter_set(set);
    let _ = write(&folder.join(CACHE), &engine.serialize());
    Some(describe(engine, folder))
}

impl Guard {
    /// `None` turns the protection off everywhere.
    pub fn set_rules(&self, rules: Option<Rules>) {
        *self.engine.borrow_mut() = rules.map(|rules| rules.engine);
    }

    pub fn set_exceptions(&self, sites: &[String]) {
        *self.off.borrow_mut() = sites.to_vec();
    }

    fn off(&self, site: &str) -> bool {
        self.off.borrow().iter().any(|off| covers(off, site))
    }

    pub fn view(&self, tab: Id, address: &str, all: bool, open: bool) -> Option<View> {
        let site = site(address)?;
        Some(View {
            off: self.off(&site),
            count: self.count(tab),
            site,
            all,
            open,
        })
    }

    pub fn count(&self, tab: Id) -> u32 {
        self.counts.borrow().get(&tab).copied().unwrap_or_default()
    }

    /// The numbers are about to be shown.
    pub fn seen(&self) {
        self.told.set(false);
    }

    pub fn forget(&self, tab: Id) {
        self.counts.borrow_mut().remove(&tab);
    }

    fn blocks(&self, address: &str, page: &str, kind: &str) -> bool {
        let engine = self.engine.borrow();
        let (Some(engine), Some(site)) = (engine.as_ref(), site(page)) else {
            return false;
        };
        !self.off(&site)
            && Request::new(address, page, kind, "get")
                .is_ok_and(|request| engine.check_network_request(&request).should_block())
    }

    /// Tells whether the address is unwanted and counts it.
    fn stops(&self, tab: Id, address: &str, page: &str, kind: &str, proxy: &Proxy) -> bool {
        let stop = self.blocks(address, page, kind);
        if stop {
            *self.counts.borrow_mut().entry(tab).or_default() += 1;
            if !self.told.replace(true) {
                post(proxy, Event::Blocked);
            }
        }
        stop
    }

    /// Windows of advertising open on a click, so the usual protection lets them through.
    pub fn stops_window(
        &self,
        tab: Id,
        address: &str,
        page: &ICoreWebView2,
        proxy: &Proxy,
    ) -> bool {
        source(page).is_ok_and(|page| self.stops(tab, address, &page, "popup", proxy))
    }

    /// What to hide on a page at once, and what must not be hidden by the common rules.
    /// The second part is `None` when the page is free from the common rules.
    fn hidden(&self, page: &str) -> Option<(Vec<String>, Option<Exceptions>)> {
        let engine = self.engine.borrow();
        let engine = engine.as_ref()?;
        if site(page).is_none_or(|site| self.off(&site)) {
            return None;
        }
        let found = engine.url_cosmetic_resources(page);
        Some((
            found.hide_selectors.into_iter().collect(),
            (!found.generichide).then_some(found.exceptions),
        ))
    }

    fn hidden_names(&self, page: &str, names: &str) -> Vec<String> {
        let Some((_, Some(exceptions))) = self.hidden(page) else {
            return Vec::new();
        };
        // The answer comes from the page, so it can be anything.
        let (classes, ids): (Vec<String>, Vec<String>) =
            serde_json::from_str(names).unwrap_or_default();
        let engine = self.engine.borrow();
        engine.as_ref().map_or_else(Vec::new, |engine| {
            engine.hidden_class_id_selectors(
                classes.iter().take(NAMES),
                ids.iter().take(NAMES),
                &exceptions,
            )
        })
    }
}

type Exceptions = std::collections::HashSet<String>;

fn source(page: &ICoreWebView2) -> windows::core::Result<String> {
    let mut raw = PWSTR::null();
    unsafe { page.Source(&mut raw)? };
    Ok(take_pwstr(raw))
}

/// Runs a script on the page. `ExecuteScript` would count as an action of the user
/// and let any page open windows, so this goes another way.
fn run(
    page: &ICoreWebView2,
    script: &str,
    done: impl FnOnce(String) -> windows::core::Result<()> + 'static,
) -> windows::core::Result<()> {
    let call = serde_json::json!({"expression":script,"returnByValue":true,"userGesture":false});
    unsafe {
        page.CallDevToolsProtocolMethod(
            w!("Runtime.evaluate"),
            &HSTRING::from(call.to_string()),
            &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |result, answer| {
                // The page may be gone already.
                if result.is_err() {
                    return Ok(());
                }
                let answer: serde_json::Value = serde_json::from_str(&answer).unwrap_or_default();
                done(
                    answer["result"]["value"]
                        .as_str()
                        .unwrap_or_default()
                        .into(),
                )
            })),
        )
    }
}

/// Hides elements. The page policy does not apply to sheets made this way, and a wrong
/// selector spoils only its own rule.
fn hide(page: &ICoreWebView2, selectors: &[String]) -> windows::core::Result<()> {
    if selectors.is_empty() {
        return Ok(());
    }
    let list = serde_json::json!(selectors);
    let script = format!(
        "(()=>{{const s=new CSSStyleSheet();for(const x of {list})try{{s.insertRule(x+'{{display:none!important}}',s.cssRules.length)}}catch{{}}\
         document.adoptedStyleSheets=[...document.adoptedStyleSheets,s]}})()"
    );
    run(page, &script, |_| Ok(()))
}

/// Common rules are too many for every page. Only those for names used on it are applied.
fn hide_names(guard: &Rc<Guard>, page: &ICoreWebView2) -> windows::core::Result<()> {
    let address = source(page)?;
    if !matches!(guard.hidden(&address), Some((_, Some(_)))) {
        return Ok(());
    }
    let (guard, target) = (guard.clone(), page.clone());
    run(
        page,
        "(()=>{const c=new Set,i=new Set;for(const e of document.querySelectorAll('[class],[id]')){if(c.size+i.size>20000)break;for(const n of e.classList)c.add(n);if(e.id)i.add(String(e.id))}return JSON.stringify([[...c],[...i]])})()",
        // Another page may have opened meanwhile.
        move |names| match source(&target)? {
            now if now == address => hide(&target, &guard.hidden_names(&address, &names)),
            _ => Ok(()),
        },
    )
}

fn kind(context: COREWEBVIEW2_WEB_RESOURCE_CONTEXT) -> &'static str {
    match context {
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT => "script",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE => "image",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET => "stylesheet",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA => "media",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_PING => "ping",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH
        | COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST => "xmlhttprequest",
        _ => "other",
    }
}

/// Puts the page of a tab under protection.
pub fn attach(guard: &Rc<Guard>, view: &WebView, tab: Id, proxy: &Proxy) -> Result<()> {
    let mut token = 0;
    unsafe {
        let core = view.webview();
        let environment = core.cast::<ICoreWebView2_2>()?.Environment()?;
        let filters = core.cast::<ICoreWebView2_22>()?;
        for context in [
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT,
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE,
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET,
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA,
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_PING,
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH,
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST,
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_OTHER,
        ] {
            filters.AddWebResourceRequestedFilterWithRequestSourceKinds(
                w!("*"),
                context,
                COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_DOCUMENT,
            )?;
        }
        let (own, events) = (guard.clone(), proxy.clone());
        core.add_WebResourceRequested(
            &WebResourceRequestedEventHandler::create(Box::new(move |page, args| {
                let (Some(page), Some(args)) = (page, args) else {
                    return Ok(());
                };
                let mut raw = PWSTR::null();
                args.Request()?.Uri(&mut raw)?;
                let address = take_pwstr(raw);
                let mut context = COREWEBVIEW2_WEB_RESOURCE_CONTEXT::default();
                args.ResourceContext(&mut context)?;
                if own.stops(tab, &address, &source(&page)?, kind(context), &events) {
                    args.SetResponse(&environment.CreateWebResourceResponse(
                        None,
                        403,
                        w!("Blocked"),
                        PCWSTR::null(),
                    )?)?;
                }
                Ok(())
            })),
            &mut token,
        )?;
        let (own, events) = (guard.clone(), proxy.clone());
        core.add_FrameNavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |page, args| {
                let (Some(page), Some(args)) = (page, args) else {
                    return Ok(());
                };
                let mut raw = PWSTR::null();
                args.Uri(&mut raw)?;
                let address = take_pwstr(raw);
                if own.stops(tab, &address, &source(&page)?, "subdocument", &events) {
                    args.SetCancel(true)?;
                }
                Ok(())
            })),
            &mut token,
        )?;
        let own = guard.clone();
        core.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_, _| {
                own.forget(tab);
                Ok(())
            })),
            &mut token,
        )?;
        let own = guard.clone();
        core.add_ContentLoading(
            &ContentLoadingEventHandler::create(Box::new(move |page, _| {
                if let Some(page) = page
                    && let Some((selectors, _)) = own.hidden(&source(&page)?)
                {
                    hide(&page, &selectors)?;
                }
                Ok(())
            })),
            &mut token,
        )?;
        let own = guard.clone();
        core.cast::<ICoreWebView2_2>()?.add_DOMContentLoaded(
            &DOMContentLoadedEventHandler::create(Box::new(move |page, _| {
                page.map_or(Ok(()), |page| hide_names(&own, &page))
            })),
            &mut token,
        )?;
        let own = guard.clone();
        core.add_NavigationCompleted(
            &NavigationCompletedEventHandler::create(Box::new(move |page, _| {
                page.map_or(Ok(()), |page| hide_names(&own, &page))
            })),
            &mut token,
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn guard(rules: &str) -> Guard {
        let guard = Guard::default();
        let mut set = FilterSet::new(false);
        set.add_filter_list(rules.into(), ParseOptions::default());
        guard.set_rules(Some(Rules {
            engine: Engine::new_with_filter_set(set),
            updated: 0,
            incomplete: false,
        }));
        guard
    }

    #[test]
    fn unwanted_requests_stop_except_on_chosen_sites() {
        let guard = guard(
            "||ads.example^$third-party\n@@||ads.example/player.js$domain=video.example\n||pop.example^$popup\n##.banner\nnews.example##div[data-ad]\nnews.example#@#.banner",
        );
        let page = "https://www.news.example/a";
        assert!(guard.blocks("https://cdn.ads.example/a.js", page, "script"));
        assert!(!guard.blocks("https://news.example/a.js", page, "script"));
        assert!(!guard.blocks("https://ads.example/a.js", "https://ads.example/", "script"));
        assert!(!guard.blocks(
            "https://ads.example/player.js",
            "https://video.example/",
            "script"
        ));
        assert!(guard.blocks("https://pop.example/", page, "popup"));
        assert!(!guard.blocks("https://pop.example/", page, "image"));
        assert_eq!(guard.hidden(page).unwrap().0, ["div[data-ad]"]);
        let names = r#"[["banner","text"],["x"]]"#;
        assert!(guard.hidden_names(page, names).is_empty());
        assert_eq!(
            guard.hidden_names("https://other.example/", names),
            [".banner"]
        );
        assert!(
            guard
                .hidden_names("https://other.example/", "null")
                .is_empty()
        );

        guard.set_exceptions(&["news.example".into()]);
        assert!(!guard.blocks("https://ads.example/a.js", page, "script"));
        assert!(!guard.blocks(
            "https://ads.example/a.js",
            "https://m.news.example/",
            "script"
        ));
        assert!(guard.blocks(
            "https://ads.example/a.js",
            "https://fakenews.example/",
            "script"
        ));
        assert!(guard.hidden(page).is_none());
        guard.set_rules(None);
        assert!(!guard.blocks(
            "https://ads.example/a.js",
            "https://other.example/",
            "script"
        ));
    }

    #[test]
    fn prepared_rules_are_read_back_until_a_list_changes() {
        let folder = std::env::temp_dir().join(format!("rux-guard-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        assert!(saved(&folder).is_none());
        for (name, _) in LISTS {
            fs::write(folder.join(name), "[Adblock Plus 2.0]\n||ads.example^\n").unwrap();
        }
        let rules = refresh(&folder, false).unwrap();
        assert!(!rules.incomplete && rules.updated > 0);
        let guard = Guard::default();
        guard.set_rules(saved(&folder));
        assert!(guard.blocks("https://ads.example/a", "https://a.example/", "image"));
        let later = SystemTime::now() + Duration::from_secs(60);
        fs::File::options()
            .write(true)
            .open(folder.join(LISTS[0].0))
            .and_then(|file| file.set_modified(later))
            .unwrap();
        assert!(saved(&folder).is_none());
        fs::write(folder.join(CACHE), "damaged").unwrap();
        let past = SystemTime::now() - Duration::from_secs(3600);
        fs::File::options()
            .write(true)
            .open(folder.join(LISTS[0].0))
            .and_then(|file| file.set_modified(past))
            .unwrap();
        assert!(saved(&folder).is_none());
        fs::remove_dir_all(&folder).unwrap();
        assert!(!is_list(b"<html>"));
    }
}
