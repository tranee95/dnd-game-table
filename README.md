# D&D Game Table

<img src="assets/branding/app-icon.svg" alt="" width="96" align="right">

D&D Game Table помогает вести очные партии с физическими миниатюрами. Мастер готовит карту и управляет сценой на своём компьютере, а игроки видят отдельный масштабированный вид на телевизоре. Сцены и кампании сохраняются локально, поэтому столом можно пользоваться без интернета.

Run in-person tabletop sessions with physical miniatures on a TV. The GM gets a full editor on their own display. Players see a separate, calibrated view with only the areas the GM has revealed.

[Скачать для Windows x64](https://github.com/tranee95/dnd-game-table/releases/latest) · [Руководство на русском](docs/USER_GUIDE.md#русский) · [English user guide](docs/USER_GUIDE.md#english) · [История релизов / Release history](https://github.com/tranee95/dnd-game-table/releases)

![Мастер раскрывает комнаты таверны, и они становятся видны на столе / The GM reveals tavern rooms on the player display](docs/media/demo.gif)

## Возможности / Features

| Что можно сделать | English |
| --- | --- |
| Открыть карту на отдельном экране и подогнать клетку под основание миниатюры. Поворачивать и перетаскивать рамку вида игроков. Настроить шторку с изображением кампании. | Run a separate player display calibrated to your miniature bases. Rotate and drag its viewport and use a custom campaign curtain. |
| Строить этажи и подвалы с лестницами, крышами, проёмами и перилами. Мастер может осмотреть другой этаж, пока игроки остаются на своём. | Build floors and basements with stairs, roofs, openings and railings. The GM can explore a different floor while players stay on theirs. |
| Рисовать местность, круглые башни и пещеры. Объединять пересекающиеся комнаты или сохранять перегородки, прокладывать коридоры. Ставить двери, окна и двухклеточные ворота на дугах и диагоналях. | Draw terrain, round towers and caves. Join overlapping rooms or keep partitions and connect rooms with corridors. Fit doors, windows and double gates to curved and diagonal walls. |
| Разместить мебель, мосты, суда, декорации и растительность. Поворачивать и переносить предметы. Искать материалы, выбирать недавние и добавлять избранное. | Place and rotate props, bridges, boats, scenery and vegetation. Search the palette and reuse recent items and favorites. |
| Управлять туманом войны по клеткам или комнатам, ставить источники света и световые зоны. Добавлять костры, камины, лампы, дым, мух, птиц и ветер. | Reveal fog by cell or room, position light sources and light zones, and add animated campfires, fireplaces, lamps, smoke, flies, birds and wind. |
| Применять 14 шаблонов заклинаний, показывать клетки указателем, считать маршрут в обход препятствий и прикреплять закрытые от игроков заметки. | Aim 14 spell templates, point out visible cells, measure obstacle-aware routes and leave private GM notes. |
| Подготовить кампанию со списком игроков и сценами «На сегодня». Назначить сценам музыку и фоновые звуки. Просмотреть раздаточный PNG или JPEG у мастера, затем показать игрокам и поставить маркеры. | Prepare a roster and a Today scene queue, assign music and ambience, and preview PNG or JPEG handouts privately before sharing them with numbered markers. |
| Выбрать одну из 37 стартовых карт, включая пять трёхуровневых крепостей, или сгенерировать свою. Искать сцены по названию, тегам и теме, сортировать и раскладывать по папкам, импортировать RON и продолжать работу с последней сцены. | Choose from 37 editable starter maps, including five three-level keeps, or generate your own. Search by name, tags or theme, sort and organize scenes into folders, import RON and resume editing the last scene. |

![Реестр сцен с папками, сортировкой и миниатюрами / Scene library with folders, sorting and map previews](docs/media/scene-library.png)

| Окно мастера / GM window | Экран игроков / Player display |
| --- | --- |
| ![Редактор и миникарта / Editor and minimap](docs/media/gm-editor.jpg) | ![Карта с открытыми областями / Map with revealed areas](docs/media/player-table.jpg) |

## Быстрый старт / Quick start

1. Установите видеодрайвер с поддержкой Vulkan. Скачайте `dnd-table-setup-windows-x64.exe` из [GitHub Releases](https://github.com/tranee95/dnd-game-table/releases/latest), запустите установщик и откройте **D&D Game Table** из меню «Пуск». Для переносного запуска распакуйте `dnd-table-windows-x64.zip` целиком и запустите `dnd-table.exe` в его корне.
2. Подключите телевизор и выберите **Расширить** в меню `Win+P`. Если подключён один монитор, стол откроется отдельным обычным окном.
3. Откройте **Редактор сцен** и выберите **Таверна «Медный колокол»** или создайте сцену. Подберите размер клетки по основанию миниатюры клавишами `+` и `−` или кнопками у мини-карты.
4. Откройте шторку пробелом. В таверне «Медный колокол» раскройте комнаты через меню **Карта** или выберите **Туман войны** (`F`) и нажмите `1` или `2`.

Install a Vulkan-capable graphics driver and run the Windows x64 setup. Connect the TV in **Extend** mode and open **Copper Bell Tavern** from **Scene Editor**. Set the table grid size to match a miniature base, press `Space` to lift the curtain and select **Fog of War** (`F`) to reveal rooms with `1` and `2`.

В главном меню игра автоматически проверяет и загружает стабильное обновление. После проверки пакета игра перезапускается из главного меню. Можно продолжить работу и вернуться в меню позже. [Все способы установки и обновления / Full setup and update instructions](docs/USER_GUIDE.md)

## Горячие клавиши

Клавиши ниже действуют в окне мастера при открытой сцене. Буквы обозначают физические клавиши латинской раскладки. При вводе текста в поиск или диалог часть команд временно недоступна.

| Клавиша / Key | Действие | English |
| --- | --- | --- |
| `S`, `H` | Инструмент **Выбор** и режим **Рука** | Select tool and Hand mode |
| `M`, `W`, `O` | Местность, стены, двери | Terrain, Walls, Doors |
| `P`, `E`, `L` | Предметы, эффекты, свет | Props, Effects, Light |
| `F`, `Z` | Туман войны, заклинания | Fog of War, Spells |
| `Space` | Открыть или закрыть шторку | Toggle the player curtain |
| Стрелки / Arrow keys | Сдвинуть вид на столе | Pan the player table view |
| `Page Up` / `Page Down` | Выбрать соседний этаж в окне мастера | Select the adjacent floor in the GM window |
| `,` / `.` | Повернуть стол на 90° против / по часовой стрелке | Rotate the table 90° counterclockwise / clockwise |
| `+` / `−` | Увеличить / уменьшить клетку на столе на 4 пикселя. Работают также клавиша `=` и цифровой блок | Increase / decrease table cell size by 4 pixels. The `=` and numpad keys also work |
| `Home` | Уместить карту мастера или изображение для игроков | Fit the GM map or player image |
| `G` | Переключить сетку на карте мастера | Toggle the GM map grid |
| `[` / `]`, `Alt` + колесо | Уменьшить / увеличить размер активной кисти | Change the active brush size |
| `D` | Открыть / закрыть дверь или ворота под курсором | Toggle the door or gate under the cursor |
| `Ctrl+F` | Поиск инструментов и элементов палитры | Search tools and palette items |
| `R` | Повернуть предпросмотр или объект под курсором на 90° | Rotate the preview or hovered item by 90° |
| `Delete` | Удалить выбранное или один видимый объект под курсором | Remove the selection or one visible item under the cursor |
| `N` | Сменить уличное освещение | Cycle ambient outdoor lighting |
| `1`–`9` | Выбрать видимую плитку палитры | Pick a visible palette item |
| `1`–`3` | С инструментом **Туман войны** переключить первые именованные области тумана, если они есть в сцене | Toggle the first named fog areas, when present, with the Fog of war tool |
| `Esc` | Закрыть меню, отменить текущий жест, очистить маршрут или вернуться из показа изображения | Close a menu, cancel the current action, clear the route or exit the image view |
| `Ctrl+S` / `Ctrl+Z` | Сохранить сцену / отменить правку | Save the scene / undo an edit |
| `Enter` / `Esc` | Подтвердить / отменить диалог | Confirm / cancel a dialog |

### Мышь / Mouse controls

| Действие / Input | Окно мастера / GM window |
| --- | --- |
| Левая кнопка / Left click | Открыть карточку сцены или использовать активный инструмент. Инструмент **Туман войны** открывает клетки / Open a scene tile or use the active tool. With the Fog of war tool, reveal cells |
| `Shift` + левая / Left click | В режимах тумана скрывает клетки / Hide cells in fog modes |
| Правая кнопка / Right click | Меню клетки. На плитке палитры переключает избранное / Cell menu. On a palette tile, toggle favorite |
| `Shift` + правая / Right click | Удалить выбранное или один видимый объект под курсором / Remove the selection or one visible item under the cursor |
| Двойной щелчок / Double-click | Выбрать объект на карте для переноса / Pick up an object on the map |
| Колесо / Wheel | Масштаб карты мастера или прокрутка палитры / Zoom the GM map or scroll the palette |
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

## Авторы ресурсов / Asset credits

- Набор текстур DnDavid. [Авторы, источник и условия](assets/packs/dndavid/CREDITS.md)
- Иконки панели Game-icons.net. [Авторы и лицензия](assets/packs/game-icons/CREDITS.md)
- Логотип и иконка приложения. [Авторы и условия](assets/branding/CREDITS.md)
