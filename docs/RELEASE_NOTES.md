[Русский](#русский) · [English](#english) · [8.0.0a](https://github.com/tranee95/dnd-game-table/releases/tag/8.0.0a)

![Мастер раскрывает комнаты таверны, и они становятся видны на столе / The GM reveals tavern rooms on the player display](media/demo.gif)

## Русский

D&D Game Table превращает телевизор в игровой стол для очной партии. Мастер редактирует карту на своём компьютере, а игроки видят сцену под миниатюрами на отдельном экране. В приложении есть 32 редактируемые карты, генератор с 13 планировками, туман войны, освещение, шаблоны заклинаний, кампании, раздаточные материалы и звук. [Руководство](USER_GUIDE.md#русский)

### Что нового в 8.1.0a

#### Добавлено

- **Папки в реестре сцен.** Создавайте, переименовывайте и удаляйте папки. Переносите сцены перетаскиванием или через меню карточки. После удаления папки её сцены доступны в разделе «Без папки». Кнопка «Продолжить» открывает последнюю редактировавшуюся сцену. Реестр запоминает способ сортировки по имени или дате создания и её направление. [#72](https://github.com/tranee95/dnd-game-table/pull/72)
- **Создание сцен.** В реестре новая сцена получает имя до открытия редактора. Переименование карточки сохраняет привязку к кампании. Ширина и высота задаются отдельно. Авторасширение включается явной галочкой и сохраняется в сцене. Его можно переключить из меню «Сцена», а изменение можно отменить. [#63](https://github.com/tranee95/dnd-game-table/pull/63) · [#66](https://github.com/tranee95/dnd-game-table/pull/66)
- **Шторки кампании и список игроков.** В настройках можно хранить несколько изображений PNG и JPEG, предварительно просматривать их у мастера и выбирать активную шторку для стола. Картинка вписывается целиком с сохранением пропорций. Имена игроков редактируются по одному на строку. Сохранённая ранее шторка переносится в новый список. [#69](https://github.com/tranee95/dnd-game-table/pull/69) · [#70](https://github.com/tranee95/dnd-game-table/pull/70)
- **Управление этажами.** В списке этажи идут по высоте. Новый уровень можно вставить непосредственно выше или ниже выбранного с шагом в 30 футов. `Page Up` и `Page Down` переключают этаж мастера, а кнопка с глазом показывает выбранный этаж игрокам. Можно включить контуры стен соседних этажей. Существующие сцены и кампании преобразуются при открытии. [#61](https://github.com/tranee95/dnd-game-table/pull/61)
- **Лестницы, проёмы, перила и крыши.** Лестница может связать соседние этажи одним действием и целиком видна с обеих площадок. Кисть «Убрать пол» снимает по одному видимому перекрытию за мазок, включая крышу. Отдельно задаются материалы перил и готовых крыш. Перила видны сверху, и над их клетками крыша автоматически не строится. Через проёмы видны затемнённые полы и предметы нижних этажей. Миникарта учитывает тот же вид сверху. Автоматические крыши накрывают стены, углы и двери вокруг комнаты. Уровни под землёй начинаются без текстуры местности. [#61](https://github.com/tranee95/dnd-game-table/pull/61)
- **Перетаскивание вида игроков.** Потяните за подпись рамки на карте мастера или перетащите её левой кнопкой на миникарте. Правая кнопка на миникарте перемещает вид мастера. Рамка ограничена картой. [#64](https://github.com/tranee95/dnd-game-table/pull/64)

#### Изменено

- **Редактор всегда готов к правке.** Переключатель «Правка / Игра» и клавиша `Tab` убраны. При открытии сцены выбран инструмент «Местность». Туман и шторка управляются независимо. [#68](https://github.com/tranee95/dnd-game-table/pull/68)
- **Лента, меню и палитра.** В инструменте «Свет» кнопка «Сцена» показывает и меняет общее освещение. Двери выбираются в своей вкладке палитры, заклинания — из списка инструмента «Заклинания». Очистка маршрута доступна через `Esc` и кнопку инструмента. Убраны переключатели видимости слоёв и подписи видов под миникартой. Предпросмотр этажа доступен в меню этажей. [#71](https://github.com/tranee95/dnd-game-table/pull/71) · [#74](https://github.com/tranee95/dnd-game-table/pull/74)
- **Заклинания на многоэтажных картах.** Прицеливание и область действия рассчитываются на выбранном этаже. Заклинание остаётся на этаже, где его применили. Обычные источники света могут освещать соседние этажи через проёмы. [#61](https://github.com/tranee95/dnd-game-table/pull/61)
- **Расход памяти.** Снимки для отмены совместно используют неизменённые данные, миникарта не загружается повторно при правке тумана или общего света, при импорте раздаточных материалов создаются миниатюры, а мастер и игроки могут использовать одну текстуру изображения. Проверки препятствий для заклинаний пропускают декорации, которые не блокируют область. [#53](https://github.com/tranee95/dnd-game-table/pull/53) · [#60](https://github.com/tranee95/dnd-game-table/pull/60)
- Актуализированы руководство и архитектурная документация, удалены устаревшие материалы из репозитория. Правила проекта требуют явного запроса для автоматизации через интерфейс. [#62](https://github.com/tranee95/dnd-game-table/pull/62) · [#65](https://github.com/tranee95/dnd-game-table/pull/65)

#### Исправлено

- Исправлен рост памяти при переключении освещения и перерисовке текста. Сохранение небольших правок тумана в истории отмены занимает меньше памяти. [#60](https://github.com/tranee95/dnd-game-table/pull/60)
- В реестре даты создания отображаются по местному времени. Длинные значения и курсор остаются внутри полей сцены. Элементы управления реестра доступны в узких окнах. [#67](https://github.com/tranee95/dnd-game-table/pull/67) · [#72](https://github.com/tranee95/dnd-game-table/pull/72) · [#73](https://github.com/tranee95/dnd-game-table/pull/73)
- Шторка кампании остаётся на столе при переходе к выбору сцены. Предпросмотр сцены кампании открывает её стартовый этаж. [#53](https://github.com/tranee95/dnd-game-table/pull/53) · [#69](https://github.com/tranee95/dnd-game-table/pull/69)
- Импорт аудио надёжнее проверяет MP3 и сохраняет понятное сообщение об ошибке импорта или устройства предпрослушивания. У ранее импортированных MP3 сохраняется возможность воспроизведения. [#53](https://github.com/tranee95/dnd-game-table/pull/53)
- При повторной расстановке предметов генератор избегает одинаковых вариантов, сохраняет количество предметов и сообщает, если не нашёл другой вариант. Восстановлена отдельная текстура лесных досок. [#53](https://github.com/tranee95/dnd-game-table/pull/53)
- После изменения позиции на лестнице пересчитывается измеренный маршрут. Промежуточные перекрытия блокируют межэтажный свет, а грунт первого этажа остаётся видимым над подвалом. [#53](https://github.com/tranee95/dnd-game-table/pull/53) · [#61](https://github.com/tranee95/dnd-game-table/pull/61)

#### Установка и обновление

В 8.0.0a дождитесь загрузки обновления в главном меню. При переходе с 7.x закройте приложение и запустите `dnd-table-setup-windows-x64.exe`. Для переносной установки распакуйте `dnd-table-windows-x64.zip` целиком в отдельную папку и запустите `dnd-table.exe`. Требуется видеодрайвер с поддержкой Vulkan. [Инструкция](USER_GUIDE.md#установка)

## English

D&D Game Table turns a TV into a battle map for in-person tabletop sessions. The GM edits on their computer while the players see the scene beneath their miniatures on a separate display. The app includes 32 editable maps, 13 generator layouts, fog of war, lighting, spell templates, campaigns, handouts and audio. [User guide](USER_GUIDE.md#english)

### What's new in 8.1.0a

#### Added

- **Scene library folders.** Create, rename and delete folders. Move a scene by dragging it or using its card menu. Deleting a folder puts its scenes under Unfiled. Continue opens the last edited scene. The library remembers the sort direction and whether you sort by name or creation date. [#72](https://github.com/tranee95/dnd-game-table/pull/72)
- **Scene creation.** Name a new scene in the library before opening the editor. Renaming a card preserves its campaign link. Set width and height independently. The auto-expand checkbox saves its setting with the scene. You can toggle it from the Scene menu and undo the change. [#63](https://github.com/tranee95/dnd-game-table/pull/63) · [#66](https://github.com/tranee95/dnd-game-table/pull/66)
- **Campaign curtains and player roster.** Store multiple PNG and JPEG curtain images, preview them privately and choose which one to show on the player display. The full image fits with its aspect ratio intact. Edit player names one per row. An existing custom curtain carries over to the new list. [#69](https://github.com/tranee95/dnd-game-table/pull/69) · [#70](https://github.com/tranee95/dnd-game-table/pull/70)
- **Floor management.** Floors are listed by elevation. Insert a level immediately above or below the selected floor at 30-foot intervals. Use `Page Up` and `Page Down` to change the GM's floor and the eye button to show that floor to players. Toggle neighboring wall outlines for reference. Existing scenes and campaigns migrate when opened. [#61](https://github.com/tranee95/dnd-game-table/pull/61)
- **Stairs, openings, railings and roofs.** Link adjacent floors with a single stair placement and see the full flight from either landing. The Remove Floor brush cuts one visible surface per stroke, including roofs. Set separate finishes for railings and existing roofs. Railings remain visible from above and leave their cells open during automatic roofing. Openings reveal shaded floors and props below, and the minimap follows the same projection. Automatic roofs cover the enclosing walls, corners and doors. Underground levels start with untextured terrain. [#61](https://github.com/tranee95/dnd-game-table/pull/61)
- **Drag the player view.** Drag the frame label on the GM map or left-drag on the minimap. Right-drag on the minimap moves the GM view. The player frame stays within the map bounds. [#64](https://github.com/tranee95/dnd-game-table/pull/64)

#### Changed

- **The editor stays editable.** The Edit/Play switch and its `Tab` shortcut are gone. Scenes open with the Terrain tool selected. Fog and curtain controls operate independently. [#68](https://github.com/tranee95/dnd-game-table/pull/68)
- **Ribbon, menus and palette.** The Light tool's Scene button shows and cycles ambient lighting. Pick doors in their palette tab and spells in the Spells tool's list. Clear a route with `Esc` or the tool button. GM layer visibility toggles and the viewport legend beneath the minimap were removed. The floor menu includes the private floor preview. [#71](https://github.com/tranee95/dnd-game-table/pull/71) · [#74](https://github.com/tranee95/dnd-game-table/pull/74)
- **Spells on multilevel maps.** Aim and resolve spells on the selected floor. Each spell stays on the floor where it was cast. Ordinary light sources can illuminate other floors through openings. [#61](https://github.com/tranee95/dnd-game-table/pull/61)
- **Lower memory use.** Undo snapshots share unchanged data, the minimap avoids new uploads on fog and ambient light edits, handout imports prepare thumbnails, and GM and player handout views can share a texture. Spell ray checks skip decorative props that cannot block the area. [#53](https://github.com/tranee95/dnd-game-table/pull/53) · [#60](https://github.com/tranee95/dnd-game-table/pull/60)
- Updated the user guide and architecture documentation and removed obsolete repository material. Project rules require an explicit request for UI automation. [#62](https://github.com/tranee95/dnd-game-table/pull/62) · [#65](https://github.com/tranee95/dnd-game-table/pull/65)

#### Fixed

- Fixed memory growth during lighting changes and text redraws. Small fog edits take less space in undo history. [#60](https://github.com/tranee95/dnd-game-table/pull/60)
- Scene cards display creation dates in local time. Long values and the caret stay inside scene fields. Registry controls remain accessible in narrow windows. [#67](https://github.com/tranee95/dnd-game-table/pull/67) · [#72](https://github.com/tranee95/dnd-game-table/pull/72) · [#73](https://github.com/tranee95/dnd-game-table/pull/73)
- The campaign curtain stays visible while choosing a scene. Campaign scenes preview their opening floor. [#53](https://github.com/tranee95/dnd-game-table/pull/53) · [#69](https://github.com/tranee95/dnd-game-table/pull/69)
- Audio import validates MP3 data more reliably and reports import and preview device errors. Previously imported MP3s remain playable. [#53](https://github.com/tranee95/dnd-game-table/pull/53)
- Furnishing rerolls avoid visually identical layouts, preserve the prop count and report when no alternative fits. Restored a distinct woodland plank texture. [#53](https://github.com/tranee95/dnd-game-table/pull/53)
- Measured routes update when a position on the stairs changes. Intervening ceilings block light, and ground-level terrain stays visible above basements. [#53](https://github.com/tranee95/dnd-game-table/pull/53) · [#61](https://github.com/tranee95/dnd-game-table/pull/61)

#### Installing and updating

From 8.0.0a, let the update download in the main menu. To upgrade from 7.x, close the app and run `dnd-table-setup-windows-x64.exe`. For a portable installation, extract the full `dnd-table-windows-x64.zip` archive to a separate folder and run `dnd-table.exe`. A Vulkan-capable graphics driver is required. [Setup instructions](USER_GUIDE.md#installation)
