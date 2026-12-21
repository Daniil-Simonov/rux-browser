use crate::{
    downloads::{Downloads, Manager},
    engine::{self, Result},
    events::{Command, Event, Proxy},
    navigation,
    storage::{Collection, Language, Preferences, Profile, Startup, Theme},
    tabs::{
        Id,
        spaces::{Snapshot, Workspaces},
    },
};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};
use tao::{
    dpi::{LogicalSize, PhysicalPosition, PhysicalSize},
    event::{Event as NativeEvent, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    platform::windows::WindowExtWindows,
    window::{Window, WindowBuilder},
};
use windows::{
    Win32::{
        Foundation::HWND,
        UI::WindowsAndMessaging::{IDOK, MB_DEFBUTTON2, MB_ICONWARNING, MB_OKCANCEL, MessageBoxW},
    },
    core::{HSTRING, w},
};
use wry::{Rect, WebContext, WebView};

pub fn run() -> Result<()> {
    let events = EventLoopBuilder::<Event>::with_user_event().build();
    let proxy = events.create_proxy();
    let profile = Profile::open()?;
    let prefs = profile.read()?;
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
    let mut app = App {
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

struct App {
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
            Command::Focus => focus_address = true,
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
                    let (_, content) = self.bounds();
                    let view = engine::page(
                        &self.window,
                        &mut self.context,
                        id,
                        &self.proxy,
                        content,
                        self.epoch,
                    )?;
                    Manager::attach(&self.downloads, &view, id, &self.proxy)?;
                    view.load_url(url.as_str())?;
                    self.pages.insert(id, view);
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
            let (_, content) = self.bounds();
            let page = engine::page(
                &self.window,
                &mut self.context,
                visible,
                &self.proxy,
                content,
                self.epoch,
            )?;
            Manager::attach(&self.downloads, &page, visible, &self.proxy)?;
            page.load_url(&url)?;
            self.pages.insert(visible, page);
        }
        Ok(())
    }

    /// Every page shares one engine process. Drop the dead views and reopen what is on screen.
    fn engine_lost(&mut self) -> Result<()> {
        self.epoch += 1;
        self.pages.clear();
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
            header_height(error, self.draft.is_some()),
            self.pages.contains_key(&self.spaces.tabs().active) && self.panel.is_none(),
        )
    }

    fn layout(&self) -> Result<()> {
        let (shell, content) = self.bounds();
        self.shell.set_bounds(shell)?;
        let tabs = self.spaces.tabs();
        let scale = self.window.scale_factor();
        let size = content.size.to_physical::<u32>(scale);
        let origin = content.position.to_physical::<i32>(scale);
        let spans = tabs
            .split
            .as_ref()
            .map(|s| s.spans(if s.rows { size.height } else { size.width }));
        let visible = tabs.visible_ids();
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
            if let (Some(split), Some(spans)) = (&tabs.split, &spans) {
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
            "draft":self.draft,
            "home":!self.pages.contains_key(&self.spaces.tabs().active)
        });
        self.shell
            .evaluate_script(&format!("window.render?.({state})"))?;
        Ok(())
    }
}

/// Heights match `#status` and `#newTab` in shell.css.
fn header_height(error: bool, draft: bool) -> f64 {
    90. + if error { 32. } else { 0. } + if draft { 56. } else { 0. }
}

fn view_bounds(
    size: PhysicalSize<u32>,
    scale: f64,
    header: f64,
    show_content: bool,
) -> (Rect, Rect) {
    let header = (header * scale).round() as u32;
    let split = header.min(size.height);
    let rect = |top: u32, height| Rect {
        position: PhysicalPosition::new(0, top as i32).into(),
        size: PhysicalSize::new(size.width.max(1), height).into(),
    };
    (
        rect(
            0,
            if show_content {
                split.max(1)
            } else {
                size.height.max(1)
            },
        ),
        rect(split, size.height.saturating_sub(split).max(1)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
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
                let (shell, web) = view_bounds(size, scale, header_height(error, false), true);
                assert_eq!(shell.size.to_physical::<u32>(scale).height, offset);
                assert_eq!(web.position.to_physical::<i32>(scale).y, offset as i32);
                assert_eq!(web.size.to_physical::<u32>(scale).height, 900 - offset);
                let (panel, _) = view_bounds(size, scale, header_height(error, false), false);
                assert_eq!(panel.size.to_physical::<u32>(scale), size);
            }
        }
        assert_eq!(header_height(false, true), 146.);
        assert_eq!(header_height(true, true), 178.);
        let (shell, web) =
            view_bounds(PhysicalSize::new(0, 0), 2., header_height(true, true), true);
        for view in [shell, web] {
            assert_eq!(view.size.to_physical::<u32>(2.), PhysicalSize::new(1, 1));
        }
    }
}
