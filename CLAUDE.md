# Rux Browser: памятка для Claude

Настольный браузер для Windows x64: Rust, Tao, Wry, системный WebView2, SQLite. Общаемся и ведём записи по-русски.
Общие правила проекта также в AGENTS.md (обязательны). Подробная передача в HANDOFF.md, при расхождении верь коду.

## Начало сеанса

1. Прочитай PROGRESS.md, выполни `git status` и `git log -3 --oneline`. Продолжай с пункта «Следующий шаг».
2. Не перечитывай весь код, ищи нужное по карте ниже.
3. Незакоммиченные изменения не удаляй, сначала покажи владельцу.

## Правила владельца

- База готова, с 22.12.2026 владелец сам заказывает новые функции и вид. Без его просьбы новое, включая Rux Notes, не начинать.
- Приоритет: вылеты и потеря данных, затем сломанное, затем недостающее в базе.
- Одна задача за раз. После каждой: тесты, проверка запуска, обновление PROGRESS.md, коммит. По AGENTS.md кратко обновляются также STATUS.md и TASKS.md.
- Изменилась структура: обнови карту здесь.
- Не переписывать то, что работает. Вид держать на уровне Chrome, Edge и Яндекса: иконки из `ui/icons.js`, а не символы Unicode.
- Не говорить «готово» без проверки. Непроверенное так и называть.
- Пароли, ключи, профили `RuxData` в git не добавлять.
- Остановиться и спросить: смена движка или архитектуры, удаление функции или данных пользователя, платный сервис, отправка кода в интернет.

## Карта проекта

| Функция | Файлы |
|---|---|
| Окно, цикл событий, выполнение команд, размещение страниц | `src/main.rs`, `src/app.rs` (`handle`, `command`, `layout`, `render`) |
| Команды панели и события движка | `src/events.rs` |
| Создание страницы WebView2, события, сочетания клавиш, назад/вперёд | `src/engine.rs` (`page`, `history`, `shortcuts`) |
| Адресная строка: адрес или поиск, допустимые схемы | `src/navigation.rs` (`resolve`, `allowed`), `ui/shell.js` |
| Вкладки: порядок, выбор, закрытие, закрепление | `src/tabs.rs`, `ui/tabs.js` |
| Строка новой вкладки по «+» | `src/app.rs` (`Draft`, `OpenNew`), `ui/shell.js` (`drawNewTab`), высота в `header_height` и `#newTab` |
| Группы вкладок | `src/tabs/groups.rs`, `ui/tabs.js` |
| Окно без заголовка, кнопки окна | `src/frame.rs` (рамка остаётся системной), `#controls` и `app-region` в `ui/style.css`, `Command::Window` |
| Меню «⋮» и подсказки адреса | отдельный маленький WebView: `ui/popup.html`, `ui/popup.js`, `src/app.rs` (`Popup`, `show_popup`); список подсказок `ui/suggest.js` |
| Иконки и значки сайтов | `ui/icons.js`, `src/storage/icons.rs`, `Event::Icon` |
| Обои новой вкладки и их цвета | `ui/scenes.js`; имя обоев добавить в `Backdrop` (`src/storage/options.rs`) и в подписи `ui/options.js` |
| Своё фото, GIF и видео на обои, кадр и фильтры (`lens`) | `src/wallpaper.rs`, `Command::Photo`, раздача `/wallpaper` в `src/shell.rs`, `drawPhoto` в `ui/options.js`, цвета `paletteOf` и `scheme` в `ui/themes.js` |
| Блокировка рекламы | `src/guard.rs` (списки, правила, перехват), `Command::Guard*`, `Event::Rules`, `App::shield`, `ui/guard.js`, высота в `header_height` и `#shieldLine`, списки в `RuxData/Filters` |
| Разрешения сайтов (камера, микрофон и др.) | `src/permissions.rs`, `Command::Permit`, `Command::SetRight`, `ui/permissions.js`, высота в `header_height` и `#question` |
| Окна, открытые страницей, вход через другие сервисы | `src/engine.rs` (`Opening`), `src/app.rs` (`OpenWindow`, `CloseWindow`), `Tab::opener` |
| Расширения | `src/extensions.rs` (источник, распаковка, описание), `src/storage/addons.rs`, `src/engine.rs` (`add_extension`, `extension_page`), `src/app.rs` (`extension`), `ui/extensions.js` |
| Рабочие пространства, формат снимка сеанса | `src/tabs/spaces.rs`, `ui/spaces.js` |
| Rux Split | `src/tabs/split.rs`, `ui/split.js` |
| Профиль, миграции SQLite, настройки | `src/storage.rs` |
| Восстановление вкладок (чтение и запись) | `src/storage/session.rs` |
| История и закладки | `src/storage/library.rs`, `ui/shell.js` (`drawLibrary`) |
| Загрузки | `src/downloads.rs`, `ui/shell.js` (`drawTransfers`) |
| Палитра Ctrl+K | `ui/commands.js`, поиск в `src/storage/library.rs` (`find`) |
| Настройки вида, поведения, быстрые ссылки | `src/storage/options.rs` (`Options`), `ui/options.js`, `ui/style.css` (высоты `--row` и `--tools` совпадают с `Options::header`) |
| Масштаб, звук, полный экран, видео поверх окон, сон вкладок, меню страницы, пароли | `src/engine.rs`, `src/app.rs` (`rest`, `immersive`) |
| Перевод | `src/navigation.rs` (`translate_page`, `translate_text`), `Event::Translate` |
| Обновление и выпуск | `src/update.rs`, `.github/workflows/release.yml` (метка `vX.Y.Z`), текст страницы выпуска `.github/release-notes.md` и `release-notes.yml`, тест `tests/gui/update.mjs` |
| Установщик, значок и сведения о файле | `installer/rux.iss` (Inno Setup 6), `installer/rux.ico`, `build.rs`. Собирается в `release.yml` |
| Перерисовка панели не мешает нажатию мышью | `ui/hold.js` |
| Темы | `ui/themes.js` (`colorsOf`, `paint`), начало `ui/style.css` |
| Стартовая страница и виджеты | `ui/dashboard.js`, `ui/widgets.js`, `src/storage/dashboard.rs` |
| Весь вид | `ui/style.css` |
| Раздача ресурсов панели, CSP, проверка источника команд | `src/shell.rs`. Новый файл из `ui/` надо добавить в `asset` |
| Разметка, строки RU/EN, связь с Rust | `ui/shell.html`, `ui/shell.js` (`strings`, `render`) |
| Тесты | Rust рядом с кодом в `src/`, JS в `tests/*.mjs`, сервер страниц `tests/download_server.py` |
| Проверка настоящего окна | `tests/gui/base.mjs` (сценарии), `tests/gui/harness.mjs` (запуск копии EXE в `.qa`, управление через отладочный порт) |

