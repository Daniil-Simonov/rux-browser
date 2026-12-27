//! Questions of sites about the camera, the microphone and similar rights.
//! The answers are kept by the engine in its own profile, Rux only shows and changes them.
use crate::{
    engine::{self, Result},
    events::{Event, Proxy, post},
    navigation,
    tabs::Id,
};
use serde::{Deserialize, Serialize};
use std::{cell::RefCell, path::Path, rc::Rc};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::core::{BOOL, HSTRING, Interface, PWSTR};
use wry::{WebView, WebViewExtWindows};

/// More questions of one tab at a time are refused.
const LIMIT: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Microphone,
    Camera,
    Geolocation,
    Notifications,
    Clipboard,
}

impl Kind {
    /// Everything else stays forbidden.
    fn from_engine(kind: COREWEBVIEW2_PERMISSION_KIND) -> Option<Self> {
        Some(match kind {
            COREWEBVIEW2_PERMISSION_KIND_MICROPHONE => Self::Microphone,
            COREWEBVIEW2_PERMISSION_KIND_CAMERA => Self::Camera,
            COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION => Self::Geolocation,
            COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS => Self::Notifications,
            COREWEBVIEW2_PERMISSION_KIND_CLIPBOARD_READ => Self::Clipboard,
            _ => return None,
        })
    }

    fn engine(self) -> COREWEBVIEW2_PERMISSION_KIND {
        match self {
            Self::Microphone => COREWEBVIEW2_PERMISSION_KIND_MICROPHONE,
            Self::Camera => COREWEBVIEW2_PERMISSION_KIND_CAMERA,
            Self::Geolocation => COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION,
            Self::Notifications => COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS,
            Self::Clipboard => COREWEBVIEW2_PERMISSION_KIND_CLIPBOARD_READ,
        }
    }
}

/// An answer the engine remembers.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Right {
    pub origin: String,
    pub kind: Kind,
    pub allow: bool,
}

/// The question on screen: everything one site of a tab asks for.
#[derive(PartialEq, Eq, Debug, Serialize)]
pub struct Question {
    origin: String,
    kinds: Vec<Kind>,
    ids: Vec<u64>,
}

pub struct Ask {
    id: u64,
    tab: Id,
    origin: String,
    kind: Kind,
    /// Absent only in tests.
    request: Option<Request>,
}

/// COM objects stay on the window thread. A dropped question refuses this time only.
struct Request {
    args: ICoreWebView2PermissionRequestedEventArgs,
    deferral: ICoreWebView2Deferral,
}

impl Ask {
    /// `None` refuses without remembering.
    pub fn answer(&self, allow: Option<bool>) -> Result<()> {
        if let Some(request) = &self.request {
            settle(&request.args, allow == Some(true), allow.is_some())?;
        }
        Ok(())
    }
}

impl Drop for Request {
    fn drop(&mut self) {
        unsafe {
            let _ = self.deferral.Complete();
        }
    }
}

fn settle(
    args: &ICoreWebView2PermissionRequestedEventArgs,
    allow: bool,
    remember: bool,
) -> windows::core::Result<()> {
    unsafe {
        // The engine remembers answers unless told otherwise.
        args.cast::<ICoreWebView2PermissionRequestedEventArgs3>()?
            .SetSavesInProfile(remember)?;
        args.SetState(if allow {
            COREWEBVIEW2_PERMISSION_STATE_ALLOW
        } else {
            COREWEBVIEW2_PERMISSION_STATE_DENY
        })
    }
}

#[derive(Default)]
pub struct Manager {
    asks: Vec<Ask>,
    next: u64,
}
pub type Permissions = Rc<RefCell<Manager>>;

