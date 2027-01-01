use crate::{
    downloads::{Downloads, Manager},
    engine::{self, Result},
    events::{Command, Event, Proxy, WindowAction},
    extensions::{Action, Extension, Package, Source},
    guard::{self, Guard},
    navigation, permissions,
    storage::{Backdrop, Collection, Fit, Language, Options, Preferences, Profile, Startup, Theme},
    tabs::{
        Id,
        spaces::{Snapshot, Workspaces},
    },
    update::{self, Release, Update},
};
use std::{
    cell::Cell,
    collections::HashMap,
    rc::Rc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tao::{
    dpi::{LogicalSize, PhysicalPosition, PhysicalSize},
    event::{Event as NativeEvent, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    platform::windows::{IconExtWindows, WindowBuilderExtWindows, WindowExtWindows},
    window::{Fullscreen, Icon, ResizeDirection, Window, WindowBuilder},
};
use windows::{
    Win32::{
        Foundation::HWND,
        UI::WindowsAndMessaging::{IDOK, MB_DEFBUTTON2, MB_ICONWARNING, MB_OKCANCEL, MessageBoxW},
    },
    core::{HSTRING, w},
};
use wry::{Rect, WebContext, WebView};

/// Argument of a process started by an update: the previous one may still hold the profile.
pub const WAIT: &str = "--wait";
const UPDATE_DELAY: Duration = Duration::from_secs(60);
/// How often the age of the filter lists is checked, also after a failure.
const LISTS_PERIOD: Duration = Duration::from_secs(60 * 60);
const UPDATE_PERIOD: Duration = Duration::from_secs(6 * 60 * 60);

pub fn run() -> Result<()> {
    let events = EventLoopBuilder::<Event>::with_user_event().build();
    let proxy = events.create_proxy();
    let profile = Profile::open()?;
    update::tidy();
    let prefs = profile.read()?;
    let options = profile.options()?;
    let (startup, session, damaged) = profile.startup()?;
    let mut spaces = Workspaces::restore(session);
    for tab in spaces.all_mut().filter(|tab| !tab.url.is_empty()) {
        tab.title = profile.title(&tab.url)?.unwrap_or_default();
    }
    if damaged && let Some(tab) = spaces.get_mut(spaces.tabs().active) {
        tab.error = Some("session");
    }
    let window = WindowBuilder::new()
        .with_title("Rux Browser")
        .with_inner_size(LogicalSize::new(1080., 720.))
        .with_min_inner_size(LogicalSize::new(480., 320.))
        .with_window_icon(Icon::from_resource(1, Some(PhysicalSize::new(32, 32))).ok())
        .with_taskbar_icon(Icon::from_resource(1, Some(PhysicalSize::new(64, 64))).ok())
        .build(&events)?;
    crate::frame::remove_caption(&window);
    let mut shell_context = WebContext::new(Some(profile.root.join("Interface")));
    let shell = crate::shell::create(&window, &mut shell_context, &proxy, &profile.root)?;
    let popup_view = crate::shell::popup(&window, &mut shell_context, &proxy, &profile.root)?;
    let context = WebContext::new(Some(profile.root.join("Web")));
    let clock = proxy.clone();
    std::thread::spawn(move || {
        while clock.send_event(Event::Tick).is_ok() {
            std::thread::sleep(Duration::from_secs(20));
        }
    });
    let mut app = App {
        extensions: Vec::new(),
        extension_page: None,
        extension_busy: false,
        extension_error: None,
        photo_error: false,
        resting: false,
        permissions: Default::default(),
        rights: Vec::new(),
        guard: Default::default(),
        guard_open: None,
        lists: Lists::default(),
        next_lists: Instant::now() + LISTS_PERIOD,
        windows: Default::default(),
        reloaded: false,
        popup_view,
        popup: None,
        popup_closed: Instant::now() - POPUP_PAUSE,
        icons: profile.icons()?,
        maximized: false,
        locale: Rc::new(Cell::new(prefs.language)),
        options,
        helper: None,
        update: Update::Idle,
        release: None,
        asked: false,
        next_check: Instant::now() + UPDATE_DELAY,
        quit: false,
        closed: Vec::new(),
        hidden: HashMap::new(),
        fullscreen: false,
        video: None,
        shell,
        pages: HashMap::new(),
        retired: HashMap::new(),
        context,
        shell_context,
        window,
        search: profile.search_worker(proxy.clone())?,
        profile,
        prefs,
        downloads: Downloads::default(),
        panel: None,
        draft: None,
        startup,
        saved: spaces.session(),
        spaces,
        proxy,
        epoch: 0,
        engine_failure: None,
        untitled: None,
        in_page: None,
        shell_failures: Vec::new(),
    };
    app.shell.zoom(app.options.scale())?;
    app.popup_view.zoom(app.options.scale())?;
    app.guard.set_exceptions(&app.options.unblocked);
    if app.options.blocking {
        app.load_rules();
    }
    app.extensions = app.read_extensions()?;
    crate::extensions::tidy(&app.store(), &app.extensions);
    if !app.extensions.is_empty() {
        app.list_extensions()?;
    }
    app.layout()?;
    events.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        let result = match event {
            NativeEvent::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                if app.confirm_exit() {
                    app.downloads.borrow_mut().cancel_pending(None);
                    *flow = ControlFlow::Exit;
                }
                Ok(())
            }
            NativeEvent::WindowEvent {
                event: WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. },
                ..
            } => app.resized(),
            NativeEvent::UserEvent(event) => app.handle(event),
            _ => Ok(()),
        };
        if result.is_err() {
            eprintln!("Rux: operation failed");
            if let Some(tab) = app.spaces.get_mut(app.spaces.tabs().active) {
                tab.error = Some("operation");
            }
            let _ = app.layout();
            let _ = app.render();
        }
        if app.quit {
            app.downloads.borrow_mut().cancel_pending(None);
            *flow = ControlFlow::Exit;
        }
    })
}

#[derive(Clone, Copy)]
enum Panel {
    Library(Collection, u32),
    Settings,
    Groups,
    Palette,
    Spaces,
    Split,
    Downloads,
    Extensions,
}

#[derive(Clone, Copy, Default, serde::Serialize)]
struct Draft {
    /// The last address was rejected.
    invalid: bool,
}

const CLOSED_LIMIT: usize = 25;
const MENU_WIDTH: f64 = 340.;

/// A click on the menu button first takes the focus from an open menu and closes it.
const POPUP_PAUSE: Duration = Duration::from_millis(300);

