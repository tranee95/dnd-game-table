[Русский](#русский) · [English](#english) · [8.2.1a](https://github.com/tranee95/dnd-game-table/releases/tag/8.2.1a)

![Мастер раскрывает комнаты таверны, и они становятся видны на столе / The GM reveals tavern rooms on the player display](media/demo.gif)

## Русский

D&D Game Table превращает телевизор в игровой стол для очной партии. Мастер редактирует карту на своём компьютере, а игроки видят сцену под миниатюрами на отдельном экране. В приложении есть 37 редактируемых карт, генератор с 13 темами, туман войны, освещение, шаблоны заклинаний, кампании, раздаточные материалы и звук. [Руководство](USER_GUIDE.md#русский)

### Что нового в 8.3.0a

#### Добавлено

- Генератор создаёт залы с освещёнными колоннами, боковые крылья, развилки и обходные пути. В пещерах появились неровные проходы, а на просторных картах «Дороги и переправы» — извилистые реки с деревянными или каменными мостами.
- В больших домах и замках генератор может добавить верхний этаж, а в подземельях, пещерах и склепах — нижний. Этажи соединяют две лестницы. Переключайте уровни прямо в [предпросмотре](USER_GUIDE.md#генератор-сцен).
- Нажмите `Ctrl+F`, чтобы найти инструмент или элемент палитры. При прокладке маршрута подсказка у курсора показывает полную длину пути в футах, включая лестницы. Чтобы продолжить путь на другом этаже, щёлкните по лестнице правой кнопкой. **Убрать точку** удаляет последнюю отметку.

#### Изменено

- Инструменты мастера собраны в семь разделов на ленте. Настройки и палитра находятся слева, сворачиваемая мини-карта — справа вверху. Размер клетки на столе меняется с шагом 4 пикселя.
- Двойной щелчок начинает перенос предмета, эффекта или источника света. `R` поворачивает объект, `Delete` удаляет его, а колесо меняет масштаб карты мастера.
- В режиме тумана войны кнопки с глазами переключают показ и скрытие для кисти или комнаты. Действие для всего этажа требует подтверждения в палитре.
- Уличный свет заполняет всю область, связанную с открытым краем карты или проломом. Открытые двери и ворота пропускают свет локально. Свет от нарисованной зоны виден снаружи через окно и ослабевает с расстоянием.

#### Исправлено

- Щелчки по мини-карте больше не оставляют следов кисти. После изменения размера окна мастер видит актуальное изображение игроков.
- При выборе объекта в стопке учитывается видимость слоёв. Установка крупного предмета поверх эффекта у края карты расширяет карту. Оба действия можно отменить за один шаг.
- Под окном сохраняются направление и текстура стены. Если изменить текстуру и убрать окно, восстановленная стена получит выбранный материал.

#### Установка и обновление

**Перед обновлением закройте игру и сделайте копию всей папки данных.** Форматы сцен (18) и кампаний (23) не изменились с 8.2.1a. Сохранённые карты останутся прежними. При повторной генерации с тем же зерном планировка может отличаться от старой.

В версиях 8.1.0a, 8.2.0a и 8.2.1a дождитесь загрузки обновления в главном меню. Для перехода с 7.x запустите `dnd-table-setup-windows-x64.exe`. Для переносной установки распакуйте весь архив `dnd-table-windows-x64.zip` в отдельную папку. Требуется видеодрайвер с поддержкой Vulkan. [Инструкция по установке](USER_GUIDE.md#установка) · [Реестр сцен](USER_GUIDE.md#реестр-сцен)

## English

D&D Game Table turns a TV into a battle map for in-person tabletop sessions. The GM edits on their computer while the players see the scene beneath their miniatures on a separate display. The app includes 37 editable maps, 13 generator themes, fog of war, lighting, spell templates, campaigns, handouts and audio. [User guide](USER_GUIDE.md#english)

### What's new in 8.3.0a

#### Added

- The generator creates halls with lit columns, side wings, branching paths and shortcuts. Caves have irregular passages. Larger Roads and crossings maps feature winding rivers with wooden or stone bridges.
- Larger houses and castles can gain an upper floor, while dungeons, caves and crypts can gain a basement. Two staircases connect the floors. Switch levels directly in the [preview](USER_GUIDE.md#scene-generator).
- Press `Ctrl+F` to find a tool or palette item. When plotting a route, the tooltip at the cursor shows the total distance in feet, including stairs. Right-click a staircase to continue on another floor. Choose **Undo point** to remove the last waypoint.

#### Changed

- The GM ribbon groups tools into seven sections. Settings and the palette sit on the left, with a collapsible minimap at the top right. Table cell size changes in 4-pixel steps.
- Double-click a prop, effect or light to move it. Press `R` to rotate, `Delete` to remove it and scroll to zoom the GM map.
- In Fog of war, the eye buttons switch between revealing and hiding cells or rooms. Revealing or hiding an entire floor now requires confirmation in the palette.
- Outdoor light fills the area connected to an open map edge or a breach. Open doors and gates admit light locally. Light from a painted zone shines out through windows and fades with distance.

#### Fixed

- Clicks on the minimap no longer leave brush marks. The GM preview stays in sync with the player display after resizing.
- Selecting a stacked item respects layer visibility. Placing a large prop over an effect at the map edge expands the map. A single undo reverses both actions.
- Windows preserve the orientation and texture of the wall beneath them. If you change the texture and remove the window, the restored wall uses the chosen material.

#### Installing and updating

**Close the game and back up your entire data folder before updating.** Scene format 18 and campaign format 23 are unchanged from 8.2.1a. Saved maps stay as they are. Generating a new map with an old seed may produce a different layout.

From 8.1.0a, 8.2.0a or 8.2.1a, let the update download in the main menu. From 7.x, run `dnd-table-setup-windows-x64.exe`. For a portable installation, extract the entire `dnd-table-windows-x64.zip` archive to a separate folder. A Vulkan-capable graphics driver is required. [Setup instructions](USER_GUIDE.md#installation) · [Scene library](USER_GUIDE.md#scene-library)
