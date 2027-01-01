#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod downloads;
mod engine;
mod events;
mod extensions;
mod frame;
mod guard;
mod navigation;
mod permissions;
mod shell;
mod storage;
mod tabs;
mod update;
mod wallpaper;

fn alert(text: &str) {
    unsafe {
        windows::Win32::UI::WindowsAndMessaging::MessageBoxW(
            None,
            &windows::core::HSTRING::from(text),
            windows::core::w!("Rux Browser"),
            windows::Win32::UI::WindowsAndMessaging::MB_ICONERROR,
        );
    }
}

fn main() {
    if let Err(error) = app::run() {
        eprintln!("Rux startup: {error}");
        alert(&format!(
            "Не удалось открыть Rux Browser. Проверьте WebView2 Runtime и доступ на запись к папке программы.\n\n{error}"
        ));
        std::process::exit(1);
    }
}
