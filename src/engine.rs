use crate::{
    events::{Command, Event, Proxy, post},
    navigation,
    tabs::Id,
};
use std::error::Error;
use tao::window::Window;
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{
    Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_MENU, VK_SHIFT},
    core::{BOOL, Interface},
};
use wry::{
    NewWindowResponse, PermissionResponse, Rect, WebContext, WebView, WebViewBuilder,
    WebViewBuilderExtWindows, WebViewExtWindows,
};

pub type Result<T> = std::result::Result<T, Box<dyn Error>>;

pub fn base(context: &mut WebContext) -> WebViewBuilder<'_> {
    WebViewBuilder::new_with_web_context(context)
        // Wry's Windows defaults include a flag disabling SmartScreen.
        .with_additional_browser_args("")
        .with_devtools(false)
        .with_general_autofill_enabled(false)
        .with_default_context_menus(false)
        .with_clipboard(false)
        .with_permission_handler(|_| PermissionResponse::Deny)
}

pub fn page(
    window: &Window,
    context: &mut WebContext,
    id: Id,
    proxy: &Proxy,
    bounds: Rect,
    epoch: u64,
) -> Result<WebView> {
    let title = proxy.clone();
    let nav = proxy.clone();

    let popup = proxy.clone();
    let view = base(context)
        .with_bounds(bounds)
        .with_visible(false)
        .with_focused(false)
        .with_navigation_handler(move |url| {
            let allowed = navigation::allowed(&url);
            post(
                &nav,
                Event::Status(id, if allowed { None } else { Some("blocked") }),
            );
            allowed
        })
        // The decision is made below, where WebView2 tells who asked for the window.
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_document_title_changed_handler(move |title_text| {
            post(
                &title,
                Event::Title(id, title_text.chars().take(160).collect()),
            );
        })
        .build_as_child(window)?;
    let source = proxy.clone();
    let history = proxy.clone();
    let complete = proxy.clone();
    let external = proxy.clone();
    // COM objects are created, configured and dropped on the Tao UI thread.
    // Handlers retain only the event proxy and an immutable tab id.
    unsafe {
        let core = view.webview();
        let settings = core.Settings()?;
        settings.SetIsWebMessageEnabled(false)?;
        settings.SetAreHostObjectsAllowed(false)?;
        settings
            .cast::<ICoreWebView2Settings4>()?
            .SetIsPasswordAutosaveEnabled(false)?;
        let mut token = 0;
        let focus = proxy.clone();
        view.controller().add_GotFocus(
            &FocusChangedEventHandler::create(Box::new(move |_, _| {
                post(&focus, Event::PageFocus(id));
                Ok(())
            })),
            &mut token,
        )?;
        core.cast::<ICoreWebView2_18>()?
            .add_LaunchingExternalUriScheme(
                &LaunchingExternalUriSchemeEventHandler::create(Box::new(move |_, args| {
                    if let Some(args) = args {
                        args.SetCancel(true)?;
                        post(&external, Event::Status(id, Some("blocked")));
                    }
                    Ok(())
                })),
                &mut token,
            )?;
        core.add_NewWindowRequested(
            &NewWindowRequestedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                args.SetHandled(true)?;
                let mut user = BOOL::default();
                args.IsUserInitiated(&mut user)?;
                let mut raw = windows::core::PWSTR::null();
                args.Uri(&mut raw)?;
                let url = take_pwstr(raw);
                post(
                    &popup,
                    if user.as_bool() && navigation::allowed(&url) {
                        Event::OpenTab {
                            opener: id,
                            url,
                            background: GetKeyState(VK_CONTROL.0.into()) < 0,
                        }
                    } else {
                        Event::Status(id, Some("popup"))
                    },
                );
                Ok(())
            })),
            &mut token,
        )?;
        core.add_SourceChanged(
            &SourceChangedEventHandler::create(Box::new(move |_, args| {
                if let Some(args) = args {
                    let mut document = BOOL::default();
                    args.IsNewDocument(&mut document)?;
                    if !document.as_bool() {
                        post(&source, Event::InPage(id));
                    }
                }
                post(&source, Event::Changed(id));
                Ok(())
            })),
            &mut token,
        )?;
        core.add_HistoryChanged(
            &HistoryChangedEventHandler::create(Box::new(move |_, _| {
                post(&history, Event::Changed(id));
                Ok(())
            })),
            &mut token,
        )?;
        core.add_NavigationCompleted(
            &NavigationCompletedEventHandler::create(Box::new(move |sender, args| {
                if let Some(args) = args {
                    let mut ok = BOOL::default();
                    args.IsSuccess(&mut ok)?;
                    if ok.as_bool() {
                        if let Some(sender) = sender {
                            let mut source = windows::core::PWSTR::null();
                            sender.Source(&mut source)?;
                            let url = take_pwstr(source);
                            let mut title = windows::core::PWSTR::null();
                            sender.DocumentTitle(&mut title)?;
                            post(
                                &complete,
                                Event::Visited(url, take_pwstr(title).chars().take(160).collect()),
                            );
                        }
                    } else {
                        let mut status = COREWEBVIEW2_WEB_ERROR_STATUS::default();
                        args.WebErrorStatus(&mut status)?;
                        // "Not found" and similar answers come with the site's own page.
                        let mut http = 0;
                        args.cast::<ICoreWebView2NavigationCompletedEventArgs2>()?
                            .HttpStatusCode(&mut http)?;
                        if status != COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED && http < 400
                        {
                            post(&complete, Event::Status(id, Some("network")));
                        }
                    }
                }
                post(&complete, Event::Changed(id));
                Ok(())
            })),
            &mut token,
        )?;
    }
    shortcuts(&view, proxy)?;
    let failed = proxy.clone();
    on_failure(&view, move |engine| {
        post(
            &failed,
            if engine {
                Event::EngineLost(epoch)
            } else {
                Event::Status(id, Some("crashed"))
            },
        );
    })?;
    Ok(view)
}

