use crate::{
    downloads::{Downloads, Manager},
    engine::{self, Result},
    events::{Command, Event, Proxy},
    navigation,
    storage::{Collection, Language, Options, Preferences, Profile, Startup, Theme},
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
    time::{Duration, Instant},
};
use tao::{
    dpi::{LogicalSize, PhysicalPosition, PhysicalSize},
    event::{Event as NativeEvent, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    platform::windows::WindowExtWindows,
    window::{Fullscreen, Window, WindowBuilder},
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
        .build(&events)?;
    let mut shell_context = WebContext::new(Some(profile.root.join("Interface")));
    let shell = crate::shell::create(&window, &mut shell_context, &proxy)?;
    let context = WebContext::new(Some(profile.root.join("Web")));
    let clock = proxy.clone();
    std::thread::spawn(move || {
        while clock.send_event(Event::Tick).is_ok() {
            std::thread::sleep(Duration::from_secs(20));
        }
    });
    let mut app = App {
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
            } => app.layout(),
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
}

#[derive(Clone, Copy, Default, serde::Serialize)]
struct Draft {
    /// The last address was rejected.
    invalid: bool,
}

const CLOSED_LIMIT: usize = 25;

struct App {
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
    in_page: Option<(Id, Instant)>,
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
                if matches!(self.panel, Some(Panel::Palette)) && query.len() <= 640 {
                    self.search.send(query)?;
                }
                return Ok(());
            }
            Event::Matches(result) => {
                if matches!(self.panel, Some(Panel::Palette)) {
                    self.shell
                        .evaluate_script(&format!("window.libraryMatches?.({result})"))?;
                }
                return Ok(());
            }
            Event::Command(command) => self.command(command)?,
            Event::EngineLost(epoch) if epoch == self.epoch => self.engine_lost()?,
            Event::EngineLost(_) => return Ok(()),
            Event::ShellLost(engine) => self.shell_lost(engine)?,
            Event::Tick => {
                let due = self.options.updates && Instant::now() >= self.next_check;
                if due && !matches!(self.update, Update::Ready(_) | Update::Downloading(_)) {
                    self.look();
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
                self.helper = None;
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
                    }
                    (tab.back, tab.forward) = engine::history(view)?;
                }
            }
            Event::OpenTab {
                opener,
                url,
                background,
            } => {
                let tabs = self.spaces.tabs_mut();
                if !tabs.items.iter().any(|t| t.id == opener) {
                    return Ok(());
                }
                let id = tabs.open(url, background);
                if !background {
                    self.command(Command::Select { id })?;
                }
            }
            Event::InPage(id) => {
                if let (Some(tab), Some(view)) = (self.spaces.get_mut(id), self.pages.get(&id)) {
                    let url = view.url()?;
                    // An anchor inside the same page is not a separate visit.
                    let page = |address: &str| address.split('#').next().map(str::to_owned);
                    if page(&url) != page(&tab.url) {
                        // Maps and similar pages rewrite the address while the user moves around.
                        // A quick series of changes stays one visit with the last address.
                        let series = self.in_page.replace((id, Instant::now())).is_some_and(
                            |(tab, last)| tab == id && last.elapsed() < Duration::from_secs(2),
                        );
                        if !series || !self.profile.move_latest(&tab.url, &url, &tab.title)? {
                            self.profile.record(Collection::History, &url, &tab.title)?;
                        }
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
            Command::Settings => self.panel = Some(Panel::Settings),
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
                    self.profile
                        .record(Collection::Bookmarks, &tab.url, &tab.title)?;
                    self.panel = Some(Panel::Library(Collection::Bookmarks, 0));
                }
            }
            Command::ClearHistory => {
                if matches!(self.panel, Some(Panel::Library(Collection::History, _))) {
                    self.profile.clear_history()?;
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
            Command::Ready | Command::Find { .. } | Command::Dashboard { .. } => {}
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
                }
                self.options = options;
                return self.layout();
            }
            Command::ClearPasswords => {
                if !matches!(self.panel, Some(Panel::Settings)) {
                    return Ok(());
                }
                if let Some(page) = self.pages.values().next() {
                    engine::clear_passwords(page, &self.proxy)?;
                } else {
                    let page = self.page(0)?;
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
                    .spaces
                    .get_mut(id)
                    .is_some_and(|tab| !tab.url.is_empty())
                    .then(Draft::default);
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
                    self.draft = Some(Draft { invalid: true });
                    return Ok(());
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

    fn page(&mut self, id: Id) -> Result<WebView> {
        let (_, content) = self.bounds();
        engine::page(
            &self.window,
            &mut self.context,
            id,
            &self.proxy,
            content,
            self.epoch,
            &self.locale,
        )
    }

    fn create(&mut self, id: Id, url: &str) -> Result<()> {
        let page = self.page(id)?;
        engine::passwords(&page, self.options.passwords)?;
        if self.options.page_zoom != 100 {
            page.zoom(f64::from(self.options.page_zoom) / 100.)?;
        }
        Manager::attach(&self.downloads, &page, id, &self.proxy)?;
        page.load_url(url)?;
        self.pages.insert(id, page);
        Ok(())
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
        let pages = &self.pages;
        self.hidden
            .retain(|id, _| pages.contains_key(id) && !visible.contains(id));
        let mut changed = false;
        for (&id, page) in &self.pages {
            if visible.contains(&id) {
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
        // Cancel is the default button and the result of closing the dialog.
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
        self.pages.clear();
        self.video = None;
        self.retired.clear();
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
            self.shell = crate::shell::create(&self.window, &mut self.shell_context, &self.proxy)?;
            self.shell.zoom(self.options.scale())?;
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
            header_height(self.options.header(), error, self.draft.is_some())
                * self.options.scale(),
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
            "update":self.update,
            "version":env!("CARGO_PKG_VERSION"),
            "draft":self.draft,
            "home":!self.pages.contains_key(&self.spaces.tabs().active)
        });
        self.shell
            .evaluate_script(&format!("window.render?.({state})"))?;
        Ok(())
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

/// Heights match `#status` and `#newTab` in shell.css.
fn header_height(base: f64, error: bool, draft: bool) -> f64 {
    base + if error { 32. } else { 0. } + if draft { 56. } else { 0. }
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
                let (shell, web) =
                    view_bounds(size, scale, header_height(90., error, false), 0., true);
                assert_eq!(shell.size.to_physical::<u32>(scale).height, offset);
                assert_eq!(web.position.to_physical::<i32>(scale).y, offset as i32);
                assert_eq!(web.size.to_physical::<u32>(scale).height, 900 - offset);
                let (panel, _) =
                    view_bounds(size, scale, header_height(90., error, false), 0., false);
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
        assert_eq!(header_height(90., false, true), 146.);
        assert_eq!(header_height(90., true, true), 178.);
        let (shell, web) = view_bounds(
            PhysicalSize::new(0, 0),
            2.,
            header_height(90., true, true),
            0.,
            true,
        );
        for view in [shell, web] {
            assert_eq!(view.size.to_physical::<u32>(2.), PhysicalSize::new(1, 1));
        }
    }
}
