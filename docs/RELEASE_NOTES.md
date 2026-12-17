[Русский](#русский) · [English](#english) · [8.1.0a](https://github.com/tranee95/dnd-game-table/releases/tag/8.1.0a)

![Мастер раскрывает комнаты таверны, и они становятся видны на столе / The GM reveals tavern rooms on the player display](media/demo.gif)

## Русский

D&D Game Table превращает телевизор в игровой стол для очной партии. Мастер редактирует карту на своём компьютере, а игроки видят сцену под миниатюрами на отдельном экране. В приложении есть 37 редактируемых карт, генератор с 13 планировками, туман войны, освещение, шаблоны заклинаний, кампании, раздаточные материалы и звук. [Руководство](USER_GUIDE.md#русский)

### Что нового в 8.2.0a

#### Добавлено

- **Новые формы комнат и местности.** Рисуйте круги, эллипсы, многоугольники, произвольные контуры по точкам и пещеры с настраиваемой неровностью. Размеры задаются мышью. Игроки увидят результат после завершения постройки с учётом тумана войны.
- **Коридоры и дворы.** Соединяйте комнаты прямыми и диагональными проходами шириной от одной до пяти клеток. Выберите, оставить ли перегородку, объединить помещения или вырезать внутренний двор.
- **Проёмы на изгибах.** На дугах и диагоналях можно установить двери, окна и двухстворчатые ворота. Предпросмотр показывает, как изменится кладка. Направление выбирается автоматически или вручную. Команда «Снять проём» восстанавливает стену.
- **37 редактируемых карт.** Восемь биомов получили по четыре сцены. Ещё пять трёхуровневых крепостей можно найти по тегу `#Крепости`. Начните с «Крепости у старого колодца», чтобы попробовать маршруты через ворота, подъём на галерею и спуск в склеп. Эта карта открывается без тумана войны.

#### Изменено

- У инструмента «Стены» четыре режима — произвольная стена, линия, комната и коридор. В режиме «Комната» можно отключить создание пола. Скругление углов включено по умолчанию. Для сдвига круга во время рисования удерживайте `Shift`. После установки неизменённый круг можно перетащить за центр, пока виден знак `+`.
- Строения и природные помещения получили разные покрытия. На верхнем этаже видны склоны скал, земляные откосы и кроны деревьев. Крыши и контуры соседних этажей повторяют изгибы стен. Границы между видами местности стали мягче.
- Перед применением постройки редактор проверяет конфликты с лестницами, предметами и проёмами. Отмена возвращает и постройку, и связанное с ней расширение карты. На больших картах сократилась задержка после отпускания кнопки мыши.

#### Исправлено

- Подвал больше не перекрывает уличные маршруты и не мешает установить дверь с выходом наружу. Пустые клетки за стенами подвала остаются недоступными.
- При изменении входа в пещеру сохраняется природное покрытие. Устранены просветы на стыках крыш башен и коридоров.
- На экране игроков закрытая потайная дверь сохраняет рисунок стены, тени от факелов и силуэт крыши при взгляде с верхнего этажа.
- При подгонке проёма редактор проверяет, что проход не перекроет вода, а стойка не сотрёт скруглённый угол местности.

#### Установка и обновление

**Перед обновлением закройте игру и сделайте копию всей папки данных.** Сцены и кампании 8.1.0a открываются в 8.2.0a. Сохранение и автосохранение записывают сцены в формате 18, кампании в формате 23. Предыдущая версия их не откроет.

В 8.1.0a дождитесь загрузки обновления в главном меню. Для перехода с 7.x закройте игру и запустите `dnd-table-setup-windows-x64.exe`. Для переносной установки распакуйте весь архив `dnd-table-windows-x64.zip` в отдельную папку. Требуется видеодрайвер с поддержкой Vulkan. [Инструкция по установке](USER_GUIDE.md#установка)

Новые карты добавляются в стандартную библиотеку. Старые карты и ваши правки сохраняются. Если вы выбрали свою папку данных, используйте [инструкцию по переносу карт](USER_GUIDE.md#реестр-сцен).

## English

D&D Game Table turns a TV into a battle map for in-person tabletop sessions. The GM edits on their computer while the players see the scene beneath their miniatures on a separate display. The app includes 37 editable maps, 13 generator layouts, fog of war, lighting, spell templates, campaigns, handouts and audio. [User guide](USER_GUIDE.md#english)

### What's new in 8.2.0a

#### Added

- **Room and terrain shapes.** Draw circles, ellipses, regular polygons, custom outlines and caves with adjustable roughness. Drag to size each shape. Players see the finished result through the current fog of war.
- **Corridors and courtyards.** Connect rooms with straight or diagonal passages one to five cells wide. Keep a partition, merge rooms or cut out a courtyard.
- **Openings on bends.** Place doors, windows and double gates on curved or diagonal walls. Preview how the masonry will change, then use the automatic alignment or choose an axis. Restore wall removes the opening and restores the wall.
- **37 editable maps.** Explore four scenes in each of eight biomes and five three-level fortresses tagged `#Keeps`. Try Old Well Keep to plot routes through the gate, climb to the gallery and descend into the crypt. This map starts fully revealed.

#### Changed

- The Walls tool offers Freehand wall, Line, Room and Corridor. Clear Add floor to build only a perimeter. Corners are rounded by default. Hold `Shift` while drawing to reposition a circle. After placing it, drag the center of an unmodified circle while the `+` handle is visible.
- Buildings and natural chambers have distinct coverings. Look down from above to see rocky slopes, earth banks and tree crowns. Roofs and adjacent floor outlines follow curved walls. Terrain edges blend more gradually.
- The editor checks for conflicts with stairs, props and openings before committing a build. Undo reverses the build and its map expansion together. Finishing a drag on large maps takes less time.

#### Fixed

- Basements no longer block outdoor routes or prevent placing doors leading outside at ground level. Empty space beyond basement walls stays impassable.
- Editing a cave entrance preserves its natural covering. Roofs meet without gaps where towers join corridors.
- Closed secret doors preserve the wall pattern, torch shadows and roof silhouette seen from above on the player display.
- When fitting an opening, the editor checks that water will not block the approach and that a post will not erase a rounded terrain corner.

#### Installing and updating

**Close the game and back up your entire data folder before updating.** Version 8.2.0a opens scenes and campaigns from 8.1.0a. Saving and autosaving write scene format 18 and campaign format 23. The previous version cannot open those files.

From 8.1.0a, let the update download in the main menu. To upgrade from 7.x, close the game and run `dnd-table-setup-windows-x64.exe`. For a portable installation, extract the entire `dnd-table-windows-x64.zip` archive to a separate folder. A Vulkan-capable graphics driver is required. [Setup instructions](USER_GUIDE.md#installation)

New maps are added to the default library. Existing scenes and edits are preserved. If you use a custom data folder, see [how to transfer maps](USER_GUIDE.md#scene-library).
