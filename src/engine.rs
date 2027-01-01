use crate::{
    events::{Command, Event, Proxy, post},
    navigation,
    storage::Language,
    tabs::Id,
};
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    error::Error,
    rc::Rc,
};
use tao::window::Window;
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{
    Win32::Graphics::Gdi::{CreateRoundRectRgn, SetWindowRgn},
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

/// A window requested by a page. Until it is dropped the page waits for an answer.
pub struct Opening {
    pub opener: Id,
    args: ICoreWebView2NewWindowRequestedEventArgs,
    deferral: ICoreWebView2Deferral,
}

/// Requests cannot travel inside events: COM objects stay on the window thread.
pub type Windows = Rc<RefCell<VecDeque<Opening>>>;

impl Opening {
    /// Gives the page a new view. The engine then opens the address in it.
    pub fn give(&self, view: &WebView) -> Result<()> {
        unsafe { self.args.SetNewWindow(&view.webview())? };
        Ok(())
    }
}

impl Drop for Opening {
    fn drop(&mut self) {
        unsafe {
            let _ = self.deferral.Complete();
        }
    }
}

const BLANK: &str = "about:blank";

/// A view for sites. All of them share one engine, so the options must match.
fn web(context: &mut WebContext) -> WebViewBuilder<'_> {
    base(context).with_browser_extensions_enabled(true)
}

/// What every page shares with the window.
pub struct Host<'a> {
    pub window: &'a Window,
    pub proxy: &'a Proxy,
    pub epoch: u64,
    pub locale: &'a Rc<Cell<Language>>,
    pub windows: &'a Windows,
    pub guard: &'a Rc<crate::guard::Guard>,
}