/// A small view above the page. Lengths are in panel pixels.
struct Popup {
    menu: bool,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

/// State of the filter lists for the settings.
#[derive(Clone, Copy, Default, serde::Serialize)]
struct Lists {
    busy: bool,
    /// The last attempt did not bring every list.
    failed: bool,
    /// Seconds since 1970, zero without lists.
    updated: u64,
}

struct App {
    extensions: Vec<Extension>,
    /// The open popup or settings of an extension with its size in panel pixels.
    extension_page: Option<(WebView, crate::extensions::Page, (f64, f64))>,
    extension_busy: bool,
    extension_error: Option<&'static str>,
    photo_error: bool,
    /// The window is minimized.
    resting: bool,
    /// Questions of sites that wait for the user.
    permissions: permissions::Permissions,
    /// Remembered answers, read when the settings open.
    rights: Vec<permissions::Right>,
    guard: Rc<Guard>,
    /// The tab with the open line about blocked advertising.
    guard_open: Option<Id>,
    lists: Lists,
    next_lists: Instant,
    /// Windows that pages asked for.
    windows: engine::Windows,
    /// Extensions lost by the engine were loaded again. Done once per session.
    reloaded: bool,
    popup_view: WebView,
    popup: Option<Popup>,
    popup_closed: Instant,
    /// Icons of sites by host.
    icons: HashMap<String, String>,
    maximized: bool,
    options: Options,
    /// Language of the page menu, shared with its handlers.
    locale: Rc<Cell<Language>>,
    /// A page that exists only to reach the engine profile.
    helper: Option<WebView>,
    update: Update,
    release: Option<Release>,
    /// The user pressed the button, so a failed check is worth a message.
    asked: bool,
    next_check: Instant,
    quit: bool,
    /// Addresses of closed tabs, the last one at the end.
    closed: Vec<String>,
    /// Since when a page is out of sight.
    hidden: HashMap<Id, Instant>,
    /// Chosen by the user with F11.
    fullscreen: bool,
    /// The tab whose page asked for the whole screen.
    video: Option<Id>,
    shell: WebView,
    pages: HashMap<Id, WebView>,
    /// Pages of closed tabs that still carry a download.
    retired: HashMap<Id, WebView>,
    downloads: Downloads,
    panel: Option<Panel>,
    /// The search line of a tab that does not exist until an address is sent.
    draft: Option<Draft>,
    startup: Startup,
    saved: Snapshot,
    context: WebContext,
    shell_context: WebContext,
    window: Window,
    profile: Profile,
    search: std::sync::mpsc::Sender<String>,
    prefs: Preferences,
    spaces: Workspaces,
    proxy: Proxy,
    epoch: u64,
    engine_failure: Option<Instant>,
    /// A visit inside a loaded page that still waits for its title.
    untitled: Option<(Id, String)>,
    in_page: Option<(Id, Instant, String)>,
    shell_failures: Vec<Instant>,
}

impl App {
    fn handle(&mut self, event: Event) -> Result<()> {
        match event {
            Event::Transfer => {
                self.downloads.borrow_mut().update();
                self.release_retired();
                if matches!(self.panel, Some(Panel::Downloads)) {
                    self.render()?;
                }
                return Ok(());
            }
            Event::Command(Command::Dashboard { save }) => {
                if self.panel.is_none() && !self.pages.contains_key(&self.spaces.tabs().active) {
                    let result = self.profile.dashboard_view(save)?;
                    self.shell
                        .evaluate_script(&format!("window.updateDashboard?.({result})"))?;
                }
                return Ok(());
            }
            Event::Command(Command::Find { query }) => {
                if query.len() <= 640 {
                    self.search.send(query)?;
                }
                return Ok(());
            }
            Event::Matches(result) => {
                let target = if matches!(self.panel, Some(Panel::Palette)) {
                    "libraryMatches"
                } else {
                    "addressMatches"
                };
                self.shell
                    .evaluate_script(&format!("window.{target}?.({result})"))?;
                return Ok(());
            }
            Event::Command(Command::Suggest {
                x,
                y,
                width,
                rows,
                selected,
            }) => {
                self.popup = (!rows.is_empty()).then_some(Popup {
                    menu: false,
                    x,
                    y,
                    width,
                    height: 40. * rows.len() as f64 + 14.,
                });
                let list = serde_json::json!({"rows":rows,"selected":selected});
                self.popup_view
                    .evaluate_script(&format!("window.suggest?.({list})"))?;
                if self.popup.is_some() {
                    self.show_popup()?;
                    return Ok(());
                }
            }
            Event::Command(Command::Pick { index }) => {
                self.shell
                    .evaluate_script(&format!("window.pickSuggestion?.({index})"))?;
                return Ok(());
            }
            Event::Command(Command::Menu { x, y }) => {
                let open = self.popup.as_ref().is_some_and(|popup| popup.menu);
                self.popup =
                    (!open && self.popup_closed.elapsed() > POPUP_PAUSE).then_some(Popup {
                        menu: true,
                        x: x - MENU_WIDTH,
                        y,
                        width: MENU_WIDTH,
                        // The view tells its height after it draws the menu.
                        height: 0.,
                    });
            }
            Event::Command(Command::PopupSize { height }) => {
                if let Some(popup) = self.popup.as_mut().filter(|popup| popup.menu) {
                    let first = popup.height == 0.;
                    popup.height = height;
                    self.show_popup()?;
                    if first {
                        self.popup_view.focus()?;
                    }
                }
                return Ok(());
            }
            Event::Command(Command::PopupBlur) => {
                if !self.popup.as_ref().is_some_and(|popup| popup.menu) {
                    return Ok(());
                }
                self.popup = None;
                self.popup_closed = Instant::now();
            }
            Event::Command(Command::Window { action }) => {
                match action {
                    WindowAction::Minimize => self.window.set_minimized(true),
                    WindowAction::Maximize => {
                        self.window.set_maximized(!self.window.is_maximized());
                    }
                    WindowAction::Edge => {
                        self.window.drag_resize_window(ResizeDirection::North)?;
                    }
                    WindowAction::Close => self.quit = self.confirm_exit(),
                }
                return Ok(());
            }
            Event::Command(command) => {
                if !matches!(
                    command,
                    Command::Zoom { .. } | Command::Mute { .. } | Command::Ready
                ) {
                    self.popup = None;
                    if !matches!(command, Command::Extensions) {
                        self.extension_page = None;
                    }
                }
                self.command(command)?;
            }
            Event::ExtensionReady(result) => {
                self.extension_busy = false;
                match result {
                    Ok(package) if self.confirm_extension(&package) => {
                        self.extension_busy = true;
                        let proxy = self.proxy.clone();
                        let view = self.web_view()?;
                        engine::add_extension(view, package, &proxy)?;
                    }
                    Ok(package) => {
                        let _ = std::fs::remove_dir_all(package.folder);
                    }
                    Err(error) => self.extension_error = Some(error),
                }
            }
            Event::ExtensionAdded(package, id) => {
                self.extension_busy = false;
                match id {
                    Some(id) => {
                        let folder = package
                            .folder
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy();
                        self.profile.save_extension(
                            &id,
                            &package.name,
                            &package.version,
                            &folder,
                        )?;
                        self.extensions = self.read_extensions()?;
                        // The engine keeps only the newest copy of an extension.
                        crate::extensions::tidy(&self.store(), &self.extensions);
                    }
                    None => self.extension_error = Some("extensionEngine"),
                }
                return self.list_extensions();
            }
            Event::ExtensionList(list) => {
                for extension in &mut self.extensions {
                    extension.enabled = list
                        .iter()
                        .find(|(id, _)| *id == extension.id)
                        .map(|(_, enabled)| *enabled);
                }
                // The profile was moved to another folder: load its extensions from there.
                if !self.reloaded {
                    self.reloaded = true;
                    let store = self.store();
                    let lost: Vec<_> = self
                        .extensions
                        .iter()
                        .filter(|e| e.enabled.is_none() && store.join(&e.folder).is_dir())
                        .map(|e| Package {
                            folder: store.join(&e.folder),
                            name: e.name.clone(),
                            version: e.version.clone(),
                            access: Vec::new(),
                        })
                        .collect();
                    for package in lost {
                        let proxy = self.proxy.clone();
                        let view = self.web_view()?;
                        engine::add_extension(view, package, &proxy)?;
                    }
                }
            }
            Event::ExtensionChanged => return self.list_extensions(),
            Event::ExtensionRemoved(id, done) => {
                self.extension_busy = false;
                if done {
                    self.profile.remove_extension(&id)?;
                    self.extensions = self.read_extensions()?;
                    crate::extensions::tidy(&self.store(), &self.extensions);
                } else {
                    self.extension_error = Some("extensionEngine");
                }
                return self.list_extensions();
            }
            Event::ExtensionPage(size) => {
                match (size, &mut self.extension_page) {
                    (Some((width, height)), Some((_, page, area))) => {
                        if *page == crate::extensions::Page::Popup {
                            *area = (width.clamp(220., 800.), height.clamp(80., 600.));
                        }
                    }
                    _ => self.extension_page = None,
                }
                return self.show_extension_page(size.is_some());
            }
            Event::PopupLost => {
                self.popup = None;
                self.popup_view = crate::shell::popup(
                    &self.window,
                    &mut self.shell_context,
                    &self.proxy,
                    &self.profile.root,
                )?;
                self.popup_view.zoom(self.options.scale())?;
            }
            Event::Loading(id, loading) => {
                let Some(tab) = self.spaces.get_mut(id) else {
                    return Ok(());
                };
                tab.loading = loading;
                // Another page replaces the one that asked.
                if loading && self.forget_questions(id) {
                    self.layout()?;
                }
            }
            Event::Blocked => {
                self.guard.seen();
                let count = self.guard.count(self.spaces.tabs().active);
                self.shell
                    .evaluate_script(&format!("window.blocked?.({count})"))?;
                return Ok(());
            }
            Event::Rules(rules) => {
                self.lists.busy = false;
                self.lists.failed = rules.as_ref().is_none_or(|rules| rules.incomplete);
                if let Some(rules) = rules.filter(|_| self.options.blocking) {
                    self.lists.updated = rules.updated;
                    self.guard.set_rules(Some(*rules));
                }
            }
            Event::Asked => self.layout()?,
            Event::Rights(rights) => self.rights = rights,
            Event::RightsChanged => return self.list_rights(),
            Event::Icon(url, data) => {
                let Some(host) = navigation::site(&url).filter(|_| navigation::allowed(&url))
                else {
                    return Ok(());
                };
                if self.icons.get(&host) != Some(&data) {
                    self.profile.save_icon(&host, &data)?;
                    self.send_icons(&serde_json::json!({ &host: &data }))?;
                    self.icons.insert(host, data);
                }
                return Ok(());
            }
            Event::EngineLost(epoch) if epoch == self.epoch => self.engine_lost()?,
            Event::EngineLost(_) => return Ok(()),
            Event::ShellLost(engine) => self.shell_lost(engine)?,
            Event::Tick => {
                let due = self.options.updates && Instant::now() >= self.next_check;
                if due && !matches!(self.update, Update::Ready(_) | Update::Downloading(_)) {
                    self.look();
                }
                if Instant::now() >= self.next_lists {
                    self.next_lists = Instant::now() + LISTS_PERIOD;
                    let day = 24 * 60 * 60;
                    let now = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map_or(0, |time| time.as_secs());
                    if self.options.blocking
                        && (self.lists.failed || now > self.lists.updated + 4 * day)
                    {
                        self.refresh_rules(false);
                    }
                }
                if !self.rest()? {
                    return Ok(());
                }
            }
            Event::Translate(id, text) => {
                let language = &self.options.translate;
                let url = if text.is_empty() {
                    let tabs = &self.spaces.tabs().items;
                    tabs.iter()
                        .find(|tab| tab.id == id)
                        .and_then(|tab| navigation::translate_page(&tab.url, language))
                } else {
                    navigation::translate_text(&text, language)
                };
                self.show_translation(id, url)?;
            }
            Event::PasswordsCleared(done) => {
                if !self.extension_busy {
                    self.helper = None;
                }
                self.shell
                    .evaluate_script(&format!("window.passwordsCleared?.({done})"))?;
                return Ok(());
            }
            Event::Checked(result) => {
                self.update = match result {
                    Ok(Some(release)) => {
                        let version = release.version.clone();
                        self.release = Some(release);
                        Update::Available(version)
                    }
                    Ok(None) => Update::Latest,
                    Err(_) if self.asked => Update::Unreachable,
                    Err(_) => Update::Idle,
                };
                self.asked = false;
            }
            Event::Installed(result) => {
                self.update = match (result, self.release.take()) {
                    (Ok(()), Some(release)) => Update::Ready(release.version),
                    _ => Update::Failed,
                };
            }
            Event::Audio(id, playing) => match self.spaces.get_mut(id) {
                Some(tab) => tab.audio = playing,
                None => return Ok(()),
            },
            Event::Zoomed(id, percent) => match self.spaces.get_mut(id) {
                Some(tab) => tab.zoom = percent,
                None => return Ok(()),
            },
            Event::Video(id, on) => {
                if on {
                    self.video = Some(id);
                } else if self.video == Some(id) {
                    self.video = None;
                }
                self.layout()?;
            }
            Event::PageFocus(id) => {
                self.popup = None;
                self.extension_page = None;
                self.show_popup()?;
                // Clicking the page gives up the new tab.
                let dropped = self.panel.is_none() && self.draft.take().is_some();
                if dropped {
                    self.layout()?;
                    self.render()?;
                }
                let covered = self.panel.is_some();
                let tabs = self.spaces.tabs_mut();
                if covered
                    || tabs.active == id
                    || !tabs.split.as_ref().is_some_and(|s| s.ids.contains(&id))
                {
                    return Ok(());
                }
                tabs.select(id);
                self.layout()?;
            }
            Event::Changed(id) => {
                if let (Some(tab), Some(view)) = (self.spaces.get_mut(id), self.pages.get(&id)) {
                    let url = view.url()?;
                    if navigation::allowed(&url) {
                        tab.url = url;
                    } else if tab.opener.is_some() {
                        // The opener can write into an empty window. It must not look like a site.
                        tab.url.clear();
                    }
                    (tab.back, tab.forward) = engine::history(view)?;
                }
            }
            Event::OpenTab { opener, url } => {
                let tabs = self.spaces.tabs_mut();
                if !tabs.items.iter().any(|t| t.id == opener) {
                    return Ok(());
                }
                tabs.open(url, true);
            }
            Event::OpenWindow => {
                let Some(opening) = self.windows.borrow_mut().pop_front() else {
                    return Ok(());
                };
                let tabs = self.spaces.tabs_mut();
                if !tabs.items.iter().any(|t| t.id == opening.opener) {
                    return Ok(());
                }
                // The address appears when the page really opens.
                let id = tabs.open(String::new(), false);
                if let Some(tab) = tabs.get_mut(id) {
                    tab.opener = Some(opening.opener);
                }
                self.draft = None;
                let page = self.prepare(id, true)?;
                opening.give(&page)?;
                self.pages.insert(id, page);
                drop(opening);
                self.command(Command::Select { id })?;
            }
            Event::CloseWindow(id) => {
                let tabs = self.spaces.tabs_mut();
                // Only a window opened by another page may close itself.
                let Some(opener) = tabs.get_mut(id).and_then(|tab| tab.opener) else {
                    return Ok(());
                };
                if tabs.active == id {
                    tabs.select(opener);
                }
                self.command(Command::Close { id })?;
            }
            Event::InPage(id) => {
                if let (Some(tab), Some(view)) = (self.spaces.get_mut(id), self.pages.get(&id)) {
                    let url = view.url()?;
                    // An anchor inside the same page is not a separate visit.
                    let page = |address: &str| address.split('#').next().map(str::to_owned);
                    // The tab may already show a later address than the last visit has.
                    let recent = self.in_page.take().filter(|(tab, last, _)| {
                        *tab == id && last.elapsed() < Duration::from_secs(2)
                    });
                    let from = recent.as_ref().map_or(&tab.url, |(_, _, address)| address);
                    if page(&url) == page(from) {
                        self.in_page = recent;
                    } else {
                        // Maps and similar pages rewrite the address while the user moves around.
                        // A quick series of changes stays one visit with the last address.
                        if recent.is_none() || !self.profile.move_latest(from, &url, &tab.title)? {
                            self.profile.record(Collection::History, &url, &tab.title)?;
                        }
                        self.in_page = Some((id, Instant::now(), url.clone()));
                        self.untitled = Some((id, url));
                    }
                }
                return Ok(());
            }
            Event::Visited(url, title) => self.profile.record(Collection::History, &url, &title)?,
            Event::Title(id, title) => {
                if let Some(tab) = self.spaces.get_mut(id) {
                    tab.title = title;
                    // Sites change the title shortly after the address. Store the first one only:
                    // some pages animate their title.
                    if self
                        .untitled
                        .take_if(|(tab, _)| *tab == id)
                        .is_some_and(|(_, url)| url == tab.url)
                    {
                        self.profile.retitle(&tab.url, &tab.title)?;
                    }
                }
            }
            Event::Status(id, error) => {
                // A dead page cannot leave the whole screen by itself.
                if error == Some("crashed") && self.video.take_if(|video| *video == id).is_some() {
                    self.layout()?;
                }
                if let Some(tab) = self.spaces.get_mut(id) {
                    let resize = tab.error.is_some() != error.is_some();
                    tab.error = error;
                    if id == self.spaces.tabs().active && resize {
                        self.layout()?;
                    }
                }
            }
        }
        let snapshot = self.spaces.session();
        if self.startup.restore && self.saved != snapshot {
            self.profile.save_startup(self.startup, &snapshot)?;
            self.saved = snapshot;
        }
        self.render()
    }

