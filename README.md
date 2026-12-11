# D&D Game Table

<img src="assets/branding/app-icon.svg" alt="" width="96" align="right">

D&D Game Table помогает вести очные партии с физическими миниатюрами. Мастер готовит карту и управляет сценой на своём компьютере, а игроки видят отдельный масштабированный вид на телевизоре. Сцены и кампании сохраняются локально, поэтому столом можно пользоваться без интернета.

Run in-person tabletop sessions with physical miniatures on a TV. The GM gets a full editor on their own display. Players see a separate, calibrated view with only the areas the GM has revealed.

[Скачать для Windows x64](https://github.com/tranee95/dnd-game-table/releases/latest) · [Руководство на русском](docs/USER_GUIDE.md#русский) · [English user guide](docs/USER_GUIDE.md#english)

## Новое в 8.0.0a / New in 8.0.0a

**Переход с 7.x.** Закройте игру и один раз запустите установщик 8.0.0a. Для переносной версии распакуйте ZIP в отдельную папку. Требуется видеодрайвер с поддержкой Vulkan. / Upgrading from 7.x requires the 8.0.0a installer or a fresh portable extraction and a Vulkan-capable driver.

**Подготовка партии.** Выберите одну из 51 редактируемой карты или создайте свою в генераторе с 13 вариантами планировки. Добавьте сцены в список «На сегодня», привяжите музыку и фоновые звуки. Во время игры можно открыть раздаточный материал у мастера и отдельной командой показать его игрокам.

Choose from 51 editable starter maps or generate a layout. Queue scenes for the session, assign music and ambience, and preview handouts privately before sharing them.

![Реестр сцен с миниатюрами, размерами и темами карт / Scene registry with map previews](docs/media/8.0.0a/scene-library.png)

**Два экрана на примере «Базара Медных Навесов».** Мастер поднялся на второй этаж. На карте и миникарте видны две крыши, деревянный переход и затемнённые прилавки внизу. Игроки в этот момент продолжают видеть первый этаж. Кнопка с глазом у нижнего края редактора позволяет показать им выбранный этаж.

The GM is viewing the market from upstairs while the players remain at street level. The eye button sends the selected floor to the player display.

| У мастера — второй этаж / GM upstairs | У игроков — первый этаж / Players at street level |
| --- | --- |
| ![Крыши и миникарта мастера](docs/media/8.0.0a/market-gm.jpg) | ![Тот же рынок на столе игроков](docs/media/8.0.0a/market-players.jpg) |

Лестницы, межэтажный свет и заклинания, обновления из главного меню и требования Vulkan описаны в [патчноуте 8.0.0a / full release notes](docs/RELEASE_NOTES.md).

## Возможности / Features

| Что можно сделать | English |
| --- | --- |
| Открыть карту на отдельном экране, подогнать клетку под основание миниатюры, повернуть и сдвинуть карту. Шторка скрывает весь стол от игроков. | Run a separate player display with a grid calibrated to miniature bases, independent map rotation and panning, and a curtain to hide the table. |
| Нарисовать местность, комнаты и стены, поставить двери, двухклеточные ворота, окна и проломы. Использовать многотемную палитру полов, земли, воды, дорог и троп. | Build terrain, rooms and walls. Place doors, two-cell gates, windows and breaches. Choose floors, ground, water, roads and trails from the material palette. |
| Разместить мебель, мосты, суда, декорации и растительность. Поворачивать и переносить предметы. Искать материалы, выбирать недавние и добавлять избранное. | Place and rotate props, bridges, boats, scenery and vegetation. Search the palette and reuse recent items and favorites. |
| Управлять туманом войны по клеткам или комнатам, ставить источники света и световые зоны. Добавлять костры, камины, лампы, дым, мух, птиц и ветер. | Reveal fog by cell or room, position light sources and light zones, and add animated campfires, fireplaces, lamps, smoke, flies, birds and wind. |
| Применять 14 шаблонов заклинаний, показывать клетки указателем, считать маршрут в обход препятствий и прикреплять закрытые от игроков заметки. | Aim 14 spell templates, point out visible cells, measure obstacle-aware routes and leave private GM notes. |
| Показать PNG или JPEG на экране игроков. Приближать, сдвигать и расставлять пронумерованные маркеры. | Show a PNG or JPEG to players with shared pan and zoom and numbered markers. |
| Хранить и искать сцены по названию, тегам и теме, импортировать файлы RON, возвращать сцены из корзины и продолжать кампанию с последней сцены. | Search a local scene library by name, tags and theme, import RON scenes, restore scenes from the trash and resume a campaign at the last scene. |

![Демонстрационная таверна и туман войны / Sample tavern and fog of war](docs/media/demo.gif)

## Быстрый старт / Quick start

1. Скачайте `dnd-table-setup-windows-x64.exe` из [GitHub Releases](https://github.com/tranee95/dnd-game-table/releases/latest), запустите установщик и откройте **D&D Game Table** из меню «Пуск». Для переносного запуска распакуйте ZIP целиком и запустите `dnd-table.exe` в его корне.
2. Подключите телевизор и выберите **Расширить** в меню `Win+P`. Если подключён один монитор, стол откроется отдельным обычным окном.
3. Откройте **Редактор сцен** и выберите **Таверна (демо)** или создайте сцену. Подберите размер клетки по основанию миниатюры клавишами `+` и `−` или кнопками у мини-карты.
4. Откройте шторку пробелом. В демонстрационной таверне можно раскрыть комнаты через **Карта** или клавишами `1` и `2` в режиме **Игра**.

Download and run the Windows x64 setup EXE, connect the TV in **Extend** mode, then open the sample tavern from **Редактор сцен** (Scene Editor). Set the table grid size to match a miniature base and press `Space` to lift the curtain.

В главном меню игра автоматически проверяет и загружает стабильное обновление. После проверки пакета игра перезапускается из главного меню. Можно продолжить работу и вернуться в меню позже. [Все способы установки и обновления / Full setup and update instructions](docs/USER_GUIDE.md)

## Горячие клавиши

Клавиши ниже действуют в окне мастера при открытой сцене. Буквы обозначают физические клавиши латинской раскладки. При вводе текста в поиск или диалог часть команд временно недоступна.

| Клавиша / Key | Действие | English |
| --- | --- | --- |
| `S`, `H` | Инструмент **Выбор** и режим **Рука** | Select tool and Hand mode |
| `M`, `W`, `O` | Местность, стены, двери | Terrain, Walls, Doors |
| `P`, `E`, `L` | Предметы, эффекты, свет | Props, Effects, Light |
| `F`, `Z` | Туман войны, заклинания | Fog of War, Spells |
| `Tab` | Переключить **Правка** и **Игра** | Switch between editing and play |
| `Space` | Открыть или закрыть шторку | Toggle the player curtain |
| Стрелки / Arrow keys | Сдвинуть вид на столе | Pan the player table view |
| `Page Up` / `Page Down` | Выбрать соседний этаж в окне мастера | Select the adjacent floor in the GM window |
| `,` / `.` | Повернуть стол на 90° против / по часовой стрелке | Rotate the table 90° counterclockwise / clockwise |
| `+` / `−` | Увеличить / уменьшить клетку на столе. Работают также клавиша `=` и цифровой блок | Increase / decrease table grid size. The `=` and numpad keys also work |
| `Home` | Уместить карту мастера или изображение для игроков | Fit the GM map or player image |
| `G` | Переключить сетку на карте мастера | Toggle the GM map grid |
| `[` / `]`, `Alt` + колесо | Уменьшить / увеличить размер активной кисти | Change the active brush size |
| `D` | Открыть / закрыть дверь или ворота под курсором | Toggle the door or gate under the cursor |
| `R` | Повернуть объект при переносе или установке | Rotate the object being carried or placed |
| `N` | Сменить уличное освещение | Cycle ambient outdoor lighting |
| `1`–`9` | В **Правке** выбрать видимую плитку палитры | Pick a visible palette item in Edit mode |
| `1`–`3` | В **Игре** переключить первые именованные области тумана, если они есть в сцене | Toggle the first named fog areas, when present, in Play mode |
| `Esc` | Закрыть меню, отменить текущий жест, очистить маршрут или вернуться из показа изображения | Close a menu, cancel the current action, clear the route or exit the image view |
| `Ctrl+S` / `Ctrl+Z` | Сохранить сцену / отменить правку | Save the scene / undo an edit |
| `Enter` / `Esc` | Подтвердить / отменить диалог | Confirm / cancel a dialog |

### Мышь / Mouse controls

| Действие / Input | Окно мастера / GM window |
| --- | --- |
| Левая кнопка / Left click | Открыть карточку сцены или использовать активный инструмент. В **Игре** открывает туман / Open a scene tile or use the active tool. In Play mode, reveal fog |
| `Shift` + левая / Left click | В режимах тумана скрывает клетки / Hide cells in fog modes |
| Правая кнопка / Right click | Меню клетки. На плитке палитры переключает избранное / Cell menu. On a palette tile, toggle favorite |
| `Shift` + правая / Right click | Удалить предмет под курсором / Remove the prop under the cursor |
| Двойной щелчок / Double-click | Выбрать объект на карте для переноса / Pick up an object on the map |
| Колесо / Wheel | Масштаб карты мастера, прокрутка палитры или поворот объекта при переносе / Zoom the GM map, scroll the palette or rotate a carried object |
| Средняя кнопка или `Alt` + левая / Middle drag or `Alt` + left drag | Перетащить карту мастера. В режиме **Рука** достаточно левой кнопки / Pan the GM map. Hand mode uses left drag |
| Левая / правая на мини-карте / Minimap left / right drag | Передвинуть вид стола / вид мастера / Move the table view / GM view |
| Левая на подписи рамки / Left-drag the frame label | Передвинуть вид стола с карты мастера / Move the table view from the GM map |

Пошаговое описание инструментов, режимов мыши, кампаний, форматов и сохранений. [Полное руководство / Complete user guide](docs/USER_GUIDE.md)

## Сборка из исходников / Build from source

```sh
cargo run --release --locked -p table-app
```

Текстуры загружаются из папки `assets` рядом с программой или в одном из её родительских каталогов. В исходной папке проект находит их автоматически.

Для разработки установите [mise](https://mise.jdx.dev) и [rustup](https://rustup.rs).

```sh
mise install
mise run setup
mise run check
```

[Правила для участников / Contributor rules](AGENTS.md) · [Архитектура / Architecture](docs/ARCHITECTURE.md)

## Авторы ресурсов / Asset credits

- Набор текстур DnDavid. [Авторы, источник и условия](assets/packs/dndavid/CREDITS.md)
- Иконки панели Game-icons.net. [Авторы и лицензия](assets/packs/game-icons/CREDITS.md)
- Логотип и иконка приложения. [Авторы и условия](assets/branding/CREDITS.md)
