#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod downloads;
mod engine;
mod events;
mod navigation;
mod shell;
mod storage;
mod tabs;

fn main() {
    if let Err(error) = app::run() {
        eprintln!("Rux startup: {error}");
        let message = windows::core::HSTRING::from(format!(
            "Не удалось открыть Rux Browser. Проверьте WebView2 Runtime и доступ на запись к папке программы.\n\n{error}"
        ));
        unsafe {
            windows::Win32::UI::WindowsAndMessaging::MessageBoxW(
                None,
                &message,
                windows::core::w!("Rux Browser"),
                windows::Win32::UI::WindowsAndMessaging::MB_ICONERROR,
            );
        }
        std::process::exit(1);
    }
}