    fn command(&mut self, command: Command) -> Result<()> {
        let id = self.spaces.tabs().active;
        let mut focus_address = false;
        if matches!(self.panel, Some(Panel::Palette))
            && matches!(
                command,
                Command::TogglePin
                    | Command::CloseActive
                    | Command::Next
                    | Command::Previous
                    | Command::Focus
            )
        {
            self.panel = None;
        }
        if self.draft.is_some() {
            match command {
                Command::CloseActive => {
                    self.panel = None;
                    self.draft = None;
                    return self.command(Command::Dismiss);
                }
                Command::Select { .. }
                | Command::Next
                | Command::Previous
                | Command::CycleSpace { .. }
                | Command::Workspace { .. }
                | Command::Navigate { .. }
                | Command::SetSplit { .. } => self.draft = None,
                _ => {}
            }
        }
        match command {
            Command::Downloads => self.panel = Some(Panel::Downloads),
            Command::Extensions => {
                self.panel = Some(Panel::Extensions);
                self.list_extensions()?;
            }
            Command::Extension { action } => return self.extension(action),
            Command::Decide { id, accept } => {
                if matches!(self.panel, Some(Panel::Downloads)) {
                    self.downloads.borrow_mut().decide(
                        id,
                        accept,
                        &self.profile.root,
                        &self.proxy,
                    )?;
                }
            }
            Command::Reveal { id } => {
                if matches!(self.panel, Some(Panel::Downloads)) {
                    self.downloads.borrow().reveal(id)?;
                }
                return Ok(());
            }
            Command::Settings => {
                self.panel = Some(Panel::Settings);
                self.list_rights()?;
            }
            Command::Permit { ids, allow } => {
                let asks = self.permissions.borrow_mut().take(&ids);
                for ask in asks {
                    ask.answer(allow)?;
                }
            }
            Command::SetRight {
                origin,
                kind,
                allow,
            } => {
                let known =
                    |right: &permissions::Right| right.origin == origin && right.kind == kind;
                if self.rights.iter().any(known) {
                    let proxy = self.proxy.clone();
                    permissions::change(self.web_view()?, &origin, kind, allow, &proxy)?;
                }
                return Ok(());
            }
            Command::SetSearch { engine } => {
                let next = Startup {
                    search: engine,
                    ..self.startup
                };
                self.profile.save_startup(next, &self.spaces.session())?;
                self.startup = next;
            }
            Command::SetRestore { enabled } => {
                let next = Startup {
                    restore: enabled,
                    ..self.startup
                };
                let session = self.spaces.session();
                self.profile.save_startup(next, &session)?;
                self.startup = next;
                self.saved = session;
            }
            Command::Library { list, page } => {
                self.panel = Some(Panel::Library(list, page));
            }
            // A panel closes first, then the search line.
            Command::Dismiss => {
                if self.panel.take().is_none() {
                    self.draft = None;
                }
            }
            Command::Palette => {
                self.panel =
                    (!matches!(self.panel, Some(Panel::Palette))).then_some(Panel::Palette);
            }
            Command::SplitPanel => self.panel = Some(Panel::Split),
            Command::SetSplit { split } => {
                self.spaces.tabs_mut().set_split(split);
                self.panel = None;
            }
            Command::Spaces => self.panel = Some(Panel::Spaces),
            Command::Workspace { action } => {
                let switch = matches!(action, crate::tabs::spaces::Action::Select { .. });
                self.spaces.apply(action);
                if switch {
                    self.panel = None;
                }
            }
            Command::CycleSpace { step } => {
                self.panel = None;
                self.spaces.cycle(step as isize);
            }
            Command::Groups => self.panel = Some(Panel::Groups),
            Command::Group { action } => self.spaces.tabs_mut().apply_group(action),
            Command::TogglePin => self.spaces.tabs_mut().toggle_pin(),
            Command::Favorite { id, enabled } => {
                if matches!(self.panel, Some(Panel::Library(Collection::Bookmarks, _))) {
                    self.profile.favorite(id, enabled)?;
                }
            }
            Command::Bookmark => {
                if let Some(tab) = self.spaces.get_mut(id)
                    && navigation::allowed(&tab.url)
                {
                    // The star turns on and off in place.
                    if !self.profile.remove_bookmark(&tab.url)? {
                        self.profile
                            .record(Collection::Bookmarks, &tab.url, &tab.title)?;
                    }
                }
            }
            Command::ClearHistory => {
                if matches!(self.panel, Some(Panel::Library(Collection::History, _))) {
                    self.profile.clear_history()?;
                    self.profile.clear_icons()?;
                    self.icons.clear();
                    self.untitled = None;
                    self.in_page = None;
                    self.panel = Some(Panel::Library(Collection::History, 0));
                }
            }
            Command::RemoveEntry { id } => {
                if let Some(Panel::Library(list, page)) = self.panel {
                    self.profile.remove(list, id)?;
                    if page > 0 && self.profile.entries(list, page)?.is_empty() {
                        self.panel = Some(Panel::Library(list, page - 1));
                    }
                }
            }
            Command::Ready => self.send_icons(&serde_json::json!(self.icons))?,
            // Handled before this point.
            Command::Find { .. }
            | Command::Dashboard { .. }
            | Command::Suggest { .. }
            | Command::Pick { .. }
            | Command::Menu { .. }
            | Command::PopupSize { .. }
            | Command::PopupBlur
            | Command::Window { .. } => {}
            Command::Stop => {
                if let Some(page) = self.pages.get(&id) {
                    engine::stop(page)?;
                }
                return Ok(());
            }
            Command::Options { options } => {
                if !options.valid() {
                    return Err("invalid options".into());
                }
                self.profile.save_options(&options)?;
                if options.passwords != self.options.passwords {
                    for page in self.pages.values() {
                        engine::passwords(page, options.passwords)?;
                    }
                }
                if options.size != self.options.size {
                    self.shell.zoom(options.scale())?;
                    self.popup_view.zoom(options.scale())?;
                }
                let switched = options.blocking != self.options.blocking;
                self.guard.set_exceptions(&options.unblocked);
                self.options = options;
                if switched {
                    self.switch_guard();
                }
                return self.layout();
            }
            Command::Photo { remove } => {
                self.photo_error = false;
                let mut next = self.options.clone();
                next.palette = None;
                if remove {
                    next.photo = 0;
                    if next.backdrop == Backdrop::Own {
                        next.backdrop = Backdrop::Dusk;
                    }
                } else {
                    let window = HWND(self.window.hwnd() as _);
                    let kind = (
                        w!("JPG, PNG, WEBP, AVIF, GIF, BMP, MP4, WEBM"),
                        w!(
                            "*.jpg;*.jpeg;*.jfif;*.png;*.webp;*.avif;*.gif;*.bmp;*.mp4;*.m4v;*.webm"
                        ),
                    );
                    let Some(path) = crate::extensions::choose(window, Some(kind)) else {
                        return Ok(());
                    };
                    let Some(media) = crate::wallpaper::save(&self.profile.root, &path) else {
                        self.photo_error = true;
                        return Ok(());
                    };
                    // The framing was made for the previous picture.
                    next = Options {
                        media,
                        fit: Fit::Cover,
                        focus_x: 50,
                        focus_y: 50,
                        closer: 100,
                        flip: false,
                        motion: true,
                        speed: 100,
                        ..next
                    };
                    next.backdrop = Backdrop::Own;
                    next.daily = false;
                    // A new number makes the panel load the new picture.
                    next.photo = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map_or(1, |time| time.as_millis() as u64);
                }
                self.profile.save_options(&next)?;
                self.options = next;
                if remove {
                    crate::wallpaper::remove(&self.profile.root)?;
                }
            }
            Command::Guard => {
                self.guard_open = (self.guard_open != Some(id)).then_some(id);
                return self.layout();
            }
            Command::GuardSite => {
                let Some(site) = self
                    .spaces
                    .get_mut(id)
                    .and_then(|tab| guard::site(&tab.url))
                else {
                    return Ok(());
                };
                let mut next = self.options.clone();
                let parent = format!(".{site}");
                let before = next.unblocked.len();
                // An exception for a whole site also covers its subdomains.
                next.unblocked
                    .retain(|off| *off != site && !parent.ends_with(&format!(".{off}")));
                if next.unblocked.len() == before {
                    next.unblocked.push(site);
                }
                if !next.valid() {
                    return Ok(());
                }
                self.profile.save_options(&next)?;
                self.guard.set_exceptions(&next.unblocked);
                self.options = next;
                return self.command(Command::Reload);
            }
            Command::GuardAll => {
                let mut next = self.options.clone();
                next.blocking = !next.blocking;
                self.profile.save_options(&next)?;
                self.options = next;
                self.switch_guard();
                return self.command(Command::Reload);
            }
            Command::GuardLists => {
                if self.options.blocking {
                    self.refresh_rules(true);
                }
                return Ok(());
            }
            Command::ClearPasswords => {
                if !matches!(self.panel, Some(Panel::Settings)) {
                    return Ok(());
                }
                if let Some(page) = self.pages.values().next() {
                    engine::clear_passwords(page, &self.proxy)?;
                } else {
                    let page = self.page(0, false)?;
                    engine::clear_passwords(&page, &self.proxy)?;
                    self.helper = Some(page);
                }
                return Ok(());
            }
            Command::Translate => {
                self.panel = None;
                let url = self
                    .spaces
                    .get_mut(id)
                    .and_then(|tab| navigation::translate_page(&tab.url, &self.options.translate));
                return self.show_translation(id, url);
            }
            Command::Update => {
                match (&self.update, &self.release) {
                    (Update::Checking | Update::Downloading(_) | Update::Ready(_), _) => {}
                    (Update::Available(version), Some(release)) => {
                        let (release, proxy) = (release.clone(), self.proxy.clone());
                        self.update = Update::Downloading(version.clone());
                        std::thread::spawn(move || {
                            crate::events::post(
                                &proxy,
                                Event::Installed(update::install(&release)),
                            );
                        });
                    }
                    _ => {
                        self.asked = true;
                        self.look();
                    }
                }
                return Ok(());
            }
            Command::Restart => {
                if matches!(self.update, Update::Ready(_)) && self.confirm_exit() {
                    std::process::Command::new(std::env::current_exe()?)
                        .arg(WAIT)
                        .spawn()?;
                    self.quit = true;
                }
                return Ok(());
            }
            Command::Reopen => {
                let Some(url) = self.closed.pop() else {
                    return Ok(());
                };
                self.draft = None;
                self.panel = None;
                self.spaces.tabs_mut().open(url, false);
            }
            Command::Place { index } => {
                let items = &self.spaces.tabs().items;
                let index = if index == 8 { items.len() - 1 } else { index };
                let Some(id) = items.get(index).map(|tab| tab.id) else {
                    return Ok(());
                };
                return self.command(Command::Select { id });
            }
            Command::Mute { id } => {
                if let (Some(tab), Some(page)) = (self.spaces.get_mut(id), self.pages.get(&id)) {
                    engine::mute(page, !tab.muted)?;
                    tab.muted = !tab.muted;
                }
                return Ok(());
            }
            Command::Zoom { step } => {
                if let (Some(tab), Some(page)) = (self.spaces.get_mut(id), self.pages.get(&id)) {
                    tab.zoom = zoom_step(tab.zoom, step);
                    page.zoom(f64::from(tab.zoom) / 100.)?;
                }
                return Ok(());
            }
            Command::Fullscreen => self.fullscreen = !self.fullscreen,
            Command::Pip => {
                if let Some(page) = self.pages.get(&id) {
                    engine::picture_in_picture(page)?;
                }
                self.panel = None;
            }
            Command::Focus => {
                // The address bar is out of sight on the whole screen.
                self.fullscreen = false;
                focus_address = true;
            }
            Command::New => {
                self.panel = None;
                focus_address = true;
                // An empty tab already shows the start page.
                self.draft = self
                    .pages
                    .contains_key(&id)
                    .then(Draft::default)
                    .or_else(|| {
                        let tab = self.spaces.get_mut(id)?;
                        (!tab.url.is_empty()).then(Draft::default)
                    });
            }
            Command::CloseActive => return self.command(Command::Close { id }),
            Command::Close { id } => {
                self.downloads.borrow_mut().cancel_pending(Some(id));
                if let Some(tab) = self.spaces.get_mut(id)
                    && navigation::allowed(&tab.url)
                {
                    if self.closed.len() == CLOSED_LIMIT {
                        self.closed.remove(0);
                    }
                    self.closed.push(tab.url.clone());
                }
                self.video.take_if(|video| *video == id);
                self.hidden.remove(&id);
                self.forget_questions(id);
                self.guard.forget(id);
                if let Some(page) = self.pages.remove(&id)
                    && self.downloads.borrow().running(Some(id))
                {
                    engine::retire(&page)?;
                    self.retired.insert(id, page);
                }
                self.spaces.tabs_mut().close(id);
                // Closing the last tab leaves an empty one, which is a start page itself.
                let active = self.spaces.tabs().active;
                if self
                    .spaces
                    .get_mut(active)
                    .is_some_and(|tab| tab.url.is_empty())
                {
                    self.draft = None;
                }
            }
            Command::Select { id } => {
                self.panel = None;
                self.spaces.tabs_mut().select(id);
            }
            Command::Next => self.spaces.tabs_mut().cycle(1),
            Command::Previous => self.spaces.tabs_mut().cycle(-1),
            Command::OpenNew { value } => {
                if navigation::resolve(&value, self.startup.search).is_err() {
                    // The line may have been closed while the address was on its way.
                    self.draft = Some(Draft { invalid: true });
                    return self.layout();
                }
                self.draft = None;
                self.spaces.tabs_mut().add();
                return self.command(Command::Navigate { value });
            }
            Command::Navigate { value } => {
                self.panel = None;
                let Ok(url) = navigation::resolve(&value, self.startup.search) else {
                    if let Some(tab) = self.spaces.get_mut(id) {
                        tab.error = Some("invalid");
                    }
                    return self.layout();
                };
                if !self.pages.contains_key(&id) {
                    self.create(id, url.as_str())?;
                } else if let Some(page) = self.pages.get(&id) {
                    page.load_url(url.as_str())?;
                }
                if let Some(tab) = self.spaces.get_mut(id) {
                    tab.error = None;
                }
            }
            Command::Back | Command::Forward | Command::Reload => {
                if let Some(page) = self.pages.get(&id) {
                    let (back, forward) = engine::history(page)?;
                    match command {
                        Command::Back if back => page.go_back()?,
                        Command::Forward if forward => page.go_forward()?,
                        // Reloading before the first address has opened would cancel it
                        // and leave the tab empty.
                        Command::Reload if !navigation::allowed(&page.url()?) => {
                            // A window that a page keeps empty has no address at all.
                            if let Some(tab) =
                                self.spaces.get_mut(id).filter(|tab| !tab.url.is_empty())
                            {
                                page.load_url(&tab.url)?;
                            }
                        }
                        Command::Reload => page.reload()?,
                        _ => {}
                    }
                }
            }
            Command::Language
            | Command::Theme
            | Command::SetTheme { .. }
            | Command::Colors { .. } => {
                let mut next = self.prefs.clone();
                if !matches!(command, Command::Language) {
                    next.colors = None;
                }
                match command {
                    Command::Language => {
                        next.language = match next.language {
                            Language::Ru => Language::En,
                            Language::En => Language::Ru,
                        }
                    }
                    Command::Colors { colors } => {
                        if !colors.valid() {
                            return Err("invalid palette".into());
                        }
                        next.colors = Some(colors);
                    }
                    Command::SetTheme { theme } => next.theme = theme,
                    _ => {
                        next.theme = match next.theme {
                            Theme::System => Theme::Light,
                            Theme::Light => Theme::Dark,
                            Theme::Dark | Theme::Sand | Theme::Ocean => Theme::System,
                        }
                    }
                }
                self.profile.save(&next)?;
                self.locale.set(next.language);
                self.prefs = next;
                return Ok(());
            }
        }
        if self.panel.is_none() {
            self.open_visible()?;
        }
        self.layout()?;
        if focus_address {
            self.shell.focus()?;
            self.shell.evaluate_script(if self.draft.is_some() {
                "window.focusNew()"
            } else {
                "window.focusAddress()"
            })?;
        } else if let Some(page) = self
            .pages
            .get(&self.spaces.tabs().active)
            .filter(|_| self.panel.is_none())
        {
            page.focus()?;
        } else {
            self.shell.focus()?;
        }
        Ok(())
    }

