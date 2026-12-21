use crate::{
    engine::Result,
    events::{Event, Proxy, post},
    navigation,
    tabs::Id,
};
use serde::Serialize;
use std::{
    cell::{Cell, RefCell},
    fs,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    rc::Rc,
};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::core::{HSTRING, Interface, PWSTR};
use wry::{WebView, WebViewExtWindows};

#[derive(Serialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum State {
    Pending,
    Running,
    Completed,
    Cancelled,
    Failed,
}

#[derive(Serialize)]
pub struct Item {
    id: u64,
    name: String,
    origin: String,
    destination: String,
    state: State,
    bytes: i64,
    total: i64,
    error: Option<i32>,
    #[serde(skip)]
    tab: Id,
    #[serde(skip)]
    source: String,
    #[serde(skip)]
    navigation_id: u64,
    #[serde(skip)]
    pending: Option<Decision>,
    #[serde(skip)]
    operation: Option<ICoreWebView2DownloadOperation>,
}

// All COM objects stay on the owning UI thread. A dropped prompt declines the file.
struct Decision {
    args: ICoreWebView2DownloadStartingEventArgs,
    deferral: ICoreWebView2Deferral,
}

impl Drop for Decision {
    fn drop(&mut self) {
        unsafe {
            let _ = self.deferral.Complete();
        }
    }
}

#[derive(Default)]
pub struct Manager {
    items: Vec<Item>,
    next: u64,
}
pub type Downloads = Rc<RefCell<Manager>>;

fn filename(suggested: &str) -> String {
    let name = Path::new(suggested)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("");
    let stem = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_uppercase();
    let device = matches!(
        stem.as_str(),
        "CON" | "PRN" | "NUL" | "AUX" | "CONIN$" | "CONOUT$"
    ) || ((stem.starts_with("COM") || stem.starts_with("LPT"))
        && stem.chars().count() == 4);
    if device
        || stem.is_empty()
        || name.len() > 160
        || name.ends_with(['.', ' '])
        || name.chars().any(|c| {
            c.is_control()
                || "<>:\"/\\|?*".contains(c)
                || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
        })
    {
        return "download.bin".into();
    }
    name.into()
}

