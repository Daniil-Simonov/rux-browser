# Rux Browser · 12 декабря 2026

Схема 3. Проверены fmt, check, Clippy, десять тестов и release-сборка. В отдельном профиле .qa/check-dec12 после перезапуска восстановлены три страницы в исходном порядке и выбранная первая вкладка. Проверен выбор Bing и адрес поиска после перезапуска.

Следующий шаг — реализовать менеджер загрузок.

## Окружение

Windows 11 x64, MSVC 2022, Windows SDK, WebView2 Evergreen. Из E:\rux-browser используйте scripts\cargo.cmd с локальным Rust в .tools. Проверки описаны в TESTING.md. Рабочий EXE — target\release\rux-browser.exe. При блокировке открытым окном используйте --target-dir target/development. Сначала читайте AGENTS.md и TASKS.md, сверяйте записи с Git.