    /// Looks for a new version away from the window thread.
    fn look(&mut self) {
        self.next_check = Instant::now() + UPDATE_PERIOD;
        self.update = Update::Checking;
        self.release = None;
        let proxy = self.proxy.clone();
        std::thread::spawn(move || crate::events::post(&proxy, Event::Checked(update::check())));
    }

    fn show_translation(&mut self, id: Id, url: Option<url::Url>) -> Result<()> {
        let Some(url) = url else {
            if let Some(tab) = self.spaces.get_mut(id) {
                tab.error = Some("translate");
            }
            self.open_visible()?;
            return self.layout();
        };
        let id = self.spaces.tabs_mut().open(url.into(), false);
        self.command(Command::Select { id })
    }

    fn page(&mut self, id: Id, opened: bool) -> Result<WebView> {
        let (_, content) = self.bounds();
        let host = engine::Host {
            window: &self.window,
            proxy: &self.proxy,
            epoch: self.epoch,
            locale: &self.locale,
            windows: &self.windows,
            guard: &self.guard,
        };
        engine::page(&host, &mut self.context, id, content, opened)
    }

    /// Forgets what the page of the tab asked for. Tells whether there was anything.
    fn forget_questions(&self, id: Id) -> bool {
        let gone = self.permissions.borrow_mut().forget(Some(id));
        !gone.is_empty()
    }

