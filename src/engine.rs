use crate::{
    events::{Command, Event, Proxy, post},
    navigation,
    storage::Language,
    tabs::Id,
};
use std::{cell::Cell, error::Error, rc::Rc};
use tao::window::Window;
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{
    Win32::UI::{
        Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_MENU, VK_SHIFT},
        WindowsAndMessaging::{HWND_TOP, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos},
    },
    core::{BOOL, HSTRING, Interface, w},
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
    locale: &Rc<Cell<Language>>,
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
    let (audio, video, zoomed) = (proxy.clone(), proxy.clone(), proxy.clone());
    // COM objects are created, configured and dropped on the Tao UI thread.
    // Handlers retain only the event proxy and an immutable tab id.
    unsafe {
        let core = view.webview();
        let settings = core.Settings()?;
        settings.SetIsWebMessageEnabled(false)?;
        settings.SetAreHostObjectsAllowed(false)?;
        settings.SetAreDefaultContextMenusEnabled(true)?;
        settings.SetIsZoomControlEnabled(true)?;
        let mut token = 0;
        core.cast::<ICoreWebView2_8>()?
            .add_IsDocumentPlayingAudioChanged(
                &IsDocumentPlayingAudioChangedEventHandler::create(Box::new(move |sender, _| {
                    if let Some(sender) = sender {
                        let mut playing = BOOL::default();
                        sender
                            .cast::<ICoreWebView2_8>()?
                            .IsDocumentPlayingAudio(&mut playing)?;
                        post(&audio, Event::Audio(id, playing.as_bool()));
                    }
                    Ok(())
                })),
                &mut token,
            )?;
        core.add_ContainsFullScreenElementChanged(
            &ContainsFullScreenElementChangedEventHandler::create(Box::new(move |sender, _| {
                if let Some(sender) = sender {
                    let mut on = BOOL::default();
                    sender.ContainsFullScreenElement(&mut on)?;
                    post(&video, Event::Video(id, on.as_bool()));
                }
                Ok(())
            })),
            &mut token,
        )?;
        view.controller().add_ZoomFactorChanged(
            &ZoomFactorChangedEventHandler::create(Box::new(move |sender, _| {
                if let Some(sender) = sender {
                    let mut factor = 1.;
                    sender.ZoomFactor(&mut factor)?;
                    post(&zoomed, Event::Zoomed(id, (factor * 100.).round() as u16));
                }
                Ok(())
            })),
            &mut token,
        )?;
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
    menu(&view, id, proxy, locale.clone())?;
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

/// Adds translation to the page menu.
fn menu(view: &WebView, id: Id, proxy: &Proxy, locale: Rc<Cell<Language>>) -> Result<()> {
    let proxy = proxy.clone();
    unsafe {
        let mut token = 0;
        let core = view.webview();
        let environment = core
            .cast::<ICoreWebView2_2>()?
            .Environment()?
            .cast::<ICoreWebView2Environment9>()?;
        core.cast::<ICoreWebView2_11>()?.add_ContextMenuRequested(
            &ContextMenuRequestedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let target = args.ContextMenuTarget()?;
                let mut selected = BOOL::default();
                target.HasSelection(&mut selected)?;
                let mut text = String::new();
                if selected.as_bool() {
                    let mut raw = windows::core::PWSTR::null();
                    target.SelectionText(&mut raw)?;
                    text = take_pwstr(raw);
                }
                let label = match (locale.get(), text.is_empty()) {
                    (Language::Ru, true) => w!("Перевести страницу"),
                    (Language::Ru, false) => w!("Перевести выделенное"),
                    (Language::En, true) => w!("Translate page"),
                    (Language::En, false) => w!("Translate selection"),
                };
                let item = environment.CreateContextMenuItem(
                    label,
                    None,
                    COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_COMMAND,
                )?;
                let chosen = proxy.clone();
                let mut token = 0;
                item.add_CustomItemSelected(
                    &CustomItemSelectedEventHandler::create(Box::new(move |_, _| {
                        post(&chosen, Event::Translate(id, text.clone()));
                        Ok(())
                    })),
                    &mut token,
                )?;
                args.MenuItems()?.InsertValueAtIndex(0, &item)
            })),
            &mut token,
        )?;
    }
    Ok(())
}