impl Manager {
    pub fn attach(manager: &Permissions, view: &WebView, tab: Id, proxy: &Proxy) -> Result<()> {
        let weak = Rc::downgrade(manager);
        let proxy = proxy.clone();
        unsafe {
            let mut token = 0;
            view.webview().add_PermissionRequested(
                &PermissionRequestedEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    settle(&args, false, false)?;
                    let mut kind = COREWEBVIEW2_PERMISSION_KIND::default();
                    args.PermissionKind(&mut kind)?;
                    let Some(kind) = Kind::from_engine(kind) else {
                        return Ok(());
                    };
                    // Sites may offer notifications only as an answer to a click.
                    let mut user = BOOL::default();
                    args.IsUserInitiated(&mut user)?;
                    if kind == Kind::Notifications && !user.as_bool() {
                        return Ok(());
                    }
                    let mut raw = PWSTR::null();
                    args.Uri(&mut raw)?;
                    let Some(origin) = origin(&take_pwstr(raw)) else {
                        return Ok(());
                    };
                    let Some(manager) = weak.upgrade() else {
                        return Ok(());
                    };
                    let Ok(mut manager) = manager.try_borrow_mut() else {
                        return Ok(());
                    };
                    if manager.asks.iter().filter(|ask| ask.tab == tab).count() < LIMIT {
                        let deferral = args.GetDeferral()?;
                        manager.add(tab, origin, kind, Some(Request { args, deferral }));
                        post(&proxy, Event::Asked);
                    }
                    Ok(())
                })),
                &mut token,
            )?;
        }
        Ok(())
    }

    fn add(&mut self, tab: Id, origin: String, kind: Kind, request: Option<Request>) {
        self.next += 1;
        self.asks.push(Ask {
            id: self.next,
            tab,
            origin,
            kind,
            request,
        });
    }

    /// Requests of one site are shown together, other sites of the tab wait for their turn.
    pub fn question(&self, tab: Id) -> Option<Question> {
        let origin = &self.asks.iter().find(|ask| ask.tab == tab)?.origin;
        let asks = || {
            self.asks
                .iter()
                .filter(move |ask| ask.tab == tab && ask.origin == *origin)
        };
        let mut kinds = Vec::new();
        for ask in asks() {
            if !kinds.contains(&ask.kind) {
                kinds.push(ask.kind);
            }
        }
        Some(Question {
            origin: origin.clone(),
            kinds,
            ids: asks().map(|ask| ask.id).collect(),
        })
    }

    /// Exactly the requests the user saw. They leave the list before they are answered:
    /// the engine may call back at once.
    pub fn take(&mut self, ids: &[u64]) -> Vec<Ask> {
        self.asks
            .extract_if(.., |ask| ids.contains(&ask.id))
            .collect()
    }

    /// Requests of a page that is gone, or of all pages.
    pub fn forget(&mut self, tab: Option<Id>) -> Vec<Ask> {
        self.asks
            .extract_if(.., |ask| tab.is_none_or(|tab| tab == ask.tab))
            .collect()
    }
}

fn origin(address: &str) -> Option<String> {
    navigation::allowed(address)
        .then(|| url::Url::parse(address).ok())
        .flatten()
        .map(|url| url.origin().ascii_serialization())
}

fn read(list: &ICoreWebView2PermissionSettingCollectionView) -> windows::core::Result<Vec<Right>> {
    let (mut rights, mut count) = (Vec::new(), 0);
    unsafe {
        list.Count(&mut count)?;
        for index in 0..count {
            let item = list.GetValueAtIndex(index)?;
            let mut kind = COREWEBVIEW2_PERMISSION_KIND::default();
            item.PermissionKind(&mut kind)?;
            let mut state = COREWEBVIEW2_PERMISSION_STATE::default();
            item.PermissionState(&mut state)?;
            let mut raw = PWSTR::null();
            item.PermissionOrigin(&mut raw)?;
            let origin = origin(&take_pwstr(raw));
            if let (Some(kind), Some(origin)) = (Kind::from_engine(kind), origin)
                && state != COREWEBVIEW2_PERMISSION_STATE_DEFAULT
            {
                rights.push(Right {
                    origin,
                    kind,
                    allow: state == COREWEBVIEW2_PERMISSION_STATE_ALLOW,
                });
            }
        }
    }
    rights.sort_by(|a, b| (&a.origin, a.kind as u8).cmp(&(&b.origin, b.kind as u8)));
    Ok(rights)
}