/// Reports a dead page (`false`) or a dead browser process (`true`).
/// WebView2 restarts GPU and utility processes on its own.
pub fn on_failure(view: &WebView, report: impl Fn(bool) + 'static) -> Result<()> {
    unsafe {
        let mut token = 0;
        view.webview().add_ProcessFailed(
            &ProcessFailedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                args.ProcessFailedKind(&mut kind)?;
                match kind {
                    COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED => report(true),
                    COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED => report(false),
                    _ => {}
                }
                Ok(())
            })),
            &mut token,
        )?;
    }
    Ok(())
}

/// Silences the page of a closed tab that only finishes its downloads.
pub fn retire(view: &WebView) -> Result<()> {
    view.set_visible(false)?;
    unsafe {
        let core = view.webview();
        core.cast::<ICoreWebView2_8>()?.SetIsMuted(true)?;
        core.Stop()?;
    }
    Ok(())
}

pub fn history(view: &WebView) -> Result<(bool, bool)> {
    let mut back = BOOL::default();
    let mut forward = BOOL::default();
    unsafe {
        let core = view.webview();
        core.CanGoBack(&mut back)?;
        core.CanGoForward(&mut forward)?;
    }
    Ok((back.as_bool(), forward.as_bool()))
}

pub fn shortcuts(view: &WebView, proxy: &Proxy) -> Result<()> {
    let proxy = proxy.clone();
    unsafe {
        let mut token = 0;
        view.controller().add_AcceleratorKeyPressed(
            &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let mut kind = COREWEBVIEW2_KEY_EVENT_KIND::default();
                let mut key = 0;
                args.KeyEventKind(&mut kind)?;
                args.VirtualKey(&mut key)?;
                if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
                    && kind != COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN
                {
                    return Ok(());
                }
                let ctrl = GetKeyState(VK_CONTROL.0.into()) < 0;
                let alt = GetKeyState(VK_MENU.0.into()) < 0;
                let shift = GetKeyState(VK_SHIFT.0.into()) < 0;
                let command = match (ctrl, alt, shift, key) {
                    (true, false, false, 0x4a) => Command::Downloads,
                    (true, false, false, 0x48) => Command::Library {
                        list: crate::storage::Collection::History,
                        page: 0,
                    },
                    (true, false, true, 0x53) => Command::SplitPanel,
                    (true, true, false, 0x27) => Command::CycleSpace { step: 1 },
                    (true, true, false, 0x25) => Command::CycleSpace { step: -1 },
                    (true, false, true, 0x45) => Command::Spaces,
                    (true, false, _, 0x4b) => Command::Palette,
                    (true, false, true, 0x47) => Command::Groups,
                    (true, false, true, 0x50) => Command::TogglePin,
                    (true, false, false, 0x44) => Command::Bookmark,
                    (true, false, false, 0x4c) => Command::Focus,
                    (true, false, false, 0x54) => Command::New,
                    (true, false, false, 0x57) => Command::CloseActive,
                    (true, false, false, 0x52) | (false, false, false, 0x74) => Command::Reload,
                    (true, false, false, 9) => Command::Next,
                    (true, false, true, 9) => Command::Previous,
                    (false, true, false, 0x25) => Command::Back,
                    (false, true, false, 0x27) => Command::Forward,
                    _ => return Ok(()),
                };
                args.SetHandled(true)?;
                let mut physical = COREWEBVIEW2_PHYSICAL_KEY_STATUS::default();
                args.PhysicalKeyStatus(&mut physical)?;
                if !physical.WasKeyDown.as_bool() {
                    post(&proxy, Event::Command(command));
                }
                Ok(())
            })),
            &mut token,
        )?;
    }
    Ok(())
}