/// Lets the engine offer to save passwords and fill them in. It keeps them encrypted
/// for the Windows account inside the profile. Rux itself never sees them.
pub fn passwords(view: &WebView, enabled: bool) -> Result<()> {
    unsafe {
        view.webview()
            .Settings()?
            .cast::<ICoreWebView2Settings4>()?
            .SetIsPasswordAutosaveEnabled(enabled)?;
    }
    Ok(())
}

/// Deletes every saved password of the profile.
pub fn clear_passwords(view: &WebView, proxy: &Proxy) -> Result<()> {
    let proxy = proxy.clone();
    unsafe {
        view.webview()
            .cast::<ICoreWebView2_13>()?
            .Profile()?
            .cast::<ICoreWebView2Profile2>()?
            .ClearBrowsingData(
                COREWEBVIEW2_BROWSING_DATA_KINDS_PASSWORD_AUTOSAVE,
                &ClearBrowsingDataCompletedHandler::create(Box::new(move |result| {
                    post(&proxy, Event::PasswordsCleared(result.is_ok()));
                    Ok(())
                })),
            )?;
    }
    Ok(())
}

/// Puts the page above the panel, which lies below it when tabs are on the left.
pub fn raise(view: &WebView) -> Result<()> {
    unsafe {
        let mut window = Default::default();
        view.controller().ParentWindow(&mut window)?;
        SetWindowPos(
            window,
            Some(HWND_TOP),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        )?;
    }
    Ok(())
}

pub fn mute(view: &WebView, muted: bool) -> Result<()> {
    unsafe {
        view.webview()
            .cast::<ICoreWebView2_8>()?
            .SetIsMuted(muted)?;
    }
    Ok(())
}

/// Pauses scripts of a hidden page. Showing the page wakes it up with its state intact.
pub fn sleep(view: &WebView) -> Result<()> {
    unsafe {
        view.webview()
            .cast::<ICoreWebView2_3>()?
            .TrySuspend(&TrySuspendCompletedHandler::create(Box::new(|_, _| Ok(()))))?;
    }
    Ok(())
}

/// Moves the largest video into a small window, or back. Browsers allow this only as an answer
/// to a user action, so the call is marked as one. The script is constant.
pub fn picture_in_picture(view: &WebView) -> Result<()> {
    const SCRIPT: &str = "(()=>{if(document.pictureInPictureElement)return document.exitPictureInPicture();\
        const v=[...document.querySelectorAll('video')].filter(v=>v.readyState>0)\
        .sort((a,b)=>b.clientWidth*b.clientHeight-a.clientWidth*a.clientHeight)[0];\
        return v&&v.requestPictureInPicture()})()";
    let parameters = serde_json::json!({"expression": SCRIPT, "userGesture": true}).to_string();
    unsafe {
        view.webview().CallDevToolsProtocolMethod(
            w!("Runtime.evaluate"),
            &HSTRING::from(parameters),
            &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(()))),
        )?;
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
                    (true, false, true, 0x54) => Command::Reopen,
                    (true, false, false, 0x31..=0x39) => Command::Place {
                        index: key as usize - 0x31,
                    },
                    (true, false, _, 0xbb | 0x6b) => Command::Zoom { step: 1 },
                    (true, false, _, 0xbd | 0x6d) => Command::Zoom { step: -1 },
                    (true, false, false, 0x30 | 0x60) => Command::Zoom { step: 0 },
                    (false, false, false, 0x7a) => Command::Fullscreen,
                    (true, false, true, 0x58) => Command::Pip,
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
