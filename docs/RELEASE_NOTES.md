[Русский](#русский) · [English](#english) · [8.2.0a](https://github.com/tranee95/dnd-game-table/releases/tag/8.2.0a)

![Мастер раскрывает комнаты таверны, и они становятся видны на столе / The GM reveals tavern rooms on the player display](media/demo.gif)

## Русский

D&D Game Table превращает телевизор в игровой стол для очной партии. Мастер редактирует карту на своём компьютере, а игроки видят сцену под миниатюрами на отдельном экране. В приложении есть 37 редактируемых карт, генератор с 13 планировками, туман войны, освещение, шаблоны заклинаний, кампании, раздаточные материалы и звук. [Руководство](USER_GUIDE.md#русский)

### Что нового в 8.2.1a

#### Добавлено

- Галочка **Убирать стены при пересечении** включена по умолчанию для всех форм комнат. Снимите её перед рисованием, чтобы оставить перегородки.
- При построении коридора мастер видит полную ширину прохода, в том числе на существующем полу. Игроки видят только готовую постройку с учётом тумана войны.

#### Изменено

- На панели рисования появились значки с подсказками при наведении. Отдельные кнопки «Построить», «Объединить» и «Вычесть» убраны. Для соединения раздельных комнат выберите **Коридор**, для проёма на этаж ниже — **Убрать пол**.

#### Исправлено

- На мощении коридор прокладывает пол и достраивает боковые стены между комнатами. На поворотах проход остаётся свободным.
- Внутри комнат коридор сохраняет существующий пол и не ставит боковые стены, даже если первый отрезок уже открыл комнату наружу. Это работает и при расширении карты.
- При объединении комнат корректно убираются внутренние участки диагональных и круглых стен.

#### Установка и обновление

**Перед обновлением закройте игру и сделайте копию всей папки данных.** Форматы сцен (18) и кампаний (23) остались такими же, как в 8.2.0a. Существующие карты не перестраиваются автоматически.

В версиях 8.2.0a и 8.1.0a дождитесь загрузки обновления в главном меню. Для перехода с 7.x запустите `dnd-table-setup-windows-x64.exe`. Для переносной установки распакуйте весь архив `dnd-table-windows-x64.zip` в отдельную папку. Требуется видеодрайвер с поддержкой Vulkan. [Инструкция по установке](USER_GUIDE.md#установка) · [Реестр сцен](USER_GUIDE.md#реестр-сцен)

## English

D&D Game Table turns a TV into a battle map for in-person tabletop sessions. The GM edits on their computer while the players see the scene beneath their miniatures on a separate display. The app includes 37 editable maps, 13 generator layouts, fog of war, lighting, spell templates, campaigns, handouts and audio. [User guide](USER_GUIDE.md#english)

### What's new in 8.2.1a

#### Added

- **Remove walls where rooms overlap** is on by default for every room shape. Clear the checkbox before drawing to keep partitions.
- The GM can preview the full width of a corridor even over an existing floor. Players see only the finished passage, subject to fog of war.

#### Changed

- Drawing tools now have icons with hover descriptions. The separate Build, Merge and Subtract buttons are gone. Choose **Corridor** to connect separate rooms or **Cut floor** to open a hole to the floor below.

#### Fixed

- Corridors now lay flooring and build side walls between rooms even over paved terrain. Turns stay open.
- Corridors preserve existing floors and leave room interiors free of side walls, even when an earlier segment opened the room to the outside. This also works when the map expands.
- Joining rooms now removes interior sections of diagonal and circular walls correctly.

#### Installing and updating

**Close the game and back up your entire data folder before updating.** Scene format 18 and campaign format 23 are unchanged from 8.2.0a. Existing maps are not rebuilt automatically.

From 8.2.0a or 8.1.0a, let the update download in the main menu. From 7.x, run `dnd-table-setup-windows-x64.exe`. For a portable installation, extract the entire `dnd-table-windows-x64.zip` archive to a separate folder. A Vulkan-capable graphics driver is required. [Setup instructions](USER_GUIDE.md#installation) · [Scene library](USER_GUIDE.md#scene-library)
