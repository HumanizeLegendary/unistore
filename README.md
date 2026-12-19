# UniStore

Единый магазин приложений для Linux в отдельном окне: объединяет **Flathub (Flatpak)**, **Snap Store** и **APT** в одном приложении с современным интерфейсом в стиле GNOME (Adwaita) на русском языке.

Оконная часть сделана на **Electron**, серверная — на **Rust**: Rust-бинарник отдаёт API и статический интерфейс, а Electron запускает его на свободном локальном порту и открывает в собственном окне с нативной иконкой и ярлыком.

## Возможности

- **Отдельное настольное окно** (Electron) с иконкой приложения, собственной панелью заголовка в стиле GNOME и кнопками свернуть/развернуть/закрыть; при закрытии окна серверная часть останавливается.
- **Запуск из меню приложений и с рабочего стола** по ярлыку `.desktop` — без терминала, из любого места.
- **Интерфейс в стиле Adwaita:** автоматическая светлая и тёмная тема по настройкам системы, сайдбар с разделами, скруглённые карточки, пилюли-бейджи, плавающие уведомления.
- **Единый поиск** одновременно по Flathub, Snap Store и APT с фильтром по источнику.
- **Разделы:** приложения, разработка, языки программирования, игры, пакеты и библиотеки, установленное.
- **Языки программирования** (Python, Rust, Go, GCC, Clang, OpenJDK, PHP, Ruby, Lua, Perl, Haskell, Erlang, Elixir, Kotlin, OCaml и др.) устанавливаются из APT в один клик.
- **Иконки и скриншоты** показываются, если их отдаёт источник (Flathub, Snap Store). В карточке — до трёх превью, в окне приложения — галерея с миниатюрами, стрелками и полноэкранным просмотром (лайтбокс).
- **Логотипы для APT-пакетов:** у языков программирования, инструментов разработчика и популярных библиотек — узнаваемые цветные логотипы; для остальных APT-пакетов логотип ищется по названию через API иконок Iconify (Simple Icons, SVG Logos, Devicon и др.), с кэшированием на диске. Если логотип не найден, показывается аккуратный цветной значок с буквой.
- **Лицензия у каждого приложения:** для Snap/Flathub — из каталога, для APT — из `/usr/share/doc/<пакет>/copyright`. Если лицензия в источнике не указана, так и написано.
- **Установка и удаление** прямо из интерфейса с журналом выполнения в реальном времени. Для Flatpak установка идёт в пользовательский режим, для Snap и APT — через системное окно `pkexec`.
- **Горячие клавиши:** `Ctrl+F` / `Ctrl+K` — фокус на поиске, `Esc` — закрыть окно приложения или лайтбокс, `Ctrl+Q` — выйти.
- Кэширование запросов к каталогам, чтобы интерфейс отвечал быстро.

## Требования

- Linux с установленными `flatpak` (с подключённым remote `flathub`), `snap` и `apt`.
- **Node.js 18+ и npm** — для Electron.
- **Rust** (проверено на 1.75) и `curl` (используется для запросов к API каталогов и сборки).
- Для окна на X11/Wayland — обычная графическая сессия (GNOME, KDE и т. п.).

## Лицензия

Проект распространяется под лицензией [GNU GPL v3 или позднее](LICENSE) (`GPL-3.0-or-later`). Полный текст лицензии — в файле `LICENSE`.

## Установка

### Готовые пакеты (рекомендуется)