fn destination(root: &Path, name: &str) -> std::io::Result<PathBuf> {
    // WebView2 overwrites existing targets. Reserve a fresh directory atomically.
    let folder = root.join("Downloads");
    fs::create_dir_all(&folder)?;
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    for suffix in 0..100 {
        let dir = folder.join(format!("{timestamp}-{suffix}"));
        match fs::create_dir(&dir) {
            Ok(()) => return Ok(dir.join(name)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(std::io::ErrorKind::AlreadyExists.into())
}

impl Manager {
    pub fn attach(manager: &Downloads, view: &WebView, tab: Id, proxy: &Proxy) -> Result<()> {
        let weak = Rc::downgrade(manager);
        let proxy = proxy.clone();
        unsafe {
            let mut token = 0;
            let navigation_id = Rc::new(Cell::new(0));
            let current = navigation_id.clone();
            view.webview().add_NavigationStarting(
                &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                    if let Some(args) = args {
                        let mut id = 0;
                        args.NavigationId(&mut id)?;
                        current.set(id);
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            view.webview()
                .cast::<ICoreWebView2_4>()?
                .add_DownloadStarting(
                    &DownloadStartingEventHandler::create(Box::new(move |_, args| {
                        let Some(args) = args else { return Ok(()) };
                        args.SetCancel(true)?;
                        args.SetHandled(true)?;
                        let Some(manager) = weak.upgrade() else {
                            return Ok(());
                        };
                        let Ok(mut manager) = manager.try_borrow_mut() else {
                            return Ok(());
                        };
                        if manager.enqueue(args, tab, navigation_id.get()).is_ok() {
                            post(&proxy, Event::Status(tab, None));
                            post(&proxy, Event::Command(crate::events::Command::Downloads));
                        } else {
                            post(&proxy, Event::Status(tab, Some("download")));
                        }
                        Ok(())
                    })),
                    &mut token,
                )?;
        }
        Ok(())
    }

    fn enqueue(
        &mut self,
        args: ICoreWebView2DownloadStartingEventArgs,
        tab: Id,
        navigation_id: u64,
    ) -> Result<()> {
        if self.items.iter().filter(|i| i.operation.is_some()).count() >= 8 {
            return Err("queue full".into());
        }
        unsafe {
            let operation = args.DownloadOperation()?;
            let mut raw = PWSTR::null();
            operation.Uri(&mut raw)?;
            let source = take_pwstr(raw);
            if !navigation::allowed(&source) {
                return Err("invalid source".into());
            }
            // The runtime can reissue DownloadStarting when the server truncates a response.
            // Never authorize a second write for an unresolved transfer.
            if let Some(previous) = self.items.iter_mut().find(|i| {
                i.tab == tab
                    && i.navigation_id == navigation_id
                    && i.source == source
                    && i.state == State::Running
            }) {
                previous.refresh()?;
                if previous.state == State::Running {
                    if let Some(op) = previous.operation.take() {
                        let _ = op.Cancel();
                    }
                    previous.state = State::Failed;
                    return Ok(());
                }
            }
            let origin = url::Url::parse(&source)?.origin().ascii_serialization();
            args.ResultFilePath(&mut raw)?;
            let name = filename(&take_pwstr(raw));
            let mut total = -1;
            operation.TotalBytesToReceive(&mut total)?;
            let deferral = args.GetDeferral()?;
            self.next += 1;
            self.items.insert(
                0,
                Item {
                    id: self.next,
                    tab,
                    navigation_id,
                    name,
                    origin,
                    source,
                    destination: String::new(),
                    state: State::Pending,
                    bytes: 0,
                    total,
                    error: None,
                    pending: Some(Decision { args, deferral }),
                    operation: Some(operation),
                },
            );
        }
        if self.items.len() > 100
            && let Some(i) = self.items.iter().rposition(|i| i.operation.is_none())
        {
            self.items.remove(i);
        }
        Ok(())
    }

    pub fn decide(&mut self, id: u64, accept: bool, root: &Path, proxy: &Proxy) -> Result<()> {
        let Some(item) = self.items.iter_mut().find(|i| i.id == id) else {
            return Ok(());
        };
        if !accept {
            return item.cancel();
        }
        let Some(decision) = item.pending.take() else {
            return Ok(());
        };
        let result = item.start(&decision, root, proxy);
        if result.is_err() {
            item.state = State::Failed;
            item.operation = None;
        }
        drop(decision);
        result
    }

    pub fn update(&mut self) {
        for item in &mut self.items {
            if item.state == State::Running && item.refresh().is_err() {
                item.state = State::Failed;
                if let Some(op) = item.operation.take() {
                    unsafe {
                        let _ = op.Cancel();
                    }
                }
            }
        }
    }

    pub fn running(&self, tab: Option<Id>) -> bool {
        self.items
            .iter()
            .any(|i| i.state == State::Running && tab.is_none_or(|id| id == i.tab))
    }

    /// The engine that carried these transfers is gone.
    pub fn abandon(&mut self) {
        for item in &mut self.items {
            if item.operation.take().is_some() {
                item.pending.take();
                item.state = State::Failed;
            }
        }
    }

    pub fn cancel_pending(&mut self, tab: Option<Id>) {
        for i in &mut self.items {
            if tab.is_none_or(|id| id == i.tab) && (i.pending.is_some() || tab.is_none()) {
                let _ = i.cancel();
            }
        }
    }

    /// Selects a finished file in Explorer. The file itself is never opened.
    pub fn reveal(&self, id: u64) -> Result<()> {
        let Some(item) = self
            .items
            .iter()
            .find(|i| i.id == id && i.state == State::Completed)
        else {
            return Ok(());
        };
        let path = Path::new(&item.destination);
        if !path.is_file() {
            return Err("file is gone".into());
        }
        let explorer = PathBuf::from(std::env::var_os("SystemRoot").ok_or("missing SystemRoot")?)
            .join("explorer.exe");
        // Explorer parses its own command line. `filename` rejects quotes in names.
        std::process::Command::new(explorer)
            .raw_arg(format!("/select,\"{}\"", path.display()))
            .spawn()?;
        Ok(())
    }

    pub fn items(&self) -> &[Item] {
        &self.items
    }
}

impl Item {
    fn start(&mut self, decision: &Decision, root: &Path, proxy: &Proxy) -> Result<()> {
        let op = self.operation.as_ref().ok_or("missing operation")?;
        let progress = proxy.clone();
        let state = proxy.clone();
        let path = destination(root, &self.name)?;
        let mut token = 0;
        unsafe {
            op.add_BytesReceivedChanged(
                &BytesReceivedChangedEventHandler::create(Box::new(move |_, _| {
                    post(&progress, Event::Transfer);
                    Ok(())
                })),
                &mut token,
            )?;
            op.add_StateChanged(
                &StateChangedEventHandler::create(Box::new(move |_, _| {
                    post(&state, Event::Transfer);
                    Ok(())
                })),
                &mut token,
            )?;
            decision
                .args
                .SetResultFilePath(&HSTRING::from(path.as_os_str()))?;
            decision.args.SetCancel(false)?;
        }
        self.destination = path.display().to_string();
        self.state = State::Running;
        post(proxy, Event::Transfer);
        Ok(())
    }

    fn cancel(&mut self) -> Result<()> {
        if self.state == State::Running {
            self.refresh()?;
            if let Some(op) = &self.operation {
                unsafe {
                    op.Cancel()?;
                }
            }
        }
        if self.operation.take().is_some() {
            self.pending.take();
            self.state = State::Cancelled;
        }
        Ok(())
    }

    fn refresh(&mut self) -> Result<()> {
        let Some(op) = &self.operation else {
            return Ok(());
        };
        let mut state = COREWEBVIEW2_DOWNLOAD_STATE::default();
        unsafe {
            op.State(&mut state)?;
            op.BytesReceived(&mut self.bytes)?;
            op.TotalBytesToReceive(&mut self.total)?;
            match state {
                COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED => self.state = State::Completed,
                COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED => {
                    let mut reason = COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON::default();
                    op.InterruptReason(&mut reason)?;
                    if reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_CANCELED {
                        self.state = State::Cancelled;
                    } else {
                        self.state = State::Failed;
                        self.error = Some(reason.0);
                    }
                }
                _ => return Ok(()),
            }
        }
        self.operation = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restricts_names_to_safe_leaf() {
        assert_eq!(filename(r"C:\Test\file.txt"), "file.txt");
        for bad in [
            "..",
            "COM1.txt",
            "aux",
            "bad:stream",
            "bad. ",
            "test\u{202e}exe.txt",
        ] {
            assert_eq!(filename(bad), "download.bin");
        }
    }
}