/// Reports the remembered answers with `Event::Rights`.
pub fn list(view: &WebView, proxy: &Proxy) -> Result<()> {
    let proxy = proxy.clone();
    unsafe {
        engine::profile(view)?.GetNonDefaultPermissionSettings(
            &GetNonDefaultPermissionSettingsCompletedHandler::create(Box::new(move |_, list| {
                let rights = list.as_ref().map(read).transpose()?.unwrap_or_default();
                post(&proxy, Event::Rights(rights));
                Ok(())
            })),
        )?;
    }
    Ok(())
}

/// Changes a remembered answer, or forgets it so that the site asks again.
pub fn change(
    view: &WebView,
    origin: &str,
    kind: Kind,
    allow: Option<bool>,
    proxy: &Proxy,
) -> Result<()> {
    let proxy = proxy.clone();
    unsafe {
        engine::profile(view)?.SetPermissionState(
            kind.engine(),
            &HSTRING::from(origin),
            match allow {
                Some(true) => COREWEBVIEW2_PERMISSION_STATE_ALLOW,
                Some(false) => COREWEBVIEW2_PERMISSION_STATE_DENY,
                None => COREWEBVIEW2_PERMISSION_STATE_DEFAULT,
            },
            &SetPermissionStateCompletedHandler::create(Box::new(move |_| {
                post(&proxy, Event::RightsChanged);
                Ok(())
            })),
        )?;
    }
    Ok(())
}

/// Rux up to 0.5.0 refused every request, and the engine remembered it for each site.
/// Those refusals were not the user's choice, so they are dropped once per profile.
pub fn drop_old_refusals(view: &WebView, root: &Path) -> Result<()> {
    let mark = root.join("permissions-1");
    if mark.exists() {
        return Ok(());
    }
    let profile = engine::profile(view)?;
    let store = profile.clone();
    unsafe {
        profile.GetNonDefaultPermissionSettings(
            &GetNonDefaultPermissionSettingsCompletedHandler::create(Box::new(
                move |result, list| {
                    result?;
                    let rights = list.as_ref().map(read).transpose()?.unwrap_or_default();
                    for right in rights.into_iter().filter(|right| !right.allow) {
                        store.SetPermissionState(
                            right.kind.engine(),
                            &HSTRING::from(right.origin),
                            COREWEBVIEW2_PERMISSION_STATE_DEFAULT,
                            &SetPermissionStateCompletedHandler::create(Box::new(|_| Ok(()))),
                        )?;
                    }
                    // Without the mark the next start only repeats the same step.
                    let _ = std::fs::write(&mark, "");
                    Ok(())
                },
            )),
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_of_one_site_are_asked_together_and_answered_as_seen() {
        let mut manager = Manager::default();
        for (tab, origin, kind) in [
            (1, "https://a.org", Kind::Microphone),
            (1, "https://b.org", Kind::Geolocation),
            (2, "https://a.org", Kind::Notifications),
            (1, "https://a.org", Kind::Camera),
            (1, "https://a.org", Kind::Camera),
        ] {
            manager.add(tab, origin.into(), kind, None);
        }
        let question = manager.question(1).unwrap();
        assert_eq!(question.origin, "https://a.org");
        assert_eq!(question.kinds, [Kind::Microphone, Kind::Camera]);
        assert_eq!(question.ids, [1, 4, 5]);
        // A request that came after the question was drawn is not answered by it.
        manager.add(1, "https://a.org".into(), Kind::Clipboard, None);
        assert_eq!(manager.take(&question.ids).len(), 3);
        assert_eq!(manager.question(1).unwrap().origin, "https://b.org");
        assert_eq!(manager.forget(Some(1)).len(), 2);
        assert!(manager.forget(Some(1)).is_empty());
        assert_eq!(manager.question(1), None);
        assert!(manager.question(2).is_some());
        assert_eq!(manager.forget(None).len(), 1);
        assert_eq!(manager.question(2), None);
    }

    #[test]
    fn only_origins_of_web_pages_can_ask() {
        assert_eq!(
            origin("https://meet.example.org:444/a?b").as_deref(),
            Some("https://meet.example.org:444")
        );
        for wrong in [
            "",
            "about:blank",
            "file:///C:/a",
            "https://a:b@example.org/",
        ] {
            assert_eq!(origin(wrong), None);
        }
    }
}