Сборки выпуска `1.0.0` доступны в [релизах](https://github.com/HumanizeLegendary/unistore/releases):

- **Debian/Ubuntu:** `unistore_1.0.0-1_amd64.deb` — установите локально:
  ```bash
  sudo dpkg -i unistore_1.0.0-1_amd64.deb
  sudo apt-get install -f   # при необходимости доустановить зависимости
  ```
  После установки приложение «UniStore» появится в меню приложений с иконкой и ярлыком `io.github.HumanizeLegendary.UniStore`.

- **Flatpak:** `.flatpak`-бандл в том же релизе (см. ниже) или репозиторий Flathub после прохождения ревью:
  ```bash
  flatpak install flathub io.github.HumanizeLegendary.UniStore
  flatpak run io.github.HumanizeLegendary.UniStore
  ```

### Из исходников

```bash
cd unistore-rs
(cd electron && npm install)   # один раз: ставится Electron 31
./run.sh                       # соберёт Rust при необходимости и откроет окно UniStore
```

`run.sh` проверяет наличие Electron, пересобирает `target/release/unistore`, если изменились `src/`, `static/`, `assets/` или `Cargo.toml`, и запускает окно. Повторный запуск не открывает второе окно и не поднимает второй сервер: уже работающее окно просто выводится на передний план.

Переменные окружения:

| Переменная | Назначение |
|---|---|
| `UNISTORE_PORT` | Порт Rust-сервера при ручном запуске (по умолчанию `8765`; Electron сам выбирает свободный порт, начиная с `8765`) |
| `UNISTORE_NO_OPEN=1` | Не открывать браузер при ручном запуске Rust-сервера |
| `UNISTORE_BACKEND_URL` | Подключить окно Electron к уже запущенному серверу по адресу (например, `http://127.0.0.1:8765`) |

### Запуск только сервера (веб-режим)

```bash
cargo build --release
UNISTORE_NO_OPEN=1 ./target/release/unistore
# затем открыть http://127.0.0.1:8765/ в браузере
```

В браузере интерфейс остаётся полностью рабочим (без кнопок окна Electron).

## Сборка пакетов

### Debian-пакет (`.deb`)

```bash
bash packaging/build-deb.sh
# результат: dist/unistore_<версия>-1_amd64.deb
```

Сборка требует `cargo`, `npm` (один раз, для Electron) и `dpkg-deb`. Скрипт собирает Rust-бэкенд в режиме `release`, копирует дистрибутив Electron и формирует пакет через `dpkg-deb` с раскладкой:

- `/usr/bin/unistore` — лаунчер
- `/usr/lib/unistore/` — Electron, Rust-бэкенд, ресурсы
- `/usr/share/applications/io.github.HumanizeLegendary.UniStore.desktop`
- `/usr/share/metainfo/io.github.HumanizeLegendary.UniStore.metainfo.xml`
- иконки `hicolor` (SVG + PNG 32–512 px)

### Flatpak

Манифест и сгенерированный список исходников Rust-зависимостей:

- `packaging/flatpak/io.github.HumanizeLegendary.UniStore.yml`
- `packaging/flatpak/cargo-sources.json`

Сборка (требуется `flatpak-builder` и рантаймы `org.freedesktop.Platform//25.08`, `org.freedesktop.Sdk//25.08`, `org.freedesktop.Sdk.Extension.rust-stable//25.08`, `org.electronjs.Electron2.BaseApp//25.08`):

```bash
flatpak-builder --repo=repo --install-deps-from=flathub \
  --install --user --force-clean \
  packaging/flatpak/io.github.HumanizeLegendary.UniStore.yml
flatpak build-bundle repo io.github.HumanizeLegendary.UniStore.flatpak \
  io.github.HumanizeLegendary.UniStore
flatpak install --user io.github.HumanizeLegendary.UniStore.flatpak
```


## Ярлык и иконка

В проекте есть иконка `assets/unistore.svg`, растровые версии `assets/unistore-{32,48,64,128,256,512}.png`, шаблон `unistore.desktop` и установщик:

```bash
./install-desktop.sh               # установить иконки, ярлык в меню и ярлык на рабочем столе
./install-desktop.sh --uninstall   # удалить их
```

Установщик:

- кладёт SVG и PNG-иконки всех размеров в `~/.local/share/icons/hicolor/.../apps/unistore.*`;
- создаёт лаунчер `~/.local/bin/unistore`, который запускает `run.sh` (путь без пробелов удобен для `.desktop`);
- устанавливает ярлык `~/.local/share/applications/unistore.desktop` с `StartupWMClass=UniStore` — «UniStore» появляется в меню приложений и получает правильную иконку в панели задач;
- копирует ярлык `UniStore.desktop` на рабочий стол (папка определяется через `xdg-user-dir DESKTOP`, например `~/Рабочий стол`) и помечает его как доверенный (`metadata::trusted=true`), чтобы запуск двойным кликом работал без терминала;
- обновляет кэши меню приложений и иконок.

Если запустить ярлык, когда UniStore уже открыт, второе окно не создаётся — активируется существующее.

## Как работает установка

- **Flathub:** `flatpak install -y --noninteractive flathub <app-id>`, удаление — `flatpak uninstall -y --noninteractive <app-id>`.
- **Snap:** `pkexec snap install <name>` / `pkexec snap remove <name>`.
- **APT:** `pkexec env DEBIAN_FRONTEND=noninteractive apt-get install -y <pkg>` / `... remove -y <pkg>`.

Команды выполняются в фоне; ход выполнения и вывод команды показываются в окне приложения. При установке через Snap или APT система может запросить пароль администратора в отдельном окне. Имена пакетов проверяются перед запуском команды.

## Архитектура

1. `run.sh` при необходимости собирает `target/release/unistore` и запускает `electron .`.
2. `electron/main.js` находит свободный порт на `127.0.0.1` (начиная с `8765`), запускает Rust-сервер с `UNISTORE_PORT=<порт>` и `UNISTORE_NO_OPEN=1`, ждёт ответа `/api/health`.
3. После готовности сервера открывается окно без системной рамки (`frame: false`) с загруженной страницей `http://127.0.0.1:<порт>/`; кнопки окна работают через безопасный `preload.js` (`contextIsolation: true`, `sandbox: true`, `nodeIntegration: false`).
4. Внешние ссылки открываются в системном браузере. При закрытии окна или выходе приложение завершает дочерний Rust-процесс.
5. Статические файлы (`static/`), иконка (`assets/unistore.svg`) и шаблон интерфейса встроены в Rust-бинарник через `include_str!`, поэтому после правок в `static/` или `assets/unistore.svg` нужна пересборка (`cargo build --release`, `run.sh` делает это автоматически).
6. Логотипы APT-пакетов (`src/icons.rs`) отдаются через `/api/icon/apt/<пакет>`: для известных пакетов используется подобранная таблица логотипов (Python, Rust, Go, Java, GCC, PHP, Ruby, Lua, Haskell, Elixir, Erlang, …), иконки загружаются пакетно с зеркал Iconify API и кэшируются в `~/.cache/unistore/icons`; для остальных пакетов выполняется поиск по названию. Монохромные иконки окрашиваются в акцентный цвет, а при отсутствии логотипа интерфейс показывает буквенный значок.

## Структура проекта

```
unistore-rs/
├── Cargo.toml
├── run.sh                  # сборка Rust при необходимости и запуск Electron
├── unistore.desktop        # шаблон ярлыка
├── install-desktop.sh      # установка иконок, ярлыка в меню и на рабочем столе
├── electron/
│   ├── package.json        # зависимость electron 31.7.7
│   ├── main.js             # главный процесс: запуск бэкенда, окно, IPC, завершение
│   └── preload.js          # мост window.unistore для кнопок окна
├── assets/
│   ├── unistore.svg        # векторная иконка
│   └── unistore-*.png      # растровые иконки 32–512 px
├── src/
│   ├── main.rs             # HTTP-сервер и маршруты API
│   ├── icons.rs            # логотипы APT-пакетов: таблица, Iconify API, кэш
│   ├── model.rs            # модель App и распределение по разделам
│   ├── cache.rs            # TTL-кэш в памяти
│   ├── jobs.rs             # фоновые задачи установки/удаления и их журналы
│   ├── util.rs             # curl, разбор HTML/лицензий, утилиты
│   └── sources/
│       ├── mod.rs          # единый поиск, подборки, разделы, детали
│       ├── flatpak.rs      # Flathub API
│       ├── snap.rs         # Snap Store API
│       └── apt.rs          # apt-cache, dpkg-query, copyright
├── static/
    ├── index.html
    ├── style.css
    └── app.js
├── packaging/
│   ├── build-deb.sh               # сборка .deb через dpkg-deb
│   ├── debian/                    # control, changelog, copyright
│   ├── unistore-launcher.sh       # /usr/bin/unistore (в .deb)
│   ├── flatpak-wrapper.sh         # обёртка запуска в Flatpak (zypak)
│   └── flatpak/
│       ├── io.github.HumanizeLegendary.UniStore.yml
│       └── cargo-sources.json
├── data/
│   ├── io.github.HumanizeLegendary.UniStore.desktop
│   └── io.github.HumanizeLegendary.UniStore.metainfo.xml
├── LICENSE                        # GNU GPL v3 или позднее
├── run.sh
├── unistore.desktop
├── install-desktop.sh
└── screenshots/                   # скриншоты приложения (светлая/тёмная тема)
```

Сервер отдаёт встроенные в бинарник статические файлы и JSON API: `/api/health`, `/api/home`, `/api/search`, `/api/browse`, `/api/details`, `/api/installed`, `/api/job/<id>`, `POST /api/install`, `POST /api/remove`, `/api/icon/apt/<пакет>` (SVG-логотип APT-пакета), а также `/static/icon.svg`.

## Тесты

```bash
cargo test
```

Покрыты распределение по разделам, разбор описаний и лицензий APT, выбор размера скриншота Flathub, запуск фоновых задач и утилиты.

## Примечания

- APT не предоставляет иконки и скриншоты, поэтому у APT-пакетов показывается буквенный значок, а в окне деталей — пометка об отсутствии скриншотов.
- Некоторые пакеты APT (например, метапакеты вроде `python3`) не содержат строки `License:` в файле copyright — для них указывается «лицензия не указана».
- Для работы Snap-раздела нужен установленный и запущенный `snapd`; для Flathub — подключённый remote `flathub` (`flatpak remote-add --if-not-exists flathub https://flathub.org/repo/flathub.flatpakrepo`).
- Для первой загрузки логотипов APT-пакетов нужен доступ в интернет к API Iconify (`api.simplesvg.com`, `api.unisvg.com`, `api.iconify.design`); затем логотипы берутся из кэша `~/.cache/unistore/icons`. Если сети нет или логотип не найден, остаётся буквенный значок. Кэш можно безопасно удалить — он пересоздастся.