Путь команды: `send()` в панели → `src/shell.rs` → `App::command` → модель и SQLite → `window.render(state)`.

## Команды (PowerShell, из корня)

```powershell
.\scripts\cargo.cmd build --release --locked --target-dir target/development
.\target\development\release\rux-browser.exe
.\scripts\verify.ps1        # всё сразу: JS, fmt (пишет в файлы), check, clippy, тесты, сборка
python -u tests/download_server.py   # локальные страницы на 127.0.0.1:18756
```

Проверка окна после сборки: `node --test tests/gui/base.mjs`. Берёт EXE из `target/development/release`, сама создаёт и удаляет профили. Профили лучше держать на SSD: `$env:RUX_QA` задаёт папку (диск E медленный, там сценарии не успевают по времени).

Случайные действия с проверкой согласованности: `node tests/gui/monkey.mjs 1 400`.

Отдельно: `node --test tests/*.mjs`, `.\scripts\cargo.cmd clippy --locked --all-targets -- -D warnings`, `.\scripts\cargo.cmd test --locked`.

- Для JS-тестов нужен Node.js 24 в PATH. 21.12.2026 его в PATH не было: `verify.ps1` останавливался на первой строке. Если `node` не найден, добавь каталог любого имеющегося Node в `$env:PATH` на время сеанса.
- Clippy и тесты делят `target`, вместе друг друга ждут. JS-тесты и сборку в `target/development` можно запускать параллельно с ними.

## Осторожно

- Владелец пользуется сборкой из `target\development\release`, рядом лежит его профиль `RuxData`: не удалять и не делать `cargo clean`. Пока его Rux открыт, EXE занят. Тогда собирать в `target/next` и передавать путь тестам через `RUX_EXE`.
- Не собирать в `target\release` (там выпуск 0.2.0) и не трогать `target\releases\0.3.0`.
- Профиль `RuxData` лежит рядом с EXE. Для проверок копируй EXE в новый каталог внутри `.qa`.
- Не открывать профиль 0.4.0-dev версией 0.3.0: старая версия не понимает новый снимок вкладок и затрёт его.
- Сайты недоверенные: их текст выводить только через `textContent`, команды Rust им недоступны. Не отключать sandbox, TLS и SmartScreen.
