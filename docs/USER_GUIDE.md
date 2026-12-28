# Руководство D&D Game Table / User guide

[Русский](#русский) · [English](#english) · [Горячие клавиши / Keyboard shortcuts](https://github.com/tranee95/dnd-game-table/blob/main/README.md#горячие-клавиши)

## Русский

[Установка](#установка) · [Два экрана](#два-экрана-и-калибровка) · [Сцены](#реестр-сцен) · [Генератор](#генератор-сцен) · [Редактор](#редактор-карты) · [Ведение игры](#ведение-игры) · [Изображения](#изображение-для-игроков) · [Кампании](#кампании-и-сессии) · [Сохранения](#сохранения-и-диагностика)

### Установка

Для запуска приложения нужна видеокарта с поддержкой Vulkan и установленный драйвер Vulkan.

1. Скачайте `dnd-table-setup-windows-x64.exe` из [GitHub Releases](https://github.com/tranee95/dnd-game-table/releases/latest) и запустите его. После установки откройте **D&D Game Table** из меню «Пуск». Установщик размещает игру в `%LOCALAPPDATA%/Programs/DnD Game Table/` для текущего пользователя.
2. Для переносного запуска скачайте `dnd-table-windows-x64.zip`, распакуйте весь архив в папку, куда у вас есть право записи, и запускайте `dnd-table.exe` в её корне. Для собственного ярлыка используйте этот же файл.
3. Игра открывает главное меню и проверяет стабильный релиз в фоне. Меню показывает ход загрузки. После проверки размера и SHA-256 игра устанавливает обновление и перезапускается. Если вы открыли другой экран, перезапуск произойдёт после возврата в главное меню. Для перехода с любой версии 7.x закройте игру и запустите актуальный установщик. Если у вас переносная копия, распакуйте ZIP в отдельную папку.
4. При ошибке можно продолжить работу или нажать «Повторить». Номер запущенной версии виден в левом нижнем углу главного меню. Ошибки обновления записываются в `%LOCALAPPDATA%/DnD Table/logs/updater.log`.

### Два экрана и калибровка

1. Подключите телевизор и в меню `Win+P` выберите **Расширить**. На дополнительном экране откроется полноэкранный стол. При одном дисплее стол открывается обычным окном, поэтому сцену можно подготовить и без телевизора.
2. В окне мастера откройте **Редактор сцен** и выберите в стандартной библиотеке **Таверна «Медный колокол»**. На столе сначала видна шторка с логотипом. Она закрывается при каждом открытии сцены.
3. Положите миниатюру на экран и подберите сторону клетки клавишами `+` и `−` или соответствующими кнопками у мини-карты. Одна клетка равна 5 футам. Её размер на экране меняется от 16 до 256 физических пикселей с шагом 4 пикселя. Начальный размер — 64 пикселя. Колесо над картой мастера меняет масштаб только у мастера.
4. Стрелками сдвигайте вид стола, клавишами `,` и `.` поворачивайте его на 90°. На мини-карте перетаскивание левой кнопкой двигает вид стола, правой — вид мастера. Включите **Рамку**, чтобы двигать вид стола и с основной карты. Для этого перетащите подпись рамки левой кнопкой.
5. Нажмите `Space` или **Шторка**, когда будете готовы показать карту. Игроки увидят клетки, которые мастер открыл, и их содержимое. Закрытие шторки сохраняет текущую маску тумана.

### Реестр сцен

Новая стандартная библиотека содержит 37 карт. Среди них 32 карты восьми биомов и пять трёхуровневых крепостей. Ищите последние по тегу `#Крепости`. В «Крепости у старого колодца» все этажи уже раскрыты игрокам. Закройте шторку перед открытием, если хотите сначала настроить туман.

Обновление сохраняет ваши сцены и прежние стартовые карты. При переходе с 8.2.0a или 8.2.1a игра не дублирует стартовые карты и не восстанавливает удалённые. Вручную выбранная папка данных не пополняется автоматически. Чтобы перенести туда карту, в настройках выберите **Папка по умолчанию**, перезапустите игру и скопируйте нужный файл `.ron` из папки `Сцены`. Затем вернитесь в свою библиотеку и нажмите **Импорт…**.

- Кнопка **Продолжить** над списком открывает последнюю сцену, с которой вы работали в редакторе. Справа от поиска можно выбрать название или дату создания и направление сортировки. При первом запуске новые сцены идут первыми. Реестр запоминает выбор.
- Нажмите **Папки +**, чтобы создать папку. Перетащите карточку на папку слева или выберите **Переместить в…** правой кнопкой и выберите папку в меню карточки. **Без папки** убирает сцену из папки. В **Все сцены** видна вся коллекция. Щёлкните правой кнопкой по своей папке, чтобы переименовать или удалить её. После подтверждения удаления её сцены появятся в **Без папки**.

- В окне **Новая сцена** введите название, ширину и высоту в отдельных полях. Пустая ширина означает 30 клеток, пустая высота — 20. Галочка **Авторасширение сцены** разрешает карте расти при строительстве у края. Её можно изменить позже в меню **Сцена**. Допустимо от 1 до 1000 клеток по каждой стороне. Новая сцена начинается с открытой маской тумана и дневным уличным светом. Перед игрой настройте туман и проверьте вид на столе.
- По карточке щёлкните, чтобы открыть сцену. Правая кнопка показывает действия **Открыть**, **Переименовать**, **Теги** и **Удалить**. Указывайте несколько тегов через запятую. В поиск можно вводить название или тему. Запрос вида `#Крепости` ищет точный тег.
- Кнопка **Импорт…** в реестре и в окне выбора сцены для кампании добавляет локальные файлы `.ron`. Чтобы передать свою сцену другому мастеру, скопируйте её `.ron` из каталога сцен. Показанное игрокам изображение и его маркеры входят в файл сцены.
- Удалённая сцена перемещается в **Корзину**. Откройте её, вызовите меню карточки и выберите **Восстановить**. `Esc` закрывает открытый диалог или меню и помогает вернуться на предыдущий экран.

### Генератор сцен

В реестре нажмите **Генератор…**. Выберите тему, размер и число комнат на этаж. Например, попробуйте **Каменное подземелье** размером 36 × 24, шесть комнат и Seed 73. Нажмите **Предпросмотр**. Для обходных путей оставьте место хотя бы под два ряда по две комнаты (16 × 16 клеток). Если все комнаты помещаются только в один ряд, проходы соединяют их последовательно.

Тема и зерно определяют расположение залов, боковых крыльев и коротких путей между ними. Чтобы увидеть зал с колоннами, попробуйте **Каменное подземелье** размером 64 × 48, 12 комнат и зерно 1. Для извилистой реки с мостом выберите **Дороги и переправы**, 48 × 36, восемь комнат и зерно 3. Если места для двух берегов мало, переправа появится у входа.

В просторных домах и замках появится второй этаж, а в пещерах, склепах и подземельях — подземный. Кнопки над картой переключают этажи черновика. Лестницы связывают уровни в двух местах. **Сменить обстановку** переставляет предметы на обоих этажах, сохраняя проходы и лестницы. **Другой вариант** меняет зерно и строит новый план. **Создать сцену** открывает первый этаж в редакторе с закрытой шторкой.

### Редактор карты

На ленте сначала выберите инструмент, затем его режим. Слева находятся настройки инструмента и палитра. Мини-карта расположена справа вверху. Наведение на кнопку ленты показывает её действие и клавишу.

| Инструмент | Режимы и применение |
| --- | --- |
| **Выбор** (`S`) | Щёлкните предмет, эффект или источник света, затем клетку назначения. **Указатель** отмечает открытую клетку на столе, **Рука** перетаскивает GM-карту, **Маршрут** измеряет путь. |
| **Местность** (`M`) | Рисуйте кистью или выберите фигуру под лентой. **Залить комнату** заполняет область до стен и дверей, **Стереть** возвращает базовую местность. |
| **Стены** (`W`) | В режиме **Произвольная стена** ведите мышью с зажатой левой кнопкой. **Линия** соединяет выбранные точки. **Комната** строит замкнутую фигуру, **Коридор** соединяет помещения. **Убрать стену** превращает стены и проёмы под кистью в пол. |
| **Двери** (`O`) | Выберите обычную или тайную дверь, ворота или окно в палитре. Наведите на стену, проверьте посадку и поставьте проём. **Снять проём** восстанавливает стену. |
| **Предметы** (`P`) | **Поставить предмет** размещает плитку палитры, **Подлесок** рассыпает растительность, **Убрать кистью** снимает предметы в области кисти. |
| **Эффекты** (`E`) | Поставьте выбранный эффект щелчком или уберите эффекты кистью. |
| **Свет** (`L`) | Поставьте источник, нарисуйте зону яркого, слабого света или темноты. **Убрать свет** очищает источники и зоны под кистью. |
| **Туман войны** (`F`) | Выберите кисть для отдельных клеток или комнату для связной области. Кнопки с глазами на ленте переключают показ и скрытие. Удерживайте `Shift`, чтобы временно поменять действие на обратное. |
| **Заклинания** (`Z`) | **Наложить** начинает прицеливание, **Убрать заклинание** удаляет область под курсором. Корзина на ленте убирает все действующие заклинания. |

В инструменте **Свет** кнопка «Сцена» показывает общее освещение. Щелчок по ней или клавиша `N` переключает уровень.

**Поиск.** Нажмите `Ctrl+F`, чтобы найти инструмент или элемент палитры. Поле слева фильтрует только текущую палитру.

**Палитра.** Вкладки содержат местность, стены, двери, предметы, эффекты и источники света. Ищите по названию, используйте фильтры вкладки и возвращайтесь к недавно выбранным плиткам. Правая кнопка на плитке переключает отметку **Избранное**. Цифровые клавиши `1`–`9` выбирают первые видимые плитки. В режимах кисти её размер изменяют ползунком, клавишами `[` и `]` или `Alt` с колесом над картой.

#### Как соединить башню с пещерой

1. Нажмите `W` и выберите **Комната → Круг**. Для каменной башни выберите **Строение** и материал стены. Оставьте **Создать пол** включённым. Нажмите левую кнопку в центре и тяните к краю. Размер виден во время движения. Удерживайте `Shift`, чтобы сдвинуть круг без изменения радиуса. Отпустите кнопку мыши для постройки. Пока доступен знак **+** в центре неизменённого круга, его можно потянуть для переноса.
2. Рядом выберите **Пещера**. По умолчанию у неё тип **Природное**. Настройте неровность и растяните область от угла до угла. Для грота с ровным контуром можно выбрать другую форму и включить **Природное**. Если строите только стены без пола, автоматическая крыша не появится.
3. Выберите **Коридор**, задайте ширину от 1 до 5 клеток и щёлкните внутри башни. Добавьте точки поворота, затем щёлкните внутри пещеры. Нажмите `Esc`, чтобы закончить. Для обходного пути можно проложить ещё один коридор.
4. Нажмите `O`, выберите дверь в левой палитре и наведите её на дугу. В режиме **Авто** редактор подбирает направление и показывает, какие соседние клетки изменятся. При необходимости выберите **По горизонтали** или **По вертикали**. Воротам нужны две соседние клетки и свободные подходы. Нажмите `D` над любой створкой, чтобы переключить обе. Закрытая тайная дверь выглядит для игроков как стена. Окно пропускает свет и перекрывает движение.
5. Для удаления двери выберите **Снять проём** и щёлкните по ней. Если после установки меняли соседние клетки, проверьте подсказку о конфликте. Для прохода без двери используйте **Пролом** в меню стены.

**Перила.** Откройте группу **Перила** и выберите материал в левой палитре.

**Другие формы.** Прямоугольник и эллипс растягивайте от угла до угла. Для правильного многоугольника выберите число сторон и тяните от центра к вершине. В режиме **По точкам** отмечайте вершины по порядку, затем щёлкните первую. Правая кнопка убирает последнюю точку. Эти формы доступны и для местности. Флажок **Скруглять углы** включён по умолчанию и меняет рисунок углов, сохраняя игровые клетки.

**Пересечение помещений.** Наведите указатель на значок, чтобы увидеть подсказку. В режиме **Комната** по умолчанию включена галочка **Убирать стены при пересечении**. Нарисуйте вторую комнату поверх части первой, чтобы получить общее помещение. Чтобы оставить перегородку, снимите галочку перед рисованием. Для комнаты без пола отключите **Создать пол**.

**Проходы.** Для соединения раздельных комнат выберите **Коридор**, укажите ширину и проведите проход от одной комнаты до другой. Мастер видит всю ширину прохода до отпускания кнопки мыши. Снаружи коридор получает пол и боковые стены даже на мощении. Внутри комнат сохраняется имеющийся пол, боковые стены не добавляются. Продолжайте от последней точки или нажмите `Esc`, чтобы закончить. Для проёма на этаж ниже используйте **Убрать пол**.

**Предпросмотр и отмена.** Черновик виден только мастеру. При конфликте с предметом, лестницей или существующим проёмом измените границы по подсказке. `Esc` отменяет черновик, а в режиме линии или коридора завершает цепочку. Уже построенные участки отменяются через `Ctrl+Z`. Чтобы сменить покрытие со стороны верхнего этажа, щёлкните правой кнопкой по видимой крыше и выберите материал. Для природных укрытий доступны **Скала**, **Земля** и **Трава**.

**Предметы, эффекты и источники света.** Щёлкните объект в режиме **Выбор** или дважды щёлкните его на карте. Укажите новое место щелчком. `R` поворачивает предпросмотр на 90° по часовой стрелке, колесо меняет масштаб карты, `Esc` отменяет перенос. Если перенос или установка не начаты, `R` поворачивает объект под курсором. У старых точечных источников света нет направления.

`Delete` удаляет выбранный объект. Без выбора удаляется один видимый объект под курсором в том же порядке, что при выборе мышью. Сначала предмет, затем эффект или источник света. Для выбора конкретного объекта из стопки откройте контекстное меню клетки. При установке поверх другого объекта редактор ждёт второй щелчок до 450 мс. В этот момент `Esc`, `Delete` или `Ctrl+Z` отменяют ожидающую установку. `Ctrl+Z` отменяет удаление.

**Растительность.** В режиме **Подлесок** кнопка плотности переключает четыре уровня. Растения могут перекрываться. Мосты и некоторые суда позволяют маршруту проходить над водой.

### Ведение игры

**Туман и двери.** Выберите **Туман войны** (`F`) и оставьте шторку закрытой, пока готовите первые открытые клетки. Выберите показ или скрытие на ленте и щёлкните левой кнопкой на карте. Для всего текущего этажа нажмите **Открыть этаж…** или **Скрыть этаж…** внизу палитры и подтвердите действие. В той же палитре можно открывать и скрывать именованные области по отдельности. `1`–`3` управляют первыми тремя такими областями при выбранном инструменте **Туман войны**. Подведите курсор к двери или воротам и нажмите `D`, чтобы открыть или закрыть их. У проёма есть и контекстное меню.

**Свет и эффекты.** `N` переключает уличное освещение между днём, сумерками и темнотой. Свет от источника идёт вокруг препятствий в пределах своей дальности. Наружный свет попадает внутрь через окна, открытые двери, ворота и проломы. Костры, камины и лампы дают свет. Дым, мухи, птицы и ветер добавляют анимацию. Для явного переопределения освещённости нарисуйте световую зону.

**Заклинания.** Нажмите инструмент **Заклинания** и выберите заклинание из списка. Кнопка **Наложить** снова открывает список. Для ненаправленного шаблона щёлкните в точке применения. Для конуса, линии и иных направленных шаблонов первый щелчок задаёт начало, второй — направление. Предварительный вид показывает площадь. Некоторые шаблоны распространяются вокруг преград, другие останавливаются препятствиями. Мгновенные эффекты исчезают сами. Длительные можно удалить по одному или все сразу. Активные заклинания относятся к текущей игре и сбрасываются при открытии сцены.

В списке 14 шаблонов. Огненный шар, Тьма, Туманное облако, Зловонное облако, Духовные стражи, Ледяная буря, Огненные ладони, Конус холода, Молния, Порыв ветра, Стена огня, Стена силы, Волна грома и Паутина.

**Маршрут, заметки и указатель.** В режиме **Маршрут** щёлкайте точки по порядку. Программа ищет проходимый путь, а диагонали стоят попеременно 5 и 10 футов. Подсказка у курсора показывает полную длину пути в футах, включая переходы по лестницам. Чтобы продолжить маршрут на другом этаже, щёлкните правой кнопкой по лестнице. Кнопка **Убрать точку** отменяет последний шаг. `Esc` или значок корзины очищает весь маршрут. В режиме **Указатель** щёлкните раскрытую клетку, чтобы показать её игрокам. Через правую кнопку на клетке добавляйте, меняйте или удаляйте заметку мастера. Выберите заметку в меню **Заметки сцены**, чтобы переместить эту клетку в центр карты мастера.

**Вид мастера.** Колесо приближает карту к курсору, `Home` показывает сцену целиком. Перетаскивайте карту средней кнопкой, левой с `Alt` или левой в режиме **Рука** (`H`). `G` управляет его сеткой. Мини-карта показывает рамки обоих видов. Чтобы работать с клетками под ней, нажмите **Свернуть**. Вернуть прежний режим можно кнопкой **Развернуть мини-карту** на верхней линейке.

### Изображение для игроков

1. Откройте **Сцена → Изображение для игроков** и нажмите **Загрузить изображение**. Поддерживаются PNG и JPEG до 12 МиБ, до 8192 пикселей по стороне и до 32 миллионов пикселей всего.
2. Колёсико меняет масштаб к курсору, средняя кнопка перетаскивает изображение. `Home` или **По размеру окна** возвращает общий вид. Положение и масштаб передаются на стол с учётом размеров его окна.
3. Левая кнопка добавляет пронумерованный маркер, правая снимает маркер под курсором. `Space` или кнопка **Показать игрокам** открывает шторку с изображением.
4. **К сцене** или `Esc` возвращает боевую карту. Возврат и смена изображения закрывают шторку. **Удалить изображение** убирает текущую картинку и её маркеры. Картинка и маркеры сохраняются в сцене, положение и масштаб относятся к текущему просмотру.

### Кампании и сессии

1. На главном экране выберите **Кампании и сессии → Новая кампания**, задайте название и откройте карточку.
2. Откройте **Настройки кампании → Игроки**, введите первое имя, затем добавляйте строки кнопкой **+ Игрок**. Нажмите на имя для редактирования или **Убрать** для удаления строки. Нажмите **Сохранить**. Во вкладке **Шторки** добавьте PNG или JPEG. Нажмите на название для предпросмотра, затем **Выбрать шторку**, чтобы применить изображение. При удалении активной шторки стол вернётся к логотипу. Через **Сцена из реестра** выберите карту. Программа создаст отдельную копию и сразу откроет её для игры.
3. Правый щелчок по карточке позволяет открыть, переименовать или удалить кампанию либо её копию сцены. Изменения, сделанные во время кампании, сохраняются в копии. Исходная сцена доступна в реестре.
4. **Продолжить игру** открывает последнюю сцену. Кампания автоматически записывает дату сессии и открытые за неё сцены в журнал, который хранится в её файле.

### Сохранения и диагностика

Перед обновлением закройте игру и скопируйте всю выбранную папку данных. Версия 8.3.0a читает сцены и кампании из 8.1.0a, 8.2.0a и 8.2.1a. При сохранении, включая автосохранение, используются формат 18 для сцен и 23 для кампаний. Чтобы вернуться к 8.1.0a, используйте копию данных, сделанную до обновления.

- `Ctrl+S` или **Файл → Сохранить сцену** сохраняет изменения. Приложение автосохраняет правки и пытается сохранить сцену при выходе. `Ctrl+Z` отменяет до 30 завершённых правок текущей сцены. Движение кисти с зажатой кнопкой считается одной правкой.
- В папке **Документы → DnD Table** каталог `Сцены` хранит сцены RON, `Сцены/trash` — удалённые сцены, `Сцены/palette-favorites.txt` — избранное, `Кампании` — кампании. Для переноса или резервной копии закройте приложение и скопируйте папку `DnD Table`.
- Если стол открылся не на телевизоре, проверьте режим **Расширить** и подключение дисплея, затем перезапустите программу. Если игроки видят шторку или пустую карту, проверьте шторку и маску тумана отдельно.
- Журналы Windows находятся в `%LOCALAPPDATA%/DnD Table/logs/`. `latest.log` содержит данные текущего запуска и графического адаптера, `previous.log` — предыдущего.

## English

[Install](#installation) · [Displays](#two-displays-and-calibration) · [Scenes](#scene-library) · [Generator](#scene-generator) · [Editor](#map-editor) · [Play](#run-a-session) · [Images](#player-image) · [Campaigns](#campaigns-and-sessions) · [Saves](#saves-and-diagnostics)

Choose English or Russian in the main menu settings. This guide includes the Russian labels alongside their English equivalents.

### Installation

The application requires a Vulkan-capable GPU with a Vulkan driver installed.

1. Download and run `dnd-table-setup-windows-x64.exe` from [GitHub Releases](https://github.com/tranee95/dnd-game-table/releases/latest), then open **D&D Game Table** from the Start menu. Setup installs per user under `%LOCALAPPDATA%/Programs/DnD Game Table/`.
2. For a portable copy, extract all of `dnd-table-windows-x64.zip` to a writable folder and run `dnd-table.exe` at its root. Point any shortcut at that executable.
3. The game opens the main menu and checks for a stable release in the background. The menu shows download progress. After verifying the size and SHA-256, the game installs the update and restarts. If you opened another screen, the restart waits until you return to the main menu. To upgrade from any 7.x version, close the game and run the latest installer. For a portable installation, extract the ZIP into a separate folder.
4. If an update fails, continue using the game or choose Retry. The bottom-left corner of the main menu shows the running version. Update errors are recorded in `%LOCALAPPDATA%/DnD Table/logs/updater.log`.

### Two displays and calibration

1. Connect the TV and select **Extend** with `Win+P`. The player table opens fullscreen on the extra display. With one display, it opens in a regular window so the GM can prepare a scene without the TV.
2. In the GM window open **Редактор сцен** (Scene Editor) and choose **Copper Bell Tavern** in the default library. The table shows the curtain with the logo whenever you open a scene.
3. Place a miniature on the TV. Adjust grid size with `+` and `−` or the minimap buttons. One cell represents 5 feet. Cell size starts at 64 physical pixels and changes in 4-pixel steps from 16 to 256. Scrolling over the GM map changes the GM zoom.
4. Use arrow keys to pan the table and `,` or `.` to rotate it in quarter turns. Drag the minimap with the left button to move the table view and with the right button to move the GM view. Enable **Рамка** (Frame) to move the table view from the main map by dragging the frame label with the left button.
5. Press `Space` or **Шторка** (Curtain) to show the scene. The player screen shows revealed cells and their contents. Closing the curtain preserves the fog mask.

### Scene library

A new default library includes 37 maps. You get 32 maps across eight biomes and five three-level keeps. Search for `#Keeps` to find the latter. Old Well Keep starts with all floors revealed. Close the curtain before opening it if you want to set up fog first.

Updating preserves your scenes and earlier starter maps. Upgrading from 8.2.0a or 8.2.1a does not duplicate starter maps or restore deleted ones. Custom data folders do not receive the collection automatically. To transfer a map, select **Default folder** in settings, restart the game and copy its `.ron` file from the `Сцены` directory. Switch back to your library and choose **Import…**.

- **Continue** opens the last scene used in the registry editor. Use the controls beside search to sort by name or creation date in either direction. The initial order is newest first. The library remembers your choice.
- Click **Folders +** to create a folder. Drag a card onto a folder or right-click it, select **Move to…**, and choose a destination in the card menu. Choose **Unfiled** to remove the folder assignment. **All scenes** shows the entire collection. Right-click a custom folder to rename or delete it. Confirming deletion moves its scenes to **Unfiled**.

- **Новая сцена** (New Scene) asks for a name and the map dimensions in cells. Enter width and height separately. A blank width defaults to 30 cells and a blank height to 20. **Auto-expand scene** allows building tools to grow the map at its edges. You can change this later in the **Scene** menu. Each side can be 1 to 1000 cells. A new scene starts with its fog mask revealed and ambient outdoor lighting set to daylight. Set up fog before showing the map.
- Click a scene tile to open it. Right-click for Open, Rename, Tags and Delete. Separate tags with commas. Search by name, theme or tag. A query such as `#Keeps` matches an exact tag.
- **Импорт…** (Import) in the scene library or campaign scene picker adds local `.ron` files. To share a scene, copy its `.ron` file from the scene directory. The file includes any player image and its markers.
- Deleted scenes move to **Корзина** (Trash). Open it and choose **Восстановить** (Restore) from a tile menu. `Esc` dismisses a dialog or menu and can take you back from a library screen.

### Scene generator

Choose **Generate…** in the scene registry. Select a theme, size and room count per floor. Try **Stone dungeon** at 36 × 24 with six rooms and seed 73, then click **Preview**. Leave room for at least two rows of two rooms (16 × 16 cells) for alternate routes. Rooms that only fit in a single row connect in sequence.

The theme and seed determine the arrangement of halls, wings and shortcuts. For a pillared hall, try **Stone dungeon** at 64 × 48 with 12 rooms and seed 1. For a winding river with a bridge, try **Roads and crossings** at 48 × 36 with eight rooms and seed 3. If the map cannot fit rooms on both banks, the crossing moves to the entrance.

Larger houses and castles get an upper floor. Caves, crypts and dungeons get a basement on larger maps. Use the buttons above the preview to inspect each floor. Two staircases connect the levels. **Change furnishings** rearranges props across both floors while keeping passages and stairs in place. **Another layout** changes the seed and builds a fresh plan. **Create scene** opens the ground floor in the editor with the curtain closed.

### Map editor

Pick a tool on the ribbon, then choose its mode. The left panel contains tool settings and the palette. The minimap floats at the top right of the map. Hover over the ribbon for descriptions and shortcuts.

| Tool | Modes and controls |
| --- | --- |
| **Выбор** / Select (`S`) | Click a prop, effect or light and then its destination. Pointer marks a revealed cell, Hand pans the GM view, and Route measures a path. |
| **Местность** / Terrain (`M`) | Paint with the brush or choose a shape below the ribbon. Fill Room fills up to walls and doors. Erase restores the default terrain. |
| **Стены** / Walls (`W`) | Hold the left button and drag to draw a **Freehand wall**. **Line** joins points. **Room** encloses an area. **Corridor** connects rooms. Remove Wall replaces walls and openings under the brush with floor. |
| **Двери** / Doors (`O`) | Choose a standard or secret door, gate or window from the palette. Hover over a wall to check the fit, then place the opening. **Restore wall** removes the opening. |
| **Предметы** / Props (`P`) | Place a palette item, scatter vegetation with Undergrowth or remove objects within a brush area. |
| **Эффекты** / Effects (`E`) | Click to place the selected effect or use the brush to remove effects. |
| **Свет** / Light (`L`) | Place a source, paint bright light, dim light or darkness, or clear sources and zones with Remove Light. |
| **Туман войны** / Fog (`F`) | Choose the brush for individual cells or room mode for a connected area. The eye buttons on the ribbon switch between revealing and hiding. Hold `Shift` to temporarily reverse the action. |
| **Заклинания** / Spells (`Z`) | Select Cast to aim an area, or Remove Spell to clear the area under the cursor. The trash button clears every active spell. |

In the **Light** tool, the Scene button shows the current ambient light level. Click it or press `N` to cycle levels.

**Search.** Press `Ctrl+F` to find a tool or a palette item. The search field on the left filters the current palette.

**Palette.** Tabs hold terrain, walls, doors, props, effects and light sources. Search by name, narrow the list with filters and revisit recent items. Right-click a tile to toggle its favorite flag. `1`–`9` pick the first visible palette tiles. In brush modes, use the slider, `[` and `]`, or `Alt` + wheel to change brush size.

#### Connect a tower to a cave

1. Press `W` and choose **Room → Circle**. Select **Building**, pick a stone wall and leave **Add floor** checked. Hold the left mouse button at the center and drag to the rim. Watch the size as you drag. Hold `Shift` to move the circle without changing its radius. Release the mouse button to build. While the **+** handle remains visible on an unmodified circle, drag it to reposition the circle.
2. Choose **Cave** nearby. It defaults to **Natural**. Set the roughness and drag between opposite corners. For a regular outline, choose another shape and select **Natural**. Walls built without a floor do not generate a roof.
3. Select **Corridor**, choose a width of 1 to 5 cells and click inside the tower. Click at each bend and end inside the cave. Press `Esc` to finish. Add a second corridor for an alternate route.
4. Press `O`, choose a door in the left palette and hover over the curved wall. **Auto** chooses the axis and previews adjustments to nearby cells. Switch to **Horizontal** or **Vertical** to set the axis yourself. Gates need two neighboring cells with clear approaches. Press `D` over either leaf to toggle both. A closed secret door looks like a wall to players. A window lets light through and blocks movement.
5. To remove a door, choose **Remove opening** and click it. If you have edited adjacent cells since placing it, check for a conflict message. For an open passage, choose **Breach** in the wall menu.

**Other shapes.** Drag between opposite corners for rectangles and ellipses. For a regular polygon, choose the number of sides and drag from the center to a vertex. With **By points**, click the vertices in order and click the first one again to close the outline. Right-click to undo the last point. Terrain supports these shapes too. **Round corners** is on by default. It changes how corners look while keeping the same gameplay cells.

**Overlapping rooms.** Hover over an icon for a description. In **Room** mode, **Remove walls where rooms overlap** is on by default. Draw a room over part of another to join them. Clear the checkbox before drawing to keep the partition. Turn off **Add floor** to draw just the walls.

**Passages.** Choose **Corridor**, set the width and draw from one room to another. The GM sees the full width before releasing the mouse button. Outside, corridors get a floor and side walls even over paving. Inside rooms, existing floors stay in place and no side walls are added. Continue from the last point or press `Esc` to finish. Use **Cut floor** for an opening to the level below.

**Preview and undo.** Only the GM sees the draft. If a prop, stair or opening conflicts with the plan, use the hint to adjust its outline. `Esc` cancels a draft or ends a line or corridor chain. Undo completed sections with `Ctrl+Z`. To change a roof finish, right-click the visible roof from the floor above and choose a material. Natural finishes include **Rock**, **Earth** and **Grass**.

**Railings.** Open the Railings group and choose a finish in the left palette.

**Objects, effects and lights.** Click an item in Select mode or double-click it on the map. Click its destination to place it. Press `R` to turn the preview 90° clockwise, scroll to zoom the map or press `Esc` to cancel a move. Outside placement and movement, `R` rotates the item under the cursor. Legacy point lights have no direction.

Press `Delete` to remove the selected item. Without a selection this removes one visible item under the cursor in the same order as Select, starting with a prop, then an effect or a light. To target a specific item in a stack, use the cell menu. When placing over an existing item, the editor waits up to 450 ms for a second click. During that interval, `Esc`, `Delete` or `Ctrl+Z` cancel the pending placement. Press `Ctrl+Z` to undo removal.

**Vegetation.** The Undergrowth density button cycles four levels, and vegetation can overlap. Bridges and some boats let routes cross water.

### Run a session

**Fog and doors.** Select **Fog of war** (`F`) and keep the curtain closed while preparing the initial reveal. Choose Reveal or Hide on the ribbon and left-click the map. For the entire current floor, click **Reveal floor…** or **Hide floor…** at the bottom of the palette and confirm. You can also toggle named areas individually in the palette. With the fog tool selected, `1`–`3` toggle the first three named areas. Press `D` with the cursor over a door or gate, or use its context menu.

**Lighting and effects.** `N` cycles daylight, dusk and darkness outdoors. Light from a source reaches around obstacles within its radius. Outdoor light enters through windows, open doors, open gates and breaches. Campfires, fireplaces and lamps give off light. Smoke, flies, birds and wind add animation. Paint a light zone where you need to set the light level explicitly.

**Spells.** Click the **Spells** tool and choose a spell from the list. Click **Cast** to reopen the list. Click once for a template without a direction. For a cone, line or other directional shape, click the origin, aim and click again to cast. The preview shows the area. Some spells spread around barriers while others stop at them. Instant effects expire automatically. Clear lasting areas individually or all at once. Active spells reset when a scene opens.

Templates include Fireball, Darkness, Fog Cloud, Stinking Cloud, Spirit Guardians, Ice Storm, Burning Hands, Cone of Cold, Lightning Bolt, Gust of Wind, Wall of Fire, Wall of Force, Thunderwave and Web.

**Routes, notes and pointer.** In Route mode, click waypoints in order. The route avoids obstacles and diagonal steps alternate between 5 and 10 feet. The tooltip at the cursor shows the total distance in feet, including stairs. Right-click a staircase to continue on another floor. Choose **Undo point** to remove the last waypoint. Press `Esc` or click the trash button to clear the route. In Pointer mode, click a revealed cell to mark it on the player display. Use the cell menu to add, edit or remove a private GM note. Choose a note under **Scene notes** to center the GM map on it.

**GM view.** Scroll to zoom toward the cursor and use `Home` to fit the map. Pan with the middle button, `Alt` + left drag or left drag in Hand mode (`H`). `G` toggles the GM grid. The minimap shows the frames of the GM and table views. Use **Collapse** to edit cells underneath it and **Expand minimap** on the top ruler to restore the previous view.

### Player image

1. Choose **Сцена → Изображение для игроков** (Scene → Player Image) and click **Загрузить изображение** (Load Image). PNG and JPEG files can be up to 12 MiB, 8192 pixels on either side and 32 million pixels in total.
2. Scroll to zoom toward the cursor and middle-drag to pan. `Home` or **По размеру окна** (Fit to Window) fits the whole image. The table shares the image focus and relative zoom, accounting for its own window size.
3. Left-click to place a numbered marker and right-click to remove the marker under the cursor. Press `Space` or use **Показать игрокам** (Show Players) to open the image curtain.
4. **К сцене** (Back to Scene) or `Esc` returns to the map. Returning to the map or changing the image closes the curtain. **Удалить изображение** (Remove Image) clears the picture and its markers. The scene saves the image and markers. Pan and zoom belong to the current view.

### Campaigns and sessions

1. Open **Кампании и сессии → Новая кампания** (Campaigns and Sessions → New Campaign), enter a name and open its tile.
2. Open **Campaign settings → Players**, enter the first name and use **+ Player** for each additional row. Select a name to edit it or **Remove** to delete its row. Select **Save**. In **Curtains**, add a PNG or JPEG. Select its name to preview it, then **Use curtain** to apply it. Deleting the active curtain restores the table logo. **Сцена из реестра** (Scene from Library) creates a separate copy of the selected scene and opens it for play.
3. Right-click a campaign or campaign scene tile to open, rename or delete it. Edits during play save to the campaign scene copy. The source scene stays in the library.
4. **Продолжить игру** (Continue Game) reopens the last scene. The campaign automatically records the session date and scenes visited in the campaign file.

### Saves and diagnostics

Before updating, close the game and back up the entire data folder selected in settings. Version 8.3.0a reads scenes and campaigns from 8.1.0a, 8.2.0a and 8.2.1a. Saving, including autosave, writes scene format 18 and campaign format 23. To go back to 8.1.0a, use the backup made before updating.

- Save with `Ctrl+S` or **Файл → Сохранить сцену** (File → Save Scene). The editor autosaves and attempts to save on exit. `Ctrl+Z` undoes up to 30 completed edits in the current scene. One held-button brush stroke counts as one edit.
- The **Documents → DnD Table** folder contains `Сцены` (RON scenes), `Сцены/trash` (deleted scenes), `Сцены/palette-favorites.txt` (favorites) and `Кампании` (campaigns). Close the app and copy the `DnD Table` folder to back up or move all of this data.
- If the table opens on the wrong screen, check that the TV is connected in **Extend** mode and restart the app. If players see the curtain or an empty map, check the curtain and fog mask separately.
- Windows logs are in `%LOCALAPPDATA%/DnD Table/logs/`. `latest.log` holds the current launch and GPU information. `previous.log` holds the previous launch.