/// `opened` marks a window that another page asked for.
pub fn page(
    host: &Host,
    context: &mut WebContext,
    id: Id,
    bounds: Rect,
    opened: bool,
) -> Result<WebView> {
    let Host {
        window,
        proxy,
        epoch,
        locale,
        windows,
        guard,
    } = *host;
    let title = proxy.clone();
    let nav = proxy.clone();

    let popup = proxy.clone();
    let view = web(context)
        .with_bounds(bounds)
        .with_visible(false)
        .with_focused(false)
        .with_navigation_handler(move |url| {
            // Pages often open an empty window first and send it to an address later.
            let allowed = navigation::allowed(&url) || opened && url == BLANK;
            post(
                &nav,
                Event::Status(id, if allowed { None } else { Some("blocked") }),
            );
            allowed
        })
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
    let (started, icon) = (proxy.clone(), proxy.clone());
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
        core.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_, _| {
                post(&started, Event::Loading(id, true));
                Ok(())
            })),
            &mut token,
        )?;
        core.cast::<ICoreWebView2_15>()?.add_FaviconChanged(
            &FaviconChangedEventHandler::create(Box::new(move |sender, _| {
                let Some(sender) = sender else { return Ok(()) };
                let mut raw = windows::core::PWSTR::null();
                sender.Source(&mut raw)?;
                let (url, proxy) = (take_pwstr(raw), icon.clone());
                sender.cast::<ICoreWebView2_15>()?.GetFavicon(
                    COREWEBVIEW2_FAVICON_IMAGE_FORMAT_PNG,
                    &GetFaviconCompletedHandler::create(Box::new(move |_, stream| {
                        if let Some(data) = stream.and_then(|stream| read(&stream)) {
                            let data = format!("data:image/png;base64,{}", base64(&data));
                            post(&proxy, Event::Icon(url, data));
                        }
                        Ok(())
                    })),
                )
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
        let closing = proxy.clone();
        core.add_WindowCloseRequested(
            &WindowCloseRequestedEventHandler::create(Box::new(move |_, _| {
                post(&closing, Event::CloseWindow(id));
                Ok(())
            })),
            &mut token,
        )?;
        let windows = windows.clone();
        let guard = guard.clone();
        core.add_NewWindowRequested(
            &NewWindowRequestedEventHandler::create(Box::new(move |page, args| {
                let (Some(page), Some(args)) = (page, args) else {
                    return Ok(());
                };
                args.SetHandled(true)?;
                let mut user = BOOL::default();
                args.IsUserInitiated(&mut user)?;
                let mut raw = windows::core::PWSTR::null();
                args.Uri(&mut raw)?;
                let url = take_pwstr(raw);
                let address = navigation::allowed(&url);
                let event = if !user.as_bool()
                    || !(address || url.is_empty() || url == BLANK)
                    || guard.stops_window(id, &url, &page, &popup)
                {
                    Event::Status(id, Some("popup"))
                } else if address && GetKeyState(VK_CONTROL.0.into()) < 0 {
                    Event::OpenTab { opener: id, url }
                } else {
                    let deferral = args.GetDeferral()?;
                    windows.borrow_mut().push_back(Opening {
                        opener: id,
                        args,
                        deferral,
                    });
                    Event::OpenWindow
                };
                post(&popup, event);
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
        // A page that gave way to the next one ends with an error of its own.
        let latest = Rc::new(Cell::new(0));
        let started = latest.clone();
        // An error page tries to load again by itself, and giving up does not repair it.
        let failed = Cell::new(false);
        core.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                if let Some(args) = args {
                    let mut number = 0;
                    args.NavigationId(&mut number)?;
                    started.set(number);
                }
                Ok(())
            })),
            &mut token,
        )?;
        core.add_NavigationCompleted(
            &NavigationCompletedEventHandler::create(Box::new(move |sender, args| {
                if let Some(args) = args {
                    let mut number = 0;
                    args.NavigationId(&mut number)?;
                    if number != latest.get() {
                        return Ok(());
                    }
                    let mut ok = BOOL::default();
                    args.IsSuccess(&mut ok)?;
                    if ok.as_bool() {
                        failed.set(false);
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
                        // The engine calls a loading given up for another page an aborted connection.
                        let left = status == COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED
                            || status == COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_ABORTED;
                        if !left {
                            failed.set(http < 400);
                        }
                        if failed.get() {
                            post(&complete, Event::Status(id, Some("network")));
                        }
                    }
                }
                post(&complete, Event::Loading(id, false));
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

/// Icons larger than this are not kept.
const ICON_LIMIT: usize = 48 << 10;

fn read(stream: &windows::Win32::System::Com::IStream) -> Option<Vec<u8>> {
    let (mut data, mut block) = (Vec::new(), [0u8; 4096]);
    loop {
        let mut count = 0;
        unsafe {
            stream
                .Read(
                    block.as_mut_ptr().cast(),
                    block.len() as u32,
                    Some(&mut count),
                )
                .ok()
                .ok()?;
        }
        if count == 0 {
            return (!data.is_empty()).then_some(data);
        }
        data.extend_from_slice(&block[..count as usize]);
        if data.len() > ICON_LIMIT {
            return None;
        }
    }
}

pub fn base64(data: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::with_capacity(data.len().div_ceil(3) * 4);
    for part in data.chunks(3) {
        let bits = part.iter().enumerate().fold(0u32, |sum, (i, byte)| {
            sum | u32::from(*byte) << (16 - 8 * i)
        });
        for i in 0..4 {
            if i <= part.len() {
                text.push(LETTERS[(bits >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                text.push('=');
            }
        }
    }
    text
}

/// Version of the installed WebView2.
pub fn version() -> Option<String> {
    let mut raw = windows::core::PWSTR::null();
    unsafe {
        GetAvailableCoreWebView2BrowserVersionString(windows::core::PCWSTR::null(), &mut raw)
            .ok()?;
    }
    let text = take_pwstr(raw);
    text.split(' ').next().map(String::from)
}

pub fn stop(view: &WebView) -> Result<()> {
    unsafe { view.webview().Stop()? };
    Ok(())
}

/// Cuts the corners of a view that floats above the page.
pub fn round(view: &WebView, width: i32, height: i32, radius: i32) -> Result<()> {
    unsafe {
        let mut window = Default::default();
        view.controller().ParentWindow(&mut window)?;
        // Windows owns the region after this call.
        SetWindowRgn(
            window,
            Some(CreateRoundRectRgn(
                0,
                0,
                width + 1,
                height + 1,
                radius * 2,
                radius * 2,
            )),
            true,
        );
    }
    Ok(())
}

/// Lets the panel mark areas that move the window. Applies to the next load.
pub fn draggable(view: &WebView) -> Result<()> {
    unsafe {
        view.webview()
            .Settings()?
            .cast::<ICoreWebView2Settings9>()?
            .SetIsNonClientRegionSupportEnabled(true)?;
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

/// The page of an extension: its popup or settings. It cannot open anything else in this view.
pub fn extension_page(
    window: &Window,
    context: &mut WebContext,
    proxy: &Proxy,
    id: &str,
    path: &str,
) -> Result<WebView> {
    let origin = format!("chrome-extension://{id}/");
    let address = format!("{origin}{path}");
    let closing = proxy.clone();
    let links = proxy.clone();
    let view = web(context)
        .with_visible(false)
        .with_navigation_handler(move |url| url.starts_with(&origin) || url == "about:blank")
        .with_new_window_req_handler(move |url, _| {
            if navigation::allowed(&url) {
                post(
                    &links,
                    Event::Command(crate::events::Command::OpenNew { value: url }),
                );
            }
            NewWindowResponse::Deny
        })
        .build_as_child(window)?;
    unsafe {
        let core = view.webview();
        let settings = core.Settings()?;
        settings.SetIsWebMessageEnabled(false)?;
        settings.SetAreHostObjectsAllowed(false)?;
        let mut token = 0;
        core.add_WindowCloseRequested(
            &WindowCloseRequestedEventHandler::create(Box::new(move |_, _| {
                post(&closing, Event::ExtensionPage(None));
                Ok(())
            })),
            &mut token,
        )?;
        let size = proxy.clone();
        core.add_NavigationCompleted(
            &NavigationCompletedEventHandler::create(Box::new(move |sender, _| {
                let Some(sender) = sender else { return Ok(()) };
                let size = size.clone();
                sender.ExecuteScript(
                    windows::core::w!("[Math.max(document.body?.offsetWidth||0,document.body?.scrollWidth||0),Math.max(document.body?.offsetHeight||0,document.body?.scrollHeight||0)]"),
                    &ExecuteScriptCompletedHandler::create(Box::new(move |_, text| {
                        let (width, height) = serde_json::from_str(&text).unwrap_or((0., 0.));
                        post(&size, Event::ExtensionPage(Some((width, height))));
                        Ok(())
                    })),
                )
            })),
            &mut token,
        )?;
    }
    shortcuts(&view, proxy)?;
    view.load_url(&address)?;
    Ok(view)
}

pub fn profile(view: &WebView) -> Result<ICoreWebView2Profile7> {
    unsafe {
        Ok(view
            .webview()
            .cast::<ICoreWebView2_13>()?
            .Profile()?
            .cast()?)
    }
}

pub fn add_extension(
    view: &WebView,
    package: crate::extensions::Package,
    proxy: &Proxy,
) -> Result<()> {
    let (proxy, folder) = (proxy.clone(), HSTRING::from(package.folder.as_path()));
    let mut package = Some(package);
    unsafe {
        profile(view)?.AddBrowserExtension(
            &folder,
            &ProfileAddBrowserExtensionCompletedHandler::create(Box::new(
                move |result, extension| {
                    let id = result.ok().and(extension).and_then(|extension| {
                        let mut raw = windows::core::PWSTR::null();
                        extension.Id(&mut raw).ok()?;
                        Some(take_pwstr(raw))
                    });
                    if let Some(package) = package.take() {
                        post(&proxy, Event::ExtensionAdded(package, id));
                    }
                    Ok(())
                },
            )),
        )?;
    }
    Ok(())
}

/// Calls `each` for every loaded extension and `end` after the last one.
fn extensions(
    view: &WebView,
    mut each: impl FnMut(String, ICoreWebView2BrowserExtension) -> windows::core::Result<()> + 'static,
    end: impl FnOnce() + 'static,
) -> Result<()> {
    let mut end = Some(end);
    unsafe {
        profile(view)?.GetBrowserExtensions(
            &ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(move |_, list| {
                if let Some(list) = list {
                    let mut count = 0;
                    list.Count(&mut count)?;
                    for index in 0..count {
                        let extension = list.GetValueAtIndex(index)?;
                        let mut raw = windows::core::PWSTR::null();
                        extension.Id(&mut raw)?;
                        each(take_pwstr(raw), extension)?;
                    }
                }
                if let Some(end) = end.take() {
                    end();
                }
                Ok(())
            })),
        )?;
    }
    Ok(())
}

pub fn list_extensions(view: &WebView, proxy: &Proxy) -> Result<()> {
    let proxy = proxy.clone();
    let found = Rc::new(std::cell::RefCell::new(Vec::new()));
    let list = found.clone();
    extensions(
        view,
        move |id, extension| {
            let mut enabled = BOOL::default();
            unsafe { extension.IsEnabled(&mut enabled)? };
            list.borrow_mut().push((id, enabled.as_bool()));
            Ok(())
        },
        move || post(&proxy, Event::ExtensionList(found.take())),
    )
}

/// Turns an extension on or off, or removes it when `enabled` is `None`.
pub fn change_extension(
    view: &WebView,
    id: String,
    enabled: Option<bool>,
    proxy: &Proxy,
) -> Result<()> {
    let (proxy, missing) = (proxy.clone(), proxy.clone());
    let (wanted, found) = (id.clone(), Rc::new(Cell::new(false)));
    let seen = found.clone();
    extensions(
        view,
        move |own, extension| {
            if own != wanted {
                return Ok(());
            }
            seen.set(true);
            let proxy = proxy.clone();
            unsafe {
                match enabled {
                    Some(enabled) => extension.Enable(
                        enabled,
                        &BrowserExtensionEnableCompletedHandler::create(Box::new(move |_| {
                            post(&proxy, Event::ExtensionChanged);
                            Ok(())
                        })),
                    ),
                    None => extension.Remove(&BrowserExtensionRemoveCompletedHandler::create(
                        Box::new(move |result| {
                            post(&proxy, Event::ExtensionRemoved(own, result.is_ok()));
                            Ok(())
                        }),
                    )),
                }
            }
        },
        move || {
            if !found.get() && enabled.is_none() {
                post(&missing, Event::ExtensionRemoved(id, true));
            }
        },
    )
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

#[cfg(test)]
mod tests {
    #[test]
    fn base64_pads_short_ends() {
        for (data, text) in [("", ""), ("M", "TQ=="), ("Ma", "TWE="), ("Man", "TWFu")] {
            assert_eq!(super::base64(data.as_bytes()), text);
        }
        assert_eq!(super::base64(&[251, 255, 191]), "+/+/");
    }
}