    /// What the site on screen asks for. Panels cover both the site and its question.
    fn question(&self) -> Option<permissions::Question> {
        let active = self.spaces.tabs().active;
        (self.panel.is_none() && self.pages.contains_key(&active))
            .then(|| self.permissions.borrow().question(active))
            .flatten()
    }

    fn filters(&self) -> std::path::PathBuf {
        self.profile.root.join("Filters")
    }

    /// Uses the rules prepared earlier at once and brings them up to date when needed.
    fn load_rules(&mut self) {
        let fresh = guard::saved(&self.filters()).is_some_and(|rules| {
            self.lists.updated = rules.updated;
            let fresh = !rules.incomplete;
            self.guard.set_rules(Some(rules));
            fresh
        });
        if !fresh {
            self.refresh_rules(false);
        }
    }

    fn switch_guard(&mut self) {
        if self.options.blocking {
            self.load_rules();
        } else {
            self.guard.set_rules(None);
        }
    }

    fn refresh_rules(&mut self, all: bool) {
        if std::mem::replace(&mut self.lists.busy, true) {
            return;
        }
        let (folder, proxy) = (self.filters(), self.proxy.clone());
        std::thread::spawn(move || {
            let rules = guard::refresh(&folder, all).map(Box::new);
            crate::events::post(&proxy, Event::Rules(rules));
        });
    }

