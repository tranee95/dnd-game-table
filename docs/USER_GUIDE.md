# D&D Game Table

[Русский](#русский) · [English](#english)

## Русский

D&D Game Table — программа для очных настольных игр. Мастер редактирует карту на своём экране, а второй экран показывает игрокам карту в масштабе физических миниатюр. Для игры достаточно локального компьютера и подключённого дисплея. Интерфейс приложения на русском языке.

### Установка и первый запуск

1. Скачайте и запустите `dnd-table-setup-windows-x64.exe` из GitHub Releases. После установки откройте **D&D Game Table** в меню «Пуск». Для переносной установки скачайте `dnd-table-windows-x64.zip`, распакуйте весь архив в папку с правом записи и запустите `dnd-table.exe` из её корня.
2. При каждом запуске лаунчер проверяет стабильный релиз на GitHub, устанавливает более новую сборку и открывает игру. При недоступной сети или ошибке обновления он открывает установленную версию.
3. Подключите телевизор и включите режим **Расширить** через `Win+P`. В стартовом меню откройте **Редактор сцен**. Если реестр пуст, приложение добавит демонстрационную таверну.
4. Откройте сцену. Положите миниатюру на экран и подберите размер клетки кнопками `+` и `−` или кнопками у мини-карты. Одна клетка соответствует 5 футам, размер меняется шагами по 16 пикселей. Стрелки сдвигают карту на столе, `,` и `.` поворачивают её на 90°. Нажмите `Space`, чтобы открыть шторку для игроков.

### Подготовка карты и ведение игры

- В реестре можно создавать, искать, переименовывать и импортировать сцены `.ron`, просматривать миниатюры карт, удалять сцены в корзину и восстанавливать их. Новая карта по умолчанию имеет размер 30 × 20, допустимый размер — до 1000 клеток по каждой стороне.
- Выберите инструмент на ленте, затем режим и материал на палитре. Подсказки на ленте показывают действия и клавиши. В режимах кисти её размер меняют ползунок, `[` и `]` или `Alt` + колёсико. Щелчок правой кнопкой открывает действия для содержимого клетки.
- Рисуйте местность кистью, прямоугольником или заливкой комнаты. Стройте стены контурами и ломаной линией. Размещайте обычные и секретные двери, двухклеточные ворота и окна. Нажмите `D` над дверью или воротами, чтобы открыть или закрыть их. Пролом можно сделать через меню стены.
- Размещайте и поворачивайте объекты, добавляйте растительность в четырёх плотностях и сохраняйте часто используемые элементы в избранное. Двойной щелчок выбирает объект для переноса. Поверните его клавишей `R` или колёсиком и щёлкните в точке назначения.
- Добавляйте источники света, световые зоны и фоновое освещение. Окна, открытые двери, ворота и проломы пропускают наружный свет. Изменяйте туман войны кистью, по комнатам или на всей карте. Шторку можно закрыть на время подготовки.
- Добавляйте костры, камины, лампы, дым, мух, птиц и ветер. В меню **Заклинания** выберите шаблон области, наведите его на карту и подтвердите применение. Мгновенные эффекты заканчиваются автоматически, длительные области можно убрать инструментом заклинаний.
- В инструменте **Выбор** режимы **Указка**, **Рука** и **Маршрут** помогают показать клетку игрокам, сдвинуть карту мастера и посчитать путь в обход препятствий. Диагонали маршрута чередуют 5 и 10 футов. `Esc` очищает маршрут.
- Прокручивайте карту мастера колёсиком для изменения масштаба, используйте `H` для перемещения удержанием левой кнопки и `Home` для показа всей карты. В меню **Вид** есть переключатели слоёв и рамки стола, `G` переключает сетку. Заметки на клетках доступны мастеру, а их список в меню **Заметки** центрирует карту на выбранной клетке.
- В меню **Сцена → Изображение для игроков** выберите PNG или JPEG. Колёсико меняет масштаб, средняя кнопка перемещает изображение, левая ставит пронумерованный маркер, правая снимает его. Откройте шторку, чтобы показать изображение с маркерами. При переключении между картой и изображением шторка закрывается.
- В разделе **Кампании и сессии** создайте кампанию, добавьте копии сцен из реестра, настройте список игроков и ведите журнал. Кнопка **Продолжить игру** открывает сцену сессии. Изменения в кампании сохраняются в её копии сцены.

`Ctrl+S` сохраняет сцену, `Ctrl+Z` отменяет до 30 завершённых правок. При выходе из сцены приложение сохраняет изменения. Сцены, кампании и избранное хранятся в папке `DnD Table` в «Документах» пользователя. Журналы запуска на Windows находятся в `%LOCALAPPDATA%/DnD Table/logs/`.

## English

D&D Game Table is a desktop app for in-person tabletop games. The GM prepares and runs the map on their own display while a second display shows players a battle map scaled to physical miniatures. The game runs locally on the GM's computer. The app interface is in Russian.

### Install and start

1. Download and run `dnd-table-setup-windows-x64.exe` from GitHub Releases, then open **D&D Game Table** from the Start menu. For a portable installation, extract the entire `dnd-table-windows-x64.zip` archive to a writable folder and run the root `dnd-table.exe`.
2. On each launch the launcher checks GitHub for a stable release, installs a newer build when available and opens the game. If the network or update fails, it opens the installed version.
3. Connect the TV and select **Extend** with `Win+P`. From the start screen, open **Редактор сцен** (Scene Editor). An empty library gets a sample tavern.
4. Open a scene. Place a miniature on the TV and adjust the grid with `+` and `−` or the minimap buttons. One cell represents 5 feet, and its size changes in 16-pixel steps. The arrow keys move the table view, and `,` and `.` rotate it in quarter turns. Press `Space` to lift the curtain for players.

### Prepare a map and run a session

- Use the library to create, search, rename and import `.ron` scenes, see map previews, send scenes to the trash and restore them. A new map defaults to 30 × 20 and supports up to 1000 cells on each side.
- Pick a ribbon tool, then a mode and a palette item. Hover over the ribbon for tooltips and shortcuts. In brush modes, use the slider, `[` and `]` or `Alt` + mouse wheel to change brush size. Right-click a cell for actions on its contents.
- Paint terrain with a brush, a rectangle or a room fill. Build wall outlines and connected wall lines. Place standard doors, secret doors, two-cell gates and windows. Press `D` over a door or gate to toggle it. Use a wall's context menu to open a breach.
- Place and rotate props, scatter vegetation at four densities and mark palette items as favorites. Double-click an object to pick it up, rotate it with `R` or the wheel, then click to place it.
- Add light sources, light zones and ambient lighting. Windows, open doors, open gates and breaches let outside light in. Reveal or hide the map with a fog brush, by room or across the whole map. Close the curtain while preparing the next reveal.
- Add campfires, fireplaces, lamps, smoke, flies, birds and wind. Choose an area template in **Заклинания** (Spells), aim it on the map and cast it. Instant effects expire automatically. Use the spell tool to clear ongoing areas.
- Use the Select tool's Pointer, Hand and Route modes to point out a cell to players, pan the GM map and measure an obstacle-aware route. Diagonal steps alternate between 5 and 10 feet. Press `Esc` to clear the route.
- Scroll to zoom the GM map, use `H` to pan with the left button and press `Home` to fit the map. The **Вид** (View) menu controls layers and the table frame, and `G` toggles the grid. The GM can attach notes to cells and center the map on them from **Заметки** (Notes).
- Choose **Сцена → Изображение для игроков** (Scene → Player Image) and open a PNG or JPEG. Scroll to zoom, drag with the middle button to pan, left-click to add a numbered marker and right-click to remove it. Lift the curtain to show the image and visible markers. Switching between the map and image closes the curtain.
- Use **Кампании и сессии** (Campaigns and Sessions) to create a campaign, add copies of scenes from the library, manage the player list and keep a session journal. **Продолжить игру** (Continue Game) reopens the session scene. Edits made within a campaign are saved to its scene copy.

`Ctrl+S` saves the scene, and `Ctrl+Z` undoes up to 30 completed edits. The app saves changes when you leave a scene. Scenes, campaigns and favorites live in the `DnD Table` folder under the user's Documents folder. On Windows, launch logs are in `%LOCALAPPDATA%/DnD Table/logs/`.
