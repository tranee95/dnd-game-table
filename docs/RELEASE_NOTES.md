[Русский](#русский) · [English](#english)

![Демонстрация работы / Gameplay and editor demonstration](https://github.com/tranee95/dnd-game-table/raw/refs/tags/__TAG__/docs/media/demo.gif)

## Русский

D&D Game Table превращает телевизор в игровой стол для очной партии. Мастер управляет картой с компьютера, а игроки видят сцену под своими миниатюрами.

### Что нового в 7.0.1

- **Добавлено.** Сборка по тегу автоматически публикует установщик Windows x64 в формате EXE. Он устанавливает игру и лаунчер для текущего пользователя и добавляет ярлык в меню «Пуск». Переносной ZIP также доступен.
- **Изменено.** Инструкции на русском и английском описывают установку с EXE и переносной запуск из ZIP.
- **Исправлено.** На некоторых компьютерах Windows PowerShell 5.1 обрывал скачивание архива. Лаунчер использует системный `curl.exe`, если он доступен, и сверяет размер и SHA-256 перед установкой.

Если лаунчер 7.0.0 прерывает скачивание, установите новую версию один раз вручную. [Скачать установщик 7.0.1](https://github.com/tranee95/dnd-game-table/releases/download/7.0.1/dnd-table-setup-windows-x64.exe)

### Возможности приложения

- Два окна с разными видами, сетка 5 футов на клетку, калибровка под миниатюры, поворот и сдвиг карты, шторка.
- Реестр сцен с поиском и предпросмотром, демонстрационная таверна, импорт RON, корзина и восстановление, автосохранение и отмена правок.
- Кампании с копиями сцен, списком игроков, журналом и продолжением с последней сцены.
- Редактор местности, комнат и стен. Тематические текстуры, берега, дороги и тропы. Обычные и секретные двери, двухклеточные ворота, окна и проломы.
- Палитра объектов и материалов, избранное, поворот и перемещение объектов, растительность с четырьмя плотностями. Мосты, суда, мебель и декорации.
- Туман войны по клеткам и комнатам, источники света и световые зоны, прохождение наружного света через проёмы.
- Семь анимированных эффектов окружения и 14 шаблонов заклинаний, включая области с распространением вокруг препятствий.
- Указка для игроков, маршрут с учётом препятствий, мини-карта, линейки, слои и заметки мастера.
- Показ PNG и JPEG игрокам с общим положением изображения, масштабом и пронумерованными маркерами.
- Автообновление перед запуском. Работает с Windows-пакетом из GitHub Releases.

Скачайте и запустите **dnd-table-setup-windows-x64.exe**, затем откройте **D&D Game Table** в меню «Пуск». Для переносного запуска распакуйте **dnd-table-windows-x64.zip** целиком в доступную для записи папку и запустите `dnd-table.exe` из её корня. Подключите телевизор в режиме **Расширить**. Для знакомства откройте демонстрационную таверну через **Редактор сцен**. Полное [руководство](https://github.com/tranee95/dnd-game-table/blob/__TAG__/docs/USER_GUIDE.md#русский) доступно на русском и английском языках.

## English

D&D Game Table turns a TV into a battle map for an in-person tabletop session. The GM runs the game on their computer while the players see the scene beneath their miniatures.

### What's new in 7.0.1

- **Added.** The tag-triggered release build now publishes a Windows x64 setup EXE. It installs the game and launcher for the current user and adds a Start menu shortcut. The portable ZIP is also available.
- **Changed.** The Russian and English instructions now cover EXE setup and portable ZIP use.
- **Fixed.** Windows PowerShell 5.1 interrupted the archive download on some computers. The launcher uses system `curl.exe` when available and verifies the file size and SHA-256 before installation.

If the 7.0.0 launcher interrupts the download, run the new installer once to upgrade. [Download the 7.0.1 installer](https://github.com/tranee95/dnd-game-table/releases/download/7.0.1/dnd-table-setup-windows-x64.exe)

### Features

- Separate GM and player windows, a 5-foot grid calibrated for physical miniatures, map rotation and panning, and a player curtain.
- Searchable scene library with previews, a sample tavern, RON import, trash and restore, autosave and undo.
- Campaigns with their own copies of scenes, a player list, a session journal and resume from the last scene.
- Terrain, room and wall editing with themed textures, shorelines, roads and trails. Standard and secret doors, two-cell gates, windows and wall breaches.
- Props and material palette with favorites, rotation and repositioning, four vegetation densities, bridges, boats, furniture and scenery.
- Cell and room fog controls, light sources and light zones, and outdoor light that passes through openings.
- Seven animated environmental effects and 14 spell templates, including areas that spread around obstacles.
- Player pointer, obstacle-aware route measurement, minimap, rulers, GM layers and cell notes.
- Shared PNG and JPEG presentations with synchronized position and zoom and numbered markers.
- Automatic update before launch for the Windows package distributed through GitHub Releases.

Download and run **dnd-table-setup-windows-x64.exe**, then open **D&D Game Table** from the Start menu. For a portable installation, extract the entire **dnd-table-windows-x64.zip** archive to a writable folder and run the root `dnd-table.exe`. Set the TV to **Extend** and open the sample tavern from **Редактор сцен** (Scene Editor). The full [user guide](https://github.com/tranee95/dnd-game-table/blob/__TAG__/docs/USER_GUIDE.md#english) is available in English and Russian.