    /// The shield of the page on screen.
    fn shield(&self) -> Option<guard::View> {
        let tabs = self.spaces.tabs();
        let tab = tabs.items.iter().find(|tab| tab.id == tabs.active)?;
        self.pages
            .contains_key(&tab.id)
            .then(|| {
                let open = self.guard_open == Some(tab.id) && self.panel.is_none();
                self.guard
                    .view(tab.id, &tab.url, !self.options.blocking, open)
            })
            .flatten()
    }

    fn list_rights(&mut self) -> Result<()> {
        let proxy = self.proxy.clone();
        permissions::list(self.web_view()?, &proxy)
    }

    fn create(&mut self, id: Id, url: &str) -> Result<()> {
        let page = self.prepare(id, false)?;
        page.load_url(url)?;
        self.pages.insert(id, page);
        Ok(())
    }

    /// A page with everything but an address.
    fn prepare(&mut self, id: Id, opened: bool) -> Result<WebView> {
        let page = self.page(id, opened)?;
        engine::passwords(&page, self.options.passwords)?;
        if self.options.page_zoom != 100 {
            page.zoom(f64::from(self.options.page_zoom) / 100.)?;
        }
        Manager::attach(&self.downloads, &page, id, &self.proxy)?;
        permissions::Manager::attach(&self.permissions, &page, id, &self.proxy)?;
        guard::attach(&self.guard, &page, id, &self.proxy)?;
        permissions::drop_old_refusals(&page, &self.profile.root)?;
        Ok(page)
    }

    /// Puts pages that were out of sight for a while to sleep. Tells whether anything changed.
    fn rest(&mut self) -> Result<bool> {
        if self.options.sleep == 0 {
            return Ok(false);
        }
        let limit = Duration::from_secs(u64::from(self.options.sleep) * 60);
        let visible = if self.panel.is_none() {
            self.spaces.tabs().visible_ids()
        } else {
            vec![self.spaces.tabs().active]
        };
        // A page that waits for the window it opened stays awake.
        let openers: Vec<Id> = self.spaces.all_mut().filter_map(|tab| tab.opener).collect();
        let pages = &self.pages;
        self.hidden
            .retain(|id, _| pages.contains_key(id) && !visible.contains(id));
        let mut changed = false;
        for (&id, page) in &self.pages {
            if visible.contains(&id) || openers.contains(&id) {
                continue;
            }
            let since = *self.hidden.entry(id).or_insert_with(Instant::now);
            let Some(tab) = self.spaces.get_mut(id) else {
                continue;
            };
            if tab.sleeping
                || tab.audio
                || since.elapsed() < limit
                || self.downloads.borrow().running(Some(id))
            {
                continue;
            }
            engine::sleep(page)?;
            tab.sleeping = true;
            changed = true;
        }
        Ok(changed)
    }

    fn release_retired(&mut self) {
        let downloads = self.downloads.borrow();
        self.retired.retain(|id, _| downloads.running(Some(*id)));
    }

    fn confirm_exit(&self) -> bool {
        self.downloads.borrow_mut().update();
        if !self.downloads.borrow().running(None) {
            return true;
        }
        let text = match self.prefs.language {
            Language::Ru => "Загрузка файла ещё не закончена. Закрыть Rux и отменить её?",
            Language::En => "A download is still in progress. Close Rux and cancel it?",
        };
        self.ask(text)
    }

    /// Cancel is the default button and the result of closing the dialog.
    fn ask(&self, text: &str) -> bool {
        let answer = unsafe {
            MessageBoxW(
                Some(HWND(self.window.hwnd() as _)),
                &HSTRING::from(text),
                w!("Rux Browser"),
                MB_OKCANCEL | MB_ICONWARNING | MB_DEFBUTTON2,
            )
        };
        answer == IDOK
    }

    /// Creates views for visible tabs that have an address but no page yet.
    fn open_visible(&mut self) -> Result<()> {
        for visible in self.spaces.tabs().visible_ids() {
            self.hidden.remove(&visible);
            if let Some(tab) = self.spaces.get_mut(visible) {
                tab.sleeping = false;
            }
            if self.pages.contains_key(&visible) {
                continue;
            }
            let Some(url) = self
                .spaces
                .tabs()
                .items
                .iter()
                .find(|t| t.id == visible && !t.url.is_empty())
                .map(|t| t.url.clone())
            else {
                continue;
            };
            self.create(visible, &url)?;
        }
        Ok(())
    }

    /// Every page shares one engine process. Drop the dead views and reopen what is on screen.
    fn engine_lost(&mut self) -> Result<()> {
        self.epoch += 1;
        self.helper = None;
        self.extension_page = None;
        self.extension_busy = false;
        self.pages.clear();
        self.video = None;
        self.retired.clear();
        self.windows.borrow_mut().clear();
        self.permissions.borrow_mut().forget(None);
        self.downloads.borrow_mut().abandon();
        let again = self
            .engine_failure
            .replace(Instant::now())
            .is_some_and(|last| last.elapsed() < Duration::from_secs(10));
        if again {
            // A page may be what kills the engine. Wait for the user this time.
            if let Some(tab) = self.spaces.get_mut(self.spaces.tabs().active) {
                tab.error = Some("crashed");
            }
        } else if self.panel.is_none() {
            self.open_visible()?;
        }
        self.layout()
    }

    fn shell_lost(&mut self, engine: bool) -> Result<()> {
        let now = Instant::now();
        self.shell_failures
            .retain(|t| now.duration_since(*t) < Duration::from_secs(60));
        self.shell_failures.push(now);
        if self.shell_failures.len() > 3 {
            crate::alert(
                "Панель Rux несколько раз подряд завершилась с ошибкой. Окно будет закрыто, список вкладок сохранён.",
            );
            std::process::exit(1);
        }
        if engine {
            self.shell = crate::shell::create(
                &self.window,
                &mut self.shell_context,
                &self.proxy,
                &self.profile.root,
            )?;
            self.shell.zoom(self.options.scale())?;
            self.popup = None;
            self.popup_view = crate::shell::popup(
                &self.window,
                &mut self.shell_context,
                &self.proxy,
                &self.profile.root,
            )?;
            self.popup_view.zoom(self.options.scale())?;
        } else {
            self.shell.reload()?;
        }
        self.layout()
    }

    fn bounds(&self) -> (Rect, Rect) {
        let size = self.window.inner_size();
        let error = self
            .spaces
            .tabs()
            .items
            .iter()
            .find(|t| t.id == self.spaces.tabs().active)
            .is_some_and(|t| t.error.is_some());
        view_bounds(
            size,
            self.window.scale_factor(),
            header_height(
                self.options.header(),
                error,
                self.draft.is_some(),
                self.question().is_some(),
                self.shield().is_some_and(|shield| shield.open),
            ) * self.options.scale(),
            self.options.side() * self.options.scale(),
            self.pages.contains_key(&self.spaces.tabs().active) && self.panel.is_none(),
        )
    }

    /// The page alone takes the whole screen.
    fn immersive(&self) -> bool {
        let active = self.spaces.tabs().active;
        (self.fullscreen || self.video == Some(active))
            && self.panel.is_none()
            && self.draft.is_none()
            && self.question().is_none()
            && self.pages.contains_key(&active)
    }

    fn layout(&self) -> Result<()> {
        let whole = self.fullscreen || self.video == Some(self.spaces.tabs().active);
        if self.window.fullscreen().is_some() != whole {
            self.window
                .set_fullscreen(whole.then_some(Fullscreen::Borderless(None)));
        }
        let (shell, mut content) = self.bounds();
        let immersive = self.immersive();
        if immersive {
            let size = self.window.inner_size();
            content = Rect {
                position: PhysicalPosition::new(0, 0).into(),
                size: PhysicalSize::new(size.width.max(1), size.height.max(1)).into(),
            };
        }
        self.shell.set_visible(!immersive)?;
        self.shell.set_bounds(shell)?;
        let tabs = self.spaces.tabs();
        let scale = self.window.scale_factor();
        let size = content.size.to_physical::<u32>(scale);
        let origin = content.position.to_physical::<i32>(scale);
        let spans = tabs
            .split
            .as_ref()
            .map(|s| s.spans(if s.rows { size.height } else { size.width }));
        let video = self.video.filter(|id| immersive && *id == tabs.active);
        let visible = video.map_or_else(|| tabs.visible_ids(), |id| vec![id]);
        for (&id, page) in &self.pages {
            let Some(index) = visible
                .iter()
                .position(|v| *v == id)
                .filter(|_| self.panel.is_none())
            else {
                page.set_visible(false)?;
                continue;
            };
            let mut bounds = content;
            if let (None, Some(split), Some(spans)) = (video, &tabs.split, &spans) {
                let (offset, length) = spans[index];
                let mut pos = origin;
                let mut area = size;
                if split.rows {
                    pos.y += offset as i32;
                    area.height = length.max(1);
                } else {
                    pos.x += offset as i32;
                    area.width = length.max(1);
                }
                bounds.position = pos.into();
                bounds.size = area.into();
            }
            page.set_bounds(bounds)?;
            page.set_visible(true)?;
            if self.options.left {
                engine::raise(page)?;
            }
        }
        Ok(())
    }

    fn resized(&mut self) -> Result<()> {
        // A video on the new tab has nobody to play for.
        let rest = self.window.is_minimized();
        if rest != self.resting {
            self.resting = rest;
            self.shell
                .evaluate_script(&format!("window.restScene?.({rest})"))?;
        }
        self.layout()?;
        let maximized = self.window.is_maximized();
        if self.maximized != maximized || self.popup.is_some() {
            self.maximized = maximized;
            self.popup = None;
            self.render()?;
        }
        self.show_extension_page(false)
    }

    fn store(&self) -> std::path::PathBuf {
        self.profile.root.join("Extensions")
    }

    fn read_extensions(&self) -> Result<Vec<Extension>> {
        let store = self.store();
        let mut list = self.profile.extensions()?;
        for extension in &mut list {
            extension.details =
                crate::extensions::details(&store.join(&extension.folder), self.prefs.language);
        }
        Ok(list)
    }

    /// Any view of the site engine. Creates a hidden one while no page is open.
    fn web_view(&mut self) -> Result<&WebView> {
        if self.pages.is_empty() && self.helper.is_none() {
            self.helper = Some(self.page(0, false)?);
        }
        self.pages
            .values()
            .next()
            .or(self.helper.as_ref())
            .ok_or_else(|| "no engine".into())
    }

    fn list_extensions(&mut self) -> Result<()> {
        let proxy = self.proxy.clone();
        engine::list_extensions(self.web_view()?, &proxy)
    }

    fn extension(&mut self, action: Action) -> Result<()> {
        self.extension_error = None;
        let source = match action {
            Action::Add { value } => crate::extensions::source(&value),
            Action::Pick { what } => {
                let window = HWND(self.window.hwnd() as _);
                match crate::extensions::pick(window, what) {
                    Some(path) => Some(Source::Path(path)),
                    None => return Ok(()),
                }
            }
            Action::Enable { id, enabled } => {
                let proxy = self.proxy.clone();
                return engine::change_extension(self.web_view()?, id, Some(enabled), &proxy);
            }
            Action::Remove { id } => {
                self.extension_busy = true;
                let proxy = self.proxy.clone();
                return engine::change_extension(self.web_view()?, id, None, &proxy);
            }
            Action::Open { id, page } => {
                let Some(extension) = self.extensions.iter().find(|e| e.id == id) else {
                    return Ok(());
                };
                let (path, area) = match page {
                    crate::extensions::Page::Popup => (&extension.details.popup, (360., 480.)),
                    crate::extensions::Page::Options => (&extension.details.options, (820., 640.)),
                };
                if let Some(path) = path.clone() {
                    let view = engine::extension_page(
                        &self.window,
                        &mut self.context,
                        &self.proxy,
                        &id,
                        &path,
                    )?;
                    self.extension_page = Some((view, page, area));
                }
                return Ok(());
            }
        };
        self.panel = Some(Panel::Extensions);
        if self.extension_busy {
            return Ok(());
        }
        let Some(source) = source else {
            self.extension_error = Some("extensionSource");
            return Ok(());
        };
        self.extension_busy = true;
        let (store, language, proxy) = (self.store(), self.prefs.language, self.proxy.clone());
        std::thread::spawn(move || {
            crate::events::post(
                &proxy,
                Event::ExtensionReady(crate::extensions::prepare(&source, &store, language)),
            );
        });
        Ok(())
    }

    /// Asks before an extension gets access to pages.
    fn confirm_extension(&self, package: &Package) -> bool {
        let mut access = package.access.iter().take(12).cloned().collect::<Vec<_>>();
        if package.access.len() > access.len() {
            access.push("…".into());
        }
        let list = if access.is_empty() {
            "—".into()
        } else {
            access.join("\n")
        };
        let (name, version) = (&package.name, &package.version);
        let text = match self.prefs.language {
            Language::Ru => format!(
                "Установить расширение «{name}» {version}?\n\nЕму нужны права:\n{list}\n\nРасширение с доступом к сайтам может читать и менять их страницы. Ставьте только то, чему доверяете."
            ),
            Language::En => format!(
                "Install the extension “{name}” {version}?\n\nIt asks for:\n{list}\n\nAn extension with access to sites can read and change their pages. Install only what you trust."
            ),
        };
        self.ask(&text)
    }

    /// Shows the open page of an extension below its button.
    fn show_extension_page(&self, focus: bool) -> Result<()> {
        let Some((view, _, (width, height))) = &self.extension_page else {
            return Ok(());
        };
        let scale = self.window.scale_factor();
        let size = self.window.inner_size();
        let edge = (8. * scale) as u32;
        let top = (self.options.header() * self.options.scale() * scale).round() as u32 + edge / 2;
        let width = ((width * scale) as u32)
            .min(size.width.saturating_sub(edge * 2))
            .max(1);
        let height = ((height * scale) as u32)
            .min(size.height.saturating_sub(top + edge))
            .max(1);
        view.set_bounds(Rect {
            position: PhysicalPosition::new(
                size.width.saturating_sub(width + edge) as i32,
                top as i32,
            )
            .into(),
            size: PhysicalSize::new(width, height).into(),
        })?;
        engine::round(view, width as i32, height as i32, (10. * scale) as i32)?;
        view.set_visible(true)?;
        engine::raise(view)?;
        if focus {
            view.focus()?;
        }
        Ok(())
    }

    fn send_icons(&self, icons: &serde_json::Value) -> Result<()> {
        for view in [&self.shell, &self.popup_view] {
            view.evaluate_script(&format!("window.addIcons?.({icons})"))?;
        }
        Ok(())
    }

    fn show_popup(&self) -> Result<()> {
        let Some(popup) = self.popup.as_ref().filter(|popup| popup.height > 0.) else {
            self.popup_view.set_visible(false)?;
            return Ok(());
        };
        let scale = self.window.scale_factor() * self.options.scale();
        let size = self.window.inner_size();
        let pixels = |length: f64| (length.max(0.) * scale).round() as u32;
        let (left, top) = (pixels(popup.x), pixels(popup.y));
        let width = pixels(popup.width)
            .min(size.width.saturating_sub(left))
            .max(1);
        // A short window scrolls the menu.
        let height = pixels(popup.height)
            .min(size.height.saturating_sub(top + pixels(8.)))
            .max(1);
        self.popup_view.set_bounds(Rect {
            position: PhysicalPosition::new(left as i32, top as i32).into(),
            size: PhysicalSize::new(width, height).into(),
        })?;
        engine::round(
            &self.popup_view,
            width as i32,
            height as i32,
            pixels(12.) as i32,
        )?;
        self.popup_view.set_visible(true)?;
        engine::raise(&self.popup_view)
    }

    fn render(&self) -> Result<()> {
        let library = if let Some(Panel::Library(list, page)) = self.panel {
            let mut rows = self.profile.entries(list, page)?;
            let more = rows.len() > crate::storage::PAGE_SIZE;
            rows.truncate(crate::storage::PAGE_SIZE);
            Some(serde_json::json!({"list":list,"page":page,"rows":rows,"more":more}))
        } else {
            None
        };
        let downloads = matches!(self.panel, Some(Panel::Downloads))
            .then(|| serde_json::json!(self.downloads.borrow().items()));
        let state = serde_json::json!({
            "splitOpen":matches!(self.panel,Some(Panel::Split)),
            "spaces": self.spaces.view(),
            "spacesOpen":matches!(self.panel,Some(Panel::Spaces)),
            "commandsOpen": matches!(self.panel,Some(Panel::Palette)),
            "groupsOpen": matches!(self.panel,Some(Panel::Groups)),
            "downloads": downloads,
            "library": library,
            "settings": matches!(self.panel,Some(Panel::Settings)),
            "startup":self.startup,
            "tabs":self.spaces.tabs(),
            "prefs":self.prefs,
            "options":self.options,
            "photoError":self.photo_error,
            "update":self.update,
            "version":env!("CARGO_PKG_VERSION"),
            "maximized":self.maximized,
            "bookmarked":self.spaces.tabs().items.iter().find(|tab| tab.id == self.spaces.tabs().active)
                .is_some_and(|tab| !tab.url.is_empty() && self.profile.bookmarked(&tab.url).unwrap_or(false)),
            "arrivals":!self.downloads.borrow().items().is_empty(),
            "extensions":matches!(self.panel, Some(Panel::Extensions)).then(|| serde_json::json!({
                "items":self.extensions,"busy":self.extension_busy,"error":self.extension_error})),
            "transfers":self.downloads.borrow().running(None),
            "menu":self.popup.as_ref().is_some_and(|popup| popup.menu),
            "draft":self.draft,
            "question":self.question(),
            "shield":self.shield(),
            "lists":self.lists,
            "rights":matches!(self.panel,Some(Panel::Settings)).then_some(&self.rights),
            "home":!self.pages.contains_key(&self.spaces.tabs().active)
        });
        self.shell
            .evaluate_script(&format!("window.render?.({state})"))?;
        self.popup_view
            .evaluate_script(&format!("window.render?.({state})"))?;
        self.show_popup()?;
        self.show_extension_page(false)
    }
}

/// The same steps as in other browsers. Zero stands for a page that was never zoomed.
fn zoom_step(current: u16, step: i8) -> u16 {
    const STEPS: [u16; 15] = [
        25, 33, 50, 67, 75, 80, 90, 100, 110, 125, 150, 175, 200, 250, 300,
    ];
    let current = if current == 0 { 100 } else { current };
    match step {
        0 => 100,
        1.. => *STEPS.iter().find(|s| **s > current).unwrap_or(&300),
        _ => *STEPS.iter().rev().find(|s| **s < current).unwrap_or(&25),
    }
}

/// Heights match `#status`, `#newTab`, `#question` and `#shieldLine` in style.css.
fn header_height(base: f64, error: bool, draft: bool, question: bool, shield: bool) -> f64 {
    base + if error { 32. } else { 0. }
        + if draft { 56. } else { 0. }
        + if question { 52. } else { 0. }
        + if shield { 52. } else { 0. }
}

fn view_bounds(
    size: PhysicalSize<u32>,
    scale: f64,
    header: f64,
    side: f64,
    show_content: bool,
) -> (Rect, Rect) {
    let header = (header * scale).round() as u32;
    let split = header.min(size.height);
    let side = ((side * scale).round() as u32).min(size.width);
    let rect = |left: u32, top: u32, height| Rect {
        position: PhysicalPosition::new(left as i32, top as i32).into(),
        size: PhysicalSize::new((size.width - left).max(1), height).into(),
    };
    (
        rect(
            0,
            0,
            // A tab column needs the whole height. The page lies above the panel then.
            if show_content && side == 0 {
                split.max(1)
            } else {
                size.height.max(1)
            },
        ),
        rect(side, split, size.height.saturating_sub(split).max(1)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zoom_moves_by_known_steps_and_stops_at_the_ends() {
        assert_eq!(zoom_step(0, 1), 110);
        assert_eq!(zoom_step(0, -1), 90);
        assert_eq!(zoom_step(105, 1), 110);
        assert_eq!(zoom_step(300, 1), 300);
        assert_eq!(zoom_step(25, -1), 25);
        assert_eq!(zoom_step(175, 0), 100);
    }
    #[test]
    fn layout_respects_scaled_toolbar_and_panel_bounds() {
        for (scale, normal, warning) in [
            (1., 90, 122),
            (1.25, 113, 153),
            (1.5, 135, 183),
            (1.75, 158, 214),
            (2., 180, 244),
        ] {
            for (error, offset) in [(false, normal), (true, warning)] {
                let size = PhysicalSize::new(1200, 900);
                let (shell, web) = view_bounds(
                    size,
                    scale,
                    header_height(90., error, false, false, false),
                    0.,
                    true,
                );
                assert_eq!(shell.size.to_physical::<u32>(scale).height, offset);
                assert_eq!(web.position.to_physical::<i32>(scale).y, offset as i32);
                assert_eq!(web.size.to_physical::<u32>(scale).height, 900 - offset);
                let (panel, _) = view_bounds(
                    size,
                    scale,
                    header_height(90., error, false, false, false),
                    0.,
                    false,
                );
                assert_eq!(panel.size.to_physical::<u32>(scale), size);
            }
        }
        let size = PhysicalSize::new(1000, 800);
        let (shell, web) = view_bounds(size, 1.5, 50., 220., true);
        assert_eq!(shell.size.to_physical::<u32>(1.5), size);
        assert_eq!(
            web.position.to_physical::<i32>(1.5),
            PhysicalPosition::new(330, 75)
        );
        assert_eq!(
            web.size.to_physical::<u32>(1.5),
            PhysicalSize::new(670, 725)
        );
        assert_eq!(header_height(90., false, true, false, false), 146.);
        assert_eq!(header_height(90., true, true, false, false), 178.);
        assert_eq!(header_height(90., false, false, true, false), 142.);
        let (shell, web) = view_bounds(
            PhysicalSize::new(0, 0),
            2.,
            header_height(90., true, true, true, false),
            0.,
            true,
        );
        for view in [shell, web] {
            assert_eq!(view.size.to_physical::<u32>(2.), PhysicalSize::new(1, 1));
        }
    }
}
