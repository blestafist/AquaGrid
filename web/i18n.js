(() => {
  "use strict";

  // English source text -> [Polish, Russian, German].
  const messages = {
    // App bar and navigation
    "AquaGrid — Architekt Puzzle Studio": [
      "AquaGrid — studio łamigłówek Architekt",
      "AquaGrid — студия головоломок «Архитект»",
      "AquaGrid — Architekt-Rätselstudio",
    ],
    "Main navigation": ["Nawigacja główna", "Основная навигация", "Hauptnavigation"],
    "Language": ["Język", "Язык", "Sprache"],
    "Library": ["Biblioteka", "Библиотека", "Bibliothek"],
    "Generate": ["Generuj", "Создать", "Generieren"],
    "Import / Export": ["Import / Eksport", "Импорт / Экспорт", "Import / Export"],
    "New puzzle": ["Nowa łamigłówka", "Новая головоломка", "Neues Rätsel"],
    "Light theme": ["Jasny motyw", "Светлая тема", "Helles Design"],
    "Dark theme": ["Ciemny motyw", "Тёмная тема", "Dunkles Design"],
    "How to play?": ["Jak grać?", "Как играть?", "Anleitung"],

    // Puzzle heading and options
    "Loading puzzle…": ["Wczytywanie łamigłówki…", "Загрузка головоломки…", "Rätsel wird geladen…"],
    "Tanks placed": ["Zbiorniki", "Резервуары", "Tanks"],
    "Puzzle options": ["Opcje łamigłówki", "Параметры головоломки", "Rätseloptionen"],
    "Share to Public catalog": ["Udostępnij w katalogu", "Добавить в общий каталог", "Im Katalog teilen"],
    "Clear board": ["Wyczyść planszę", "Очистить поле", "Spielfeld leeren"],
    "Delete puzzle": ["Usuń łamigłówkę", "Удалить головоломку", "Rätsel löschen"],

    // Board tools & grid
    "Puzzle board": ["Plansza łamigłówki", "Игровое поле", "Spielfeld"],
    "Board tools": ["Narzędzia planszy", "Инструменты поля", "Werkzeuge"],
    "Tank": ["Zbiornik", "Резервуар", "Tank"],
    "Mark X": ["Znak X", "Отметка X", "Markierung X"],
    "Note": ["Notatka", "Заметка", "Notiz"],
    "Link": ["Połącz", "Связь", "Verbinden"],
    "Erase": ["Wymaż", "Стереть", "Radieren"],
    "Place or remove a tank (T or 1)": [
      "Ustaw lub usuń zbiornik (T lub 1)",
      "Поставить или убрать резервуар (T или 1)",
      "Tank setzen oder entfernen (T oder 1)",
    ],
    "Mark cells as excluded (X or 2)": [
      "Oznacz wykluczone pola (X lub 2)",
      "Отметить исключённые клетки (X или 2)",
      "Felder ausschließen (X oder 2)",
    ],
    "Mark a possible tank location (N or 3)": [
      "Zaznacz możliwe miejsce na zbiornik (N lub 3)",
      "Отметить возможное место резервуара (N или 3)",
      "Möglichen Tank-Standort markieren (N oder 3)",
    ],
    "Connect a house and tank (L or 4)": [
      "Połącz domek ze zbiornikiem (L lub 4)",
      "Связать домик с резервуаром (L или 4)",
      "Haus mit Tank verbinden (L oder 4)",
    ],
    "Erase marks (E or 5)": [
      "Wymaż oznaczenia (E lub 5)",
      "Стереть отметки (E или 5)",
      "Markierungen entfernen (E oder 5)",
    ],
    "Undo and redo": ["Cofanie i ponawianie", "Отмена и повтор", "Rückgängig und wiederholen"],
    "Undo": ["Cofnij", "Отменить", "Rückgängig"],
    "Redo": ["Ponów", "Повторить", "Wiederholen"],
    "Undo (Ctrl+Z)": ["Cofnij (Ctrl+Z)", "Отменить (Ctrl+Z)", "Rückgängig (Strg+Z)"],
    "Redo (Ctrl+Y)": ["Ponów (Ctrl+Y)", "Повторить (Ctrl+Y)", "Wiederholen (Strg+Y)"],
    "Puzzle cells and clues": ["Pola i wskazówki łamigłówki", "Клетки и подсказки поля", "Rätselfelder und Hinweise"],
    "Row": ["Wiersz", "Строка", "Zeile"],
    "Column": ["Kolumna", "Столбец", "Spalte"],
    "House": ["Domek", "Домик", "Haus"],
    "Empty": ["Puste pole", "Пустая клетка", "Leeres Feld"],
    "Linked": ["Połączono", "Связано", "Verbunden"],
    "Conflict": ["Konflikt", "Конфликт", "Konflikt"],
    "Select to cross off": ["Kliknij, aby przekreślić", "Нажмите, чтобы зачеркнуть", "Klicken zum Durchstreichen"],
    "Up": ["Góra", "Сверху", "Oben"],
    "Down": ["Dół", "Снизу", "Unten"],
    "Left": ["Lewo", "Слева", "Links"],
    "Right": ["Prawo", "Справа", "Rechts"],
    "Blocked sides: {sides}": ["Zablokowane strony: {sides}", "Заблокированы стороны: {sides}", "Gesperrte Seiten: {sides}"],
    "Block this side: its tank is not here (Shift+Arrow)": [
      "Zablokuj tę stronę: tu nie ma zbiornika tego domku (Shift+strzałka)",
      "Заблокировать сторону: резервуара этого домика здесь нет (Shift+стрелка)",
      "Seite sperren: Der Tank dieses Hauses ist nicht hier (Umschalt+Pfeil)",
    ],
    "Unblock this side (Shift+Arrow)": [
      "Odblokuj tę stronę (Shift+strzałka)",
      "Снять блокировку стороны (Shift+стрелка)",
      "Seite freigeben (Umschalt+Pfeil)",
    ],

    // How to play modal
    "How to play Architekt": ["Jak grać w Architekta", "Как играть в «Архитект»", "So spielst du Architekt"],
    "Rules": ["Zasady", "Правила", "Regeln"],
    "Controls": ["Sterowanie", "Управление", "Steuerung"],
    "Assistants": ["Asystenci", "Помощники", "Assistenten"],
    "Branches & checkpoints": [
      "Gałęzie i punkty zapisu",
      "Ветки и точки сохранения",
      "Zweige und Speicherpunkte",
    ],
    "Give every house exactly one tank in a cell directly above, below, left, or right of it. Link each tank to its house. Tanks cannot touch, even diagonally.": [
      "Przypisz każdemu domkowi dokładnie jeden zbiornik na polu bezpośrednio nad nim, pod nim, po lewej lub po prawej. Połącz każdy zbiornik z jego domkiem. Zbiorniki nie mogą się stykać, nawet po przekątnej.",
      "У каждого домика должен быть ровно один резервуар в соседней клетке сверху, снизу, слева или справа. Свяжите каждый резервуар с его домиком. Резервуары не могут соприкасаться даже по диагонали.",
      "Setze für jedes Haus genau einen Tank auf ein Feld direkt darüber, darunter, links oder rechts davon. Verbinde jeden Tank mit seinem Haus. Tanks dürfen sich nicht berühren, auch nicht diagonal.",
    ],
    "The clues tell you how many tanks belong in each row or column. Select a clue to cross it off.": [
      "Liczby przy planszy wskazują, ile zbiorników ma być w każdym wierszu i każdej kolumnie. Kliknij liczbę, aby ją przekreślić.",
      "Числа по краям показывают, сколько резервуаров должно быть в каждой строке и каждом столбце. Нажмите на число, чтобы зачеркнуть его.",
      "Die Zahlen am Rand zeigen, wie viele Tanks in jede Zeile und Spalte gehören. Klicke auf eine Zahl, um sie durchzustreichen.",
    ],
    "Select a tool, then click or tap a cell. On a mouse, right-click to mark X or drag to mark several cells.": [
      "Wybierz narzędzie, a potem kliknij lub dotknij pola. Prawym przyciskiem myszy szybko oznaczysz X, a przeciągnięciem zaznaczysz wiele pól naraz.",
      "Выберите инструмент и нажмите на клетку. Правый клик быстро ставит X, а перетаскивание отмечает сразу несколько клеток.",
      "Wähle ein Werkzeug und klicke oder tippe auf ein Feld. Per Rechtsklick setzt du schnell ein X, durch Ziehen markierst du mehrere Felder.",
    ],
    "With the Link tool, select a house and then an adjacent cell, or drag from the house. An empty cell gets a tank automatically.": [
      "Narzędziem „Połącz” wybierz domek, a potem sąsiednie pole, lub przeciągnij z domku na to pole. Puste pole automatycznie zamieni się w zbiornik.",
      "Инструментом «Связь» выберите домик и соседнюю клетку или проведите от домика к клетке. В пустой клетке резервуар появится автоматически.",
      "Wähle mit „Verbinden“ ein Haus und ein Nachbarfeld oder ziehe vom Haus aus. Auf einem leeren Feld wird automatisch ein Tank gesetzt.",
    ],
    "Know a house's tank is not on one side? Click that edge of the house to block it, and click again to unblock. On the keyboard, focus the house and press Shift+Arrow. A blocked side only rules out that house: the cell can still hold a tank for another house.": [
      "Wiesz, że zbiornik domku nie stoi po którejś stronie? Kliknij tę krawędź domku, aby ją zablokować, a ponownie, aby odblokować. Na klawiaturze zaznacz domek i naciśnij Shift+strzałkę. Blokada wyklucza tylko ten domek: pole nadal może mieć zbiornik innego domku.",
      "Знаете, что резервуар домика не с этой стороны? Нажмите на этот край домика, чтобы заблокировать его, и ещё раз, чтобы снять блокировку. С клавиатуры выберите домик и нажмите Shift+стрелку. Блокировка исключает только этот домик: в клетке всё ещё может стоять резервуар другого домика.",
      "Du weißt, dass der Tank eines Hauses nicht auf einer Seite liegt? Klicke auf diese Kante des Hauses, um sie zu sperren, und erneut, um sie freizugeben. Per Tastatur: Haus wählen und Umschalt+Pfeil drücken. Die Sperre schließt nur dieses Haus aus: Das Feld kann weiterhin den Tank eines anderen Hauses enthalten.",
    ],
    "Use arrow keys to move around the board and Enter or Space to use a tool. Press 1–5 to choose a tool, Ctrl+Z to undo, and Ctrl+Y to redo (use ⌘ on Mac).": [
      "Poruszaj się po planszy strzałkami, a Enter lub spacja używają narzędzia. Klawisze 1–5 wybierają narzędzie, Ctrl+Z cofa ruch, a Ctrl+Y go ponawia (⌘ na Macu).",
      "Перемещайтесь по полю стрелками, Enter или пробел применяют инструмент. Клавиши 1–5 выбирают инструмент, Ctrl+Z отменяет ход, Ctrl+Y повторяет (⌘ на Mac).",
      "Bewege dich mit den Pfeiltasten über das Feld und nutze Enter oder Leertaste zum Anwenden. 1–5 wählen das Werkzeug, Strg+Z macht rückgängig, Strg+Y wiederholt (⌘ auf dem Mac).",
    ],
    "Use Check board to verify whether your current board can still be solved and highlight mistakes, or use Hint to place and link one valid tank.": [
      "„Sprawdź planszę” weryfikuje, czy obecny układ ma rozwiązanie i wskazuje błędy, a „Podpowiedź” wstawia i łączy jeden pewny zbiornik.",
      "«Проверить» проверяет, можно ли решить поле из текущего состояния и подсвечивает ошибки, а «Подсказка» ставит и связывает один верный резервуар.",
      "„Prüfen“ kontrolliert, ob das aktuelle Spielfeld noch lösbar ist und markiert Fehler; „Hinweis“ setzt und verbindet einen gültigen Tank.",
    ],
    "Turn on Show conflicts to flag rule violations as you play, and Lazy Mode to automatically place X marks around tanks and in completed rows or columns.": [
      "Włącz „Pokaż konflikty”, aby widzieć naruszenia zasad na bieżąco, oraz „Lazy Mode”, by automatycznie wykluczać pola wokół zbiorników i w ukończonych liniach.",
      "Включите «Показывать конфликты» для подсветки нарушений правил и «Lazy Mode» для автоматического исключения клеток вокруг резервуаров и в заполненных рядах.",
      "Aktiviere „Konflikte zeigen“, um Regelverstöße live zu sehen, und „Lazy Mode“, um unmögliche Felder um Tanks und in fertigen Linien automatisch zu markieren.",
    ],
    "Think of main as your primary solution and a checkpoint as a bookmark at a moment you trust.": [
      "Traktuj gałąź „main” jako główną wersję planszy, a punkt zapisu jako zakładkę w miejscu, którego jesteś pewien.",
      "Считайте «main» основным решением, а точку сохранения — закладкой на моменте, в котором вы уверены.",
      "Sieh „main“ als deinen Hauptentwurf und einen Speicherpunkt als Lesezeichen an einer sicheren Stelle.",
    ],
    "Use New branch to open a separate side draft where you can test a guess without changing main. If the guess works out, press the Merge into main arrow to copy those moves back into main.": [
      "Kliknij „Nowa gałąź”, aby utworzyć osobny brudnopis i przetestować pomysł bez psucia głównej planszy. Gdy się sprawdzi, użyj strzałki „Scal z main”, aby przenieść ruchy do main.",
      "Нажмите «Новая ветка», чтобы открыть отдельный черновик и проверить догадку, не меняя main. Если вариант удачный, нажмите стрелку «Влить в main», чтобы перенести ходы обратно.",
      "Mit „Neuer Zweig“ öffnest du einen Nebenentwurf, um eine Idee gefahrlos zu testen. Klappt sie, übernimm die Züge mit dem Pfeil „In main übernehmen“.",
    ],
    "Click any move on the timeline to jump to it. Use Reset branch to here on a checkpoint or earlier move to erase everything that came after it (side branches stay safe). Use Archive to hide finished drafts from the active bar while keeping their history.": [
      "Kliknij dowolny krok na osi historii, aby do niego wrócić. Ikona cofnięcia przy punkcie zapisu lub wcześniejszym kroku trwale usuwa późniejsze ruchy w tej gałęzi (inne gałęzie pozostają bezpieczne). Archiwum ukrywa stare gałęzie na pasku, zachowując ich historię.",
      "Нажмите на любой ход на шкале, чтобы перейти к нему. Кнопка полного сброса у точки сохранения или раннего хода очищает всё, что было сделано после (остальные ветки не пострадают). Архивация скрывает ненужные ветки из активных, сохраняя историю.",
      "Klicke im Verlauf auf einen Zug, um dorthin zu springen. Mit „Zweig hierher zurücksetzen“ an einem Speicherpunkt oder früheren Zug löschst du alle späteren Züge (Nebenzweige bleiben sicher). „Archivieren“ blendet fertige Entwürfe oben aus, behält aber ihren Verlauf.",
    ],

    // Sidebar: Solve & Branches
    "Solving and branches": ["Rozwiązywanie i gałęzie", "Решение и ветки", "Lösen und Zweige"],
    "Solve": ["Rozwiązywanie", "Решение", "Lösen"],
    "Check board": ["Sprawdź planszę", "Проверить", "Prüfen"],
    "Hint": ["Podpowiedź", "Подсказка", "Hinweis"],
    "Place and link one tank": [
      "Ustaw i połącz jeden zbiornik",
      "Поставить один резервуар и связать его с домиком",
      "Einen Tank setzen und mit seinem Haus verbinden",
    ],
    "Show conflicts": ["Pokaż konflikty", "Показывать конфликты", "Konflikte zeigen"],
    "Lazy Mode": ["Lazy Mode", "Lazy Mode", "Lazy Mode"],
    "Fill X marks now": ["Uzupełnij X teraz", "Расставить X сейчас", "X-Felder füllen"],
    "Show solution": ["Pokaż rozwiązanie", "Показать решение", "Lösung zeigen"],
    "Branches": ["Gałęzie", "Ветки", "Zweige"],
    "Name (optional)": ["Nazwa (opcjonalnie)", "Название (необязательно)", "Name (optional)"],
    "Checkpoint or branch name (optional)": [
      "Nazwa punktu zapisu lub gałęzi (opcjonalna)",
      "Название точки сохранения или ветки (необязательно)",
      "Name des Speicherpunkts oder Zweigs (optional)",
    ],
    "Save checkpoint": ["Zapisz punkt", "Точка сохр.", "Speicherpunkt"],
    "New branch": ["Nowa gałąź", "Новая ветка", "Neuer Zweig"],
    "Branch history": ["Historia gałęzi", "История веток", "Zweigverlauf"],
    "HEAD": ["HEAD", "HEAD", "HEAD"],
    "Switch branch": ["Przełącz gałąź", "Переключить ветку", "Zweig wechseln"],
    "Fork from this step": ["Utwórz gałąź od tego kroku", "Создать ветку от этого шага", "Ab hier abzweigen"],
    "Fork branch": ["Utwórz gałąź", "Создать ветку", "Zweig erstellen"],
    "Merge into main": ["Scal z main", "Влить в main", "In main übernehmen"],
    "Archive branch": ["Archiwizuj gałąź", "Архивировать ветку", "Zweig archivieren"],
    "Restore branch": ["Przywróć z archiwum", "Восстановить из архива", "Wiederherstellen"],
    "Archived": ["Zarchiwizowana", "В архиве", "Archiviert"],
    "Archived ({count})": ["Archiwum ({count})", "Архив ({count})", "Archiv ({count})"],
    "Branch archived": ["Zarchiwizowano gałąź", "Ветка перенесена в архив", "Zweig archiviert"],
    "Branch restored": ["Przywrócono gałąź", "Ветка восстановлена", "Zweig wiederhergestellt"],
    "Reset branch to here": [
      "Cofnij gałąź tutaj (wyczyść późniejsze)",
      "Сбросить ветку сюда (удалить всё после)",
      "Zweig hierher zurücksetzen",
    ],
    "Reset branch {name} to this point and erase all later moves?": [
      "Cofnąć gałąź „{name}” do tego miejsca i trwale usunąć wszystkie późniejsze ruchy?",
      "Сбросить ветку «{name}» к этому моменту и удалить все ходы после него?",
      "Zweig „{name}“ auf diesen Punkt zurücksetzen und alle späteren Züge löschen?",
    ],
    "Branch history reset to checkpoint": [
      "Cofnięto historię gałęzi do punktu zapisu",
      "История ветки сброшена к точке сохранения",
      "Zweigverlauf auf Speicherpunkt zurückgesetzt",
    ],
    "Branch history reset to step": [
      "Cofnięto historię gałęzi do wybranego kroku",
      "История ветки сброшена к выбранному шагу",
      "Zweigverlauf auf Schritt zurückgesetzt",
    ],
    "Cannot archive the main branch": [
      "Nie można zarchiwizować gałęzi main",
      "Нельзя архивировать ветку main",
      "Der Zweig main kann nicht archiviert werden",
    ],
    "Delete branch": ["Usuń gałąź", "Удалить ветку", "Zweig löschen"],
    "Delete checkpoint": ["Usuń punkt zapisu", "Удалить точку сохранения", "Speicherpunkt löschen"],
    "Restore checkpoint": ["Przywróć punkt zapisu", "Восстановить точку сохранения", "Speicherpunkt laden"],
    "Orphaned checkpoints": ["Starsze punkty zapisu", "Отдельные точки сохранения", "Weitere Speicherpunkte"],

    // Import & Export Modal
    "Close": ["Zamknij", "Закрыть", "Schließen"],
    "Cancel": ["Anuluj", "Отмена", "Abbrechen"],
    "Import & Export": ["Import i eksport", "Импорт и экспорт", "Import & Export"],
    "Import and export sections": ["Sekcje importu i eksportu", "Разделы импорта и экспорта", "Import- und Exportbereiche"],
    "Import JSON": ["Import JSON", "Импорт JSON", "JSON importieren"],
    "Export": ["Eksport", "Экспорт", "Export"],
    "Photo → JSON": ["Zdjęcie → JSON", "Фото → JSON", "Foto → JSON"],
    "Upload .json file": ["Wczytaj plik .json", "Загрузить .json", ".json-Datei laden"],
    "Paste either a Blank Puzzle JSON or a Saved Game JSON below:": [
      "Wklej poniżej JSON pustej planszy lub zapisanej gry:",
      "Вставьте ниже JSON пустого поля или сохранённой игры:",
      "Füge hier das JSON eines leeren Rätsels oder Spielstands ein:",
    ],
    "Puzzle or saved game JSON": ["JSON planszy lub zapisu gry", "JSON поля или сохранения", "Rätsel- oder Spielstand-JSON"],
    "Also publish to Public catalog": [
      "Opublikuj też w katalogu publicznym",
      "Также добавить в общий каталог",
      "Auch im öffentlichen Katalog teilen",
    ],
    "Import & Validate": ["Importuj i sprawdź", "Импортировать", "Importieren & prüfen"],
    "Saved game": ["Zapisana gra", "Сохранённая игра", "Spielstand"],
    "Includes marks, links, branches, and checkpoints.": [
      "Zawiera oznaczenia, połączenia, gałęzie i punkty zapisu.",
      "Включает отметки, связи, ветки и точки сохранения.",
      "Enthält Markierungen, Verbindungen, Zweige und Speicherpunkte.",
    ],
    "Download Save (.json)": ["Pobierz zapis (.json)", "Скачать сохранение (.json)", "Spielstand laden (.json)"],
    "Copy Save JSON": ["Kopiuj zapis JSON", "Копировать сохранение", "Spielstand kopieren"],
    "Blank puzzle": ["Pusta plansza", "Пустое поле", "Leeres Rätsel"],
    "Clean puzzle layout without your moves.": [
      "Czysty układ łamigłówki bez Twoich ruchów.",
      "Чистое поле головоломки без ваших ходов.",
      "Sauberes Rätsel ohne deine Züge.",
    ],
    "Download Blank (.json)": ["Pobierz pustą (.json)", "Скачать пустое (.json)", "Leeres Rätsel (.json)"],
    "Copy Blank JSON": ["Kopiuj pusty JSON", "Копировать пустое", "Leeres JSON kopieren"],
    "Photo → JSON via LLM": ["Zdjęcie → JSON przez LLM", "Фото → JSON через LLM", "Foto → JSON per LLM"],
    "Copy this prompt and attach a photo of an Architekt puzzle in any vision LLM, then paste the result in Import JSON.": [
      "Skopiuj to polecenie i załącz zdjęcie łamigłówki w dowolnym modelu LLM z obsługą obrazów, a wynik wklej w zakładce Import JSON.",
      "Скопируйте этот запрос и прикрепите фото головоломки в любой LLM с поддержкой изображений, затем вставьте результат во вкладке «Импорт JSON».",
      "Kopiere diesen Prompt, hänge ein Foto des Rätsels in einem Vision-LLM an und füge das Ergebnis unter „JSON importieren“ ein.",
    ],
    "Copy LLM Prompt": ["Kopiuj polecenie LLM", "Копировать запрос LLM", "LLM-Prompt kopieren"],

    // Editor Modal
    "Create Puzzle (Editor)": ["Edytor łamigłówek", "Редактор головоломок", "Rätseleditor"],
    "Title": ["Tytuł", "Название", "Titel"],
    "Width": ["Szerokość", "Ширина", "Breite"],
    "Height": ["Wysokość", "Высота", "Höhe"],
    "Apply Size": ["Zastosuj rozmiar", "Применить размер", "Größe setzen"],
    "Sums: 0 / 0 · Houses: 0": ["Sumy: 0 / 0 · Domki: 0", "Суммы: 0 / 0 · Домики: 0", "Summen: 0 / 0 · Häuser: 0"],
    "Click grid cells to toggle houses, and enter column/row tank counts along the edges.": [
      "Klikaj pola, aby dodawać lub usuwać domki. Na krawędziach wpisz liczbę zbiorników w wierszach i kolumnach.",
      "Нажимайте на клетки, чтобы добавлять и убирать домики. По краям укажите число резервуаров для строк и столбцов.",
      "Klicke auf Felder, um Häuser zu setzen, und trage am Rand die Tank-Anzahl je Zeile und Spalte ein.",
    ],
    "Create Puzzle": ["Utwórz łamigłówkę", "Создать головоломку", "Rätsel erstellen"],
    "Row sum: {rows} · Col sum: {cols} · Houses: {houses}": [
      "Suma wierszy: {rows} · Suma kolumn: {cols} · Domki: {houses}",
      "Сумма строк: {rows} · Сумма столбцов: {cols} · Домики: {houses}",
      "Zeilensumme: {rows} · Spaltensumme: {cols} · Häuser: {houses}",
    ],

    // Random Puzzle Generator
    "Generate random puzzle": ["Wygeneruj losową łamigłówkę", "Случайная головоломка", "Zufälliges Rätsel erstellen"],
    "Difficulty": ["Poziom trudności", "Сложность", "Schwierigkeit"],
    "Easy": ["Łatwy", "Лёгкая", "Leicht"],
    "Medium": ["Średni", "Средняя", "Mittel"],
    "Hard": ["Trudny", "Сложная", "Schwer"],
    "Very hard": ["Bardzo trudny", "Очень сложная", "Sehr schwer"],
    "Direct logic only": ["Tylko prosta logika", "Только базовая логика", "Nur direkte Logik"],
    "Mostly basic logic, plus row and column patterns": [
      "Głównie prosta logika oraz układy w wierszach i kolumnach",
      "В основном простая логика и закономерности в строках и столбцах",
      "Meist einfache Logik, dazu Muster in Zeilen und Spalten",
    ],
    "Tricky line patterns or house–tank chains": [
      "Trudne układy w liniach lub łańcuchy powiązań domków ze zbiornikami",
      "Сложные закономерности в линиях или цепочки связей домов и баков",
      "Knifflige Linienmuster oder Zuordnungsketten zwischen Häusern und Tanks",
    ],
    "Prove a move by ruling out its opposite": [
      "Udowodnij poprawność ruchu, wykluczając przeciwną możliwość",
      "Докажите ход, исключив противоположный вариант",
      "Einen Zug beweisen, indem du das Gegenteil ausschließt",
    ],
    "Board size": ["Rozmiar planszy", "Размер поля", "Spielfeldgröße"],
    "Preset board sizes": ["Gotowe rozmiary planszy", "Готовые размеры поля", "Voreingestellte Größen"],
    "Title (optional)": ["Tytuł (opcjonalnie)", "Название (необязательно)", "Titel (optional)"],
    "Auto-generated title": ["Tytuł automatyczny", "Автоматическое название", "Automatischer Titel"],
    "Every generated puzzle is verified uniquely solvable by pure logic — no guessing required.": [
      "Każda wygenerowana łamigłówka ma jednoznaczne rozwiązanie i daje się rozwiązać wyłącznie logicznie, bez zgadywania.",
      "Каждая созданная головоломка имеет единственное решение и решается чисто логически — без угадывания.",
      "Jedes erzeugte Rätsel ist eindeutig und rein logisch lösbar – ganz ohne Raten.",
    ],
    "Generate puzzle": ["Generuj łamigłówkę", "Сгенерировать", "Rätsel generieren"],
    "Generating…": ["Generowanie…", "Генерация…", "Wird erstellt…"],
    "Width and height must be integers between 4 and 30.": [
      "Szerokość i wysokość muszą być liczbami całkowitymi od 4 do 30.",
      "Ширина и высота должны быть целыми числами от 4 до 30.",
      "Breite und Höhe müssen ganze Zahlen zwischen 4 und 30 sein.",
    ],
    "Generated {width}×{height} puzzle ({difficulty}, {houses} houses)": [
      "Wygenerowano łamigłówkę {width}×{height} ({difficulty}, domki: {houses})",
      "Создана головоломка {width}×{height} ({difficulty}, домиков: {houses})",
      "Rätsel {width}×{height} erstellt ({difficulty}, {houses} Häuser)",
    ],
    "Requested: {requested}. Generated: {actual}.": [
      "Wybrany poziom: {requested}. Wygenerowany poziom: {actual}.",
      "Выбранный уровень: {requested}. Получился: {actual}.",
      "Gewählt: {requested}. Erstellt: {actual}.",
    ],

    // Library Modal
    "Puzzle library": ["Biblioteka łamigłówek", "Библиотека головоломок", "Rätselbibliothek"],
    "Library sections": ["Sekcje biblioteki", "Разделы библиотеки", "Bibliotheksbereiche"],
    "My puzzles": ["Moje łamigłówki", "Мои головоломки", "Meine Rätsel"],
    "Public catalog": ["Katalog publiczny", "Общий каталог", "Öffentlicher Katalog"],
    "Find a puzzle": ["Szukaj łamigłówki", "Поиск головоломки", "Rätsel suchen"],
    "Share Current Puzzle": ["Udostępnij bieżącą", "Поделиться текущей", "Aktuelles Rätsel teilen"],
    "Add & play": ["Dodaj i graj", "Добавить и играть", "Hinzufügen"],
    "Download puzzle": ["Pobierz łamigłówkę", "Скачать головоломку", "Rätsel laden"],
    "Delete preset": ["Usuń szablon", "Удалить из каталога", "Vorlage löschen"],
    "No puzzles match your search.": [
      "Brak pasujących łamigłówek.",
      "Подходящих головоломок не найдено.",
      "Keine passenden Rätsel gefunden.",
    ],
    "No shared presets yet.": [
      "Brak udostępnionych plansz.",
      "Общих шаблонов пока нет.",
      "Noch keine öffentlichen Vorlagen.",
    ],
    "Built-in": ["Wbudowana", "Встроенная", "Integriert"],
    "Shared": ["Udostępniona", "Общая", "Öffentlich"],
    "Solved": ["Rozwiązana", "Решена", "Gelöst"],
    "In progress": ["W trakcie", "В процессе", "In Arbeit"],
    "Open": ["Otwórz", "Открыть", "Öffnen"],
    "Resume": ["Wznów", "Продолжить", "Fortsetzen"],
    "Houses: {count}": ["Domki: {count}", "Домики: {count}", "Häuser: {count}"],

    // Dynamic UI / Notifications / Confirmations
    "Conflicts: {count}": ["Konflikty: {count}", "Конфликты: {count}", "Konflikte: {count}"],
    "…and {count} more": ["…i jeszcze {count}", "…и ещё {count}", "… und {count} weitere"],
    "Merge {name} into main? The source branch will be kept.": [
      "Scalić „{name}” z main? Gałąź źródłowa zostanie zachowana.",
      "Влить «{name}» в main? Исходная ветка сохранится.",
      "„{name}“ in main übernehmen? Der Quellzweig bleibt erhalten.",
    ],
    "Merged {name} into main.": [
      "Scalono „{name}” z main.",
      "Ветка «{name}» влита в main.",
      "„{name}“ wurde in main übernommen.",
    ],
    "Delete branch {name}?": [
      "Usunąć gałąź „{name}”?",
      "Удалить ветку «{name}»?",
      "Zweig „{name}“ löschen?",
    ],
    "Branch deleted": ["Usunięto gałąź", "Ветка удалена", "Zweig gelöscht"],
    "Forked new branch": ["Utworzono nową gałąź", "Создана новая ветка", "Neuer Zweig erstellt"],
    "Rolled back to checkpoint": [
      "Przywrócono punkt zapisu",
      "Восстановлено из точки сохранения",
      "Speicherpunkt wiederhergestellt",
    ],
    "Checkpoint saved": ["Zapisano punkt", "Точка сохранения создана", "Speicherpunkt gesetzt"],
    "Created and switched to new branch": [
      "Utworzono nową gałąź i przełączono na nią",
      "Создана и открыта новая ветка",
      "Neuer Zweig erstellt und geöffnet",
    ],
    "Puzzle deleted": ["Usunięto łamigłówkę", "Головоломка удалена", "Rätsel gelöscht"],
    "Preset deleted": ["Usunięto z katalogu", "Удалено из каталога", "Vorlage gelöscht"],
    "Delete this puzzle and its saved progress?": [
      "Usunąć tę łamigłówkę i zapisany postęp?",
      "Удалить эту головоломку и её прогресс?",
      "Dieses Rätsel und seinen Spielstand löschen?",
    ],
    "Delete this preset from the public catalog?": [
      "Usunąć tę planszę z katalogu publicznego?",
      "Удалить этот шаблон из общего каталога?",
      "Diese Vorlage aus dem öffentlichen Katalog löschen?",
    ],
    "Clear marks and links on this branch? You can undo this.": [
      "Wyczyścić oznaczenia i połączenia w tej gałęzi? Możesz to cofnąć.",
      "Очистить отметки и связи в этой ветке? Это можно отменить.",
      "Markierungen und Verbindungen in diesem Zweig entfernen? Rückgängig möglich.",
    ],
    "Fill in the full solution? This changes the current board.": [
      "Wstawić pełne rozwiązanie? Zmieni to bieżącą planszę.",
      "Заполнить поле полным решением? Текущее поле изменится.",
      "Die vollständige Lösung eintragen? Das ändert das aktuelle Spielfeld.",
    ],
    "Solved! Every house is paired 1-to-1 and all clues & spacing rules match.": [
      "Rozwiązano! Każdy domek ma swój zbiornik, a liczby i odstępy się zgadzają.",
      "Решено! У каждого домика свой резервуар, все числа и правила соблюдены.",
      "Gelöst! Jedes Haus hat seinen Tank und alle Zahlen und Abstände stimmen.",
    ],
    "Opened puzzle in your library": [
      "Otwarto łamigłówkę w bibliotece",
      "Головоломка добавлена в вашу библиотеку",
      "Rätsel in deiner Bibliothek geöffnet",
    ],
    "Saved game to {filename}": [
      "Zapisano grę w {filename}",
      "Игра сохранена в {filename}",
      "Spielstand in {filename} gespeichert",
    ],
    "Saved blank puzzle to {filename}": [
      "Zapisano pustą planszę w {filename}",
      "Пустое поле сохранено в {filename}",
      "Leeres Rätsel in {filename} gespeichert",
    ],
    "Saved game JSON copied": [
      "Skopiowano zapis gry JSON",
      "Сохранение JSON скопировано",
      "Spielstand als JSON kopiert",
    ],
    "LLM prompt copied to clipboard": [
      "Skopiowano polecenie dla LLM",
      "Запрос для LLM скопирован",
      "LLM-Prompt in die Zwischenablage kopiert",
    ],
    "Clipboard unavailable — copy from the preview box below": [
      "Schowek niedostępny — skopiuj z podglądu poniżej",
      "Буфер обмена недоступен — скопируйте текст ниже",
      "Zwischenablage nicht verfügbar — aus der Vorschau unten kopieren",
    ],
    "Blank puzzle JSON copied": [
      "Skopiowano pustą planszę JSON",
      "Пустое поле JSON скопировано",
      "Leeres Rätsel als JSON kopiert",
    ],
    "Saved game restored (branches & checkpoints loaded)!": [
      "Wczytano zapisaną grę wraz z gałęziami i punktami zapisu!",
      "Игра восстановлена вместе с ветками и точками сохранения!",
      "Spielstand mit Zweigen und Speicherpunkten geladen!",
    ],
    "Puzzle imported and verified uniquely solvable!": [
      "Zaimportowano łamigłówkę — ma jednoznaczne rozwiązanie!",
      "Головоломка импортирована — найдено единственное решение!",
      "Rätsel importiert und eindeutig lösbar!",
    ],
    "Custom puzzle created!": [
      "Utworzono własną łamigłówkę!",
      "Головоломка создана!",
      "Eigenes Rätsel erstellt!",
    ],
    "Published active puzzle to Public catalog": [
      "Dodano bieżącą łamigłówkę do katalogu publicznego",
      "Текущая головоломка добавлена в общий каталог",
      "Aktuelles Rätsel im öffentlichen Katalog geteilt",
    ],
    "Request failed ({status})": [
      "Żądanie nie powiodło się ({status})",
      "Ошибка запроса ({status})",
      "Anfrage fehlgeschlagen ({status})",
    ],
    "Open a workspace before continuing.": [
      "Nie udało się wczytać danych sesji.",
      "Не удалось загрузить данные сессии.",
      "Sitzungsdaten konnten nicht geladen werden.",
    ],
    "Browser storage is unavailable. Progress was not saved.": [
      "Pamięć przeglądarki jest niedostępna. Postęp nie został zapisany.",
      "Хранилище браузера недоступно. Прогресс не сохранён.",
      "Browserspeicher nicht verfügbar. Fortschritt nicht gespeichert.",
    ],
    "Close other AquaGrid tabs and reload to unlock browser storage.": [
      "Zamknij inne karty AquaGrid i odśwież stronę.",
      "Закройте другие вкладки AquaGrid и обновите страницу.",
      "Schließe andere AquaGrid-Tabs und lade die Seite neu.",
    ],
    "Could not read progress from browser storage.": [
      "Nie udało się odczytać postępu z pamięci przeglądarki.",
      "Не удалось прочитать прогресс из хранилища браузера.",
      "Fortschritt konnte nicht aus dem Browserspeicher gelesen werden.",
    ],
    "Progress changed in another tab. Reload before continuing.": [
      "Postęp zmienił się w innej karcie. Odśwież stronę.",
      "Прогресс изменился в другой вкладке. Обновите страницу.",
      "Fortschritt wurde in einem anderen Tab geändert. Bitte neu laden.",
    ],
    "Could not save progress in this browser. Check available storage and try again.": [
      "Nie udało się zapisać postępu. Sprawdź wolne miejsce i spróbuj ponownie.",
      "Не удалось сохранить прогресс. Проверьте место и попробуйте снова.",
      "Fortschritt konnte nicht gespeichert werden. Speicherplatz prüfen.",
    ],

    // Exact backend messages
    "Blank board": ["Pusta plansza", "Пустое поле", "Leeres Feld"],
    "Reset board": ["Wyczyszczono planszę", "Поле очищено", "Spielfeld geleert"],
    "Auto-solve (from blank)": ["Rozwiązano od zera", "Авторешение с нуля", "Automatisch gelöst (leer)"],
    "Auto-solve (from current)": ["Rozwiązano od bieżącego stanu", "Авторешение с текущего", "Automatisch gelöst"],
    "No changes to merge.": ["Nie ma zmian do scalenia.", "Нет изменений для слияния.", "Keine Änderungen zum Übernehmen."],
    "The branch has no recorded common base with main.": [
      "Brak wspólnego punktu bazowego z main.",
      "У ветки нет общей базовой точки с main.",
      "Kein gemeinsamer Ausgangspunkt mit main.",
    ],
    "Merge conflict: the same tank has different links.": [
      "Konflikt: ten sam zbiornik ma różne połączenia.",
      "Конфликт: у одного резервуара разные связи.",
      "Konflikt: Derselbe Tank hat unterschiedliche Verbindungen.",
    ],
    "Merge conflict: two tanks link to the same house.": [
      "Konflikt: dwa zbiorniki łączą się z tym samym domkiem.",
      "Конфликт: два резервуара связаны с одним домиком.",
      "Konflikt: Zwei Tanks sind mit demselben Haus verbunden.",
    ],
    "Merge conflict: a link crosses a blocked house side.": [
      "Konflikt: połączenie przechodzi przez zablokowaną stronę domku.",
      "Конфликт: связь проходит через заблокированную сторону домика.",
      "Konflikt: Eine Verbindung führt über eine gesperrte Hausseite.",
    ],
    "Blocked side is not between a house and its neighbor": [
      "Zablokowana strona nie leży między domkiem a sąsiednim polem",
      "Заблокированная сторона не находится между домиком и соседней клеткой",
      "Gesperrte Seite liegt nicht zwischen einem Haus und seinem Nachbarfeld",
    ],
    "Merge conflict: a link no longer has a tank.": [
      "Konflikt: połączenie nie ma już zbiornika.",
      "Конфликт: у связи больше нет резервуара.",
      "Konflikt: Zu einer Verbindung fehlt der Tank.",
    ],
    "Placed tanks cannot form a valid 1-to-1 pairing with adjacent houses": [
      "Ustawione zbiorniki nie mogą utworzyć poprawnej pary 1-do-1 z domkami",
      "Расставленные резервуары не могут образовать пары 1-к-1 с соседними домиками",
      "Gesetzte Tanks lassen sich nicht 1:1 mit angrenzenden Häusern paaren",
    ],
    "Puzzle solved cleanly with zero errors!": [
      "Łamigłówka rozwiązana bezbłędnie!",
      "Головоломка решена без ошибок!",
      "Rätsel fehlerfrei gelöst!",
    ],
    "Current board is consistent and still solvable.": [
      "Bieżąca plansza jest spójna i ma rozwiązanie.",
      "Текущее поле корректно и ещё имеет решение.",
      "Das aktuelle Spielfeld ist stimmig und noch lösbar.",
    ],
    "Board is unsolvable from the current state.": [
      "Z obecnego stanu nie da się dokończyć łamigłówki.",
      "Из текущего состояния головоломка не решается.",
      "Von diesem Zustand aus gibt es keine Lösung.",
    ],
    "Board cannot be completed into any valid solution (puzzle has multiple solutions).": [
      "Obecny stan nie prowadzi do żadnego poprawnego rozwiązania.",
      "Текущее поле не ведёт ни к одному верному решению.",
      "Dieser Zustand führt zu keiner gültigen Lösung.",
    ],
    "This puzzle definition itself has no valid solution.": [
      "Sama definicja tej łamigłówki nie ma poprawnego rozwiązania.",
      "Сама головоломка не имеет корректного решения.",
      "Dieses Rätsel selbst hat keine gültige Lösung.",
    ],
    "Verification reached solver search limit.": [
      "Sprawdzanie przekroczyło limit kroków.",
      "Проверка достигла лимита поиска.",
      "Prüfung hat das Suchlimit erreicht.",
    ],
    "Puzzle is already solved!": [
      "Łamigłówka jest już rozwiązana!",
      "Головоломка уже решена!",
      "Das Rätsel ist bereits gelöst!",
    ],
    "Current board has a contradiction — undo or run Verify to spot mistakes.": [
      "Na planszy jest sprzeczność — cofnij ruch lub sprawdź planszę.",
      "На поле есть противоречие — отмените ход или проверьте поле.",
      "Widerspruch auf dem Feld — Zug rückgängig machen oder prüfen.",
    ],
    "All tanks are placed; check link connections.": [
      "Wszystkie zbiorniki są ustawione; sprawdź połączenia z domkami.",
      "Все резервуары расставлены; проверьте связи с домиками.",
      "Alle Tanks sind gesetzt; prüfe die Verbindungen.",
    ],
    "This puzzle has no valid solution.": [
      "Ta łamigłówka nie ma poprawnego rozwiązania.",
      "У этой головоломки нет решения.",
      "Dieses Rätsel hat keine gültige Lösung.",
    ],
    "Current board has a contradiction — undo mistakes or run Solve from Blank.": [
      "Na planszy jest sprzeczność — cofnij błędy.",
      "На поле есть противоречие — отмените ошибочные ходы.",
      "Widerspruch auf dem Feld — Fehler rückgängig machen.",
    ],
    "Solver reached search node limit.": [
      "Przekroczono limit wyszukiwania rozwiązania.",
      "Превышен лимит поиска решения.",
      "Suchlimit für die Lösung erreicht.",
    ],
    "Cannot delete the last remaining puzzle": [
      "Nie można usunąć ostatniej łamigłówki",
      "Нельзя удалить последнюю головоломку",
      "Das letzte verbleibende Rätsel kann nicht gelöscht werden",
    ],
    "Cannot delete built-in presets": [
      "Nie można usunąć wbudowanych łamigłówek",
      "Нельзя удалить встроенные головоломки",
      "Integrierte Vorlagen können nicht gelöscht werden",
    ],
    "Cannot delete the main branch": [
      "Nie można usunąć gałęzi main",
      "Нельзя удалить ветку main",
      "Der Zweig main kann nicht gelöscht werden",
    ],
    "Puzzle is solvable but has multiple solutions.": [
      "Łamigłówka ma więcej niż jedno rozwiązanie.",
      "У головоломки несколько решений.",
      "Das Rätsel hat mehrere Lösungen.",
    ],
    "Puzzle is solvable but has multiple valid solutions.": [
      "Łamigłówka ma więcej niż jedno rozwiązanie.",
      "У головоломки несколько решений.",
      "Das Rätsel hat mehrere Lösungen.",
    ],
    "Puzzle sums match, but solver found no valid solution.": [
      "Sumy się zgadzają, ale łamigłówka nie ma poprawnego rozwiązania.",
      "Суммы сходятся, но у головоломки нет верного решения.",
      "Summen stimmen, aber das Rätsel hat keine gültige Lösung.",
    ],
    "Warning: Puzzle clues/houses passed sum checks, but the solver found NO valid solution (check photo transcription for a misplaced house or digit).": [
      "Uwaga: sumy się zgadzają, ale łamigłówka nie ma rozwiązania (sprawdź, czy domek lub liczba ze zdjęcia nie są błędne).",
      "Внимание: суммы сходятся, но решения не найдено (проверьте расположение домиков и цифры).",
      "Warnung: Summen stimmen, aber es gibt keine gültige Lösung (prüfe Häuser und Zahlen).",
    ],
  };

  const markNames = {
    Tank: ["Zbiornik", "Резервуар", "Tank"],
    Excluded: ["X", "X", "X"],
    Note: ["Notatka", "Заметка", "Notiz"],
    Empty: ["Wyczyszczono", "Очищено", "Geleert"],
  };

  // Dynamic regex rules for parameterized backend strings.
  const dynamicPatterns = [
    [
      /^Tanks at \((\d+),(\d+)\) and \((\d+),(\d+)\) touch each other$/,
      (m) => [
        `Zbiorniki (${m[1]},${m[2]}) i (${m[3]},${m[4]}) stykają się`,
        `Резервуары (${m[1]},${m[2]}) и (${m[3]},${m[4]}) соприкасаются`,
        `Tanks bei (${m[1]},${m[2]}) und (${m[3]},${m[4]}) berühren sich`,
      ],
    ],
    [
      /^Row (\d+) has (\d+) tanks \(clue is (\d+)\)$/,
      (m) => [
        `Wiersz ${m[1]} ma ${m[2]} zbiorniki (cel: ${m[3]})`,
        `В строке ${m[1]}: ${m[2]} резерв. (нужно ${m[3]})`,
        `Zeile ${m[1]} hat ${m[2]} Tanks (Ziel: ${m[3]})`,
      ],
    ],
    [
      /^Row (\d+) can fit at most (\d+) tanks \(clue is (\d+)\)$/,
      (m) => [
        `W wierszu ${m[1]} zmieści się maks. ${m[2]} (cel: ${m[3]})`,
        `В строке ${m[1]} поместится не больше ${m[2]} (нужно ${m[3]})`,
        `In Zeile ${m[1]} passen höchstens ${m[2]} (Ziel: ${m[3]})`,
      ],
    ],
    [
      /^Column (\d+) has (\d+) tanks \(clue is (\d+)\)$/,
      (m) => [
        `Kolumna ${m[1]} ma ${m[2]} zbiorniki (cel: ${m[3]})`,
        `В столбце ${m[1]}: ${m[2]} резерв. (нужно ${m[3]})`,
        `Spalte ${m[1]} hat ${m[2]} Tanks (Ziel: ${m[3]})`,
      ],
    ],
    [
      /^Column (\d+) can fit at most (\d+) tanks \(clue is (\d+)\)$/,
      (m) => [
        `W kolumnie ${m[1]} zmieści się maks. ${m[2]} (cel: ${m[3]})`,
        `В столбце ${m[1]} поместится не больше ${m[2]} (нужно ${m[3]})`,
        `In Spalte ${m[1]} passen höchstens ${m[2]} (Ziel: ${m[3]})`,
      ],
    ],
    [
      /^Invalid link between \((\d+),(\d+)\) and \((\d+),(\d+)\)$/,
      (m) => [
        `Nieprawidłowe połączenie (${m[1]},${m[2]}) z (${m[3]},${m[4]})`,
        `Неверная связь (${m[1]},${m[2]}) и (${m[3]},${m[4]})`,
        `Ungültige Verbindung (${m[1]},${m[2]}) mit (${m[3]},${m[4]})`,
      ],
    ],
    [
      /^House at \((\d+),(\d+)\) is linked to (\d+) tanks$/,
      (m) => [
        `Domek (${m[1]},${m[2]}) ma ${m[3]} połączenia`,
        `Домик (${m[1]},${m[2]}) связан с ${m[3]} резерв.`,
        `Haus (${m[1]},${m[2]}) ist mit ${m[3]} Tanks verbunden`,
      ],
    ],
    [
      /^Tank at \((\d+),(\d+)\) has no adjacent house$/,
      (m) => [
        `Zbiornik (${m[1]},${m[2]}) nie ma sąsiedniego domku`,
        `У резервуара (${m[1]},${m[2]}) нет соседнего домика`,
        `Tank (${m[1]},${m[2]}) hat kein angrenzendes Haus`,
      ],
    ],
    [
      /^Tank at \((\d+),(\d+)\) faces only blocked house sides$/,
      (m) => [
        `Zbiornik (${m[1]},${m[2]}) styka się tylko z zablokowanymi stronami domków`,
        `Резервуар (${m[1]},${m[2]}) примыкает только к заблокированным сторонам домиков`,
        `Tank (${m[1]},${m[2]}) grenzt nur an gesperrte Hausseiten`,
      ],
    ],
    [
      /^Board is unsolvable from here: (\d+) wrong tank\(s\), (\d+) wrong X mark\(s\), (\d+) wrong link\(s\), (\d+) wrong blocked side\(s\)\.$/,
      (m) => [
        `Błąd na planszy: błędnych zbiorników: ${m[1]}, błędnych X: ${m[2]}, błędnych połączeń: ${m[3]}, błędnie zablokowanych stron: ${m[4]}.`,
        `Ошибка на поле: неверных резервуаров: ${m[1]}, неверных X: ${m[2]}, неверных связей: ${m[3]}, неверно заблокированных сторон: ${m[4]}.`,
        `Nicht lösbar: ${m[1]} falsche Tanks, ${m[2]} falsche X, ${m[3]} falsche Verbindungen, ${m[4]} falsch gesperrte Seiten.`,
      ],
    ],
    [
      /^(Block|Unblock) side \((\d+),(\d+)\) -> \((\d+),(\d+)\)$/,
      (m) => {
        const blocked = m[1] === "Block";
        return [
          `${blocked ? "Zablokowano" : "Odblokowano"} stronę (${m[2]},${m[3]}) → (${m[4]},${m[5]})`,
          `${blocked ? "Сторона заблокирована" : "Блокировка снята"} (${m[2]},${m[3]}) → (${m[4]},${m[5]})`,
          `Seite ${blocked ? "gesperrt" : "freigegeben"} (${m[2]},${m[3]}) → (${m[4]},${m[5]})`,
        ];
      },
    ],
    [
      /^House at \((\d+),(\d+)\) has no available cell for a tank$/,
      (m) => [
        `Domek (${m[1]},${m[2]}) nie ma wolnego miejsca na zbiornik`,
        `У домика (${m[1]},${m[2]}) нет свободной клетки для резервуара`,
        `Haus (${m[1]},${m[2]}) hat kein freies Feld für einen Tank`,
      ],
    ],
    [
      /^Board is unsolvable from here: (\d+) wrong tank\(s\), (\d+) wrong X mark\(s\), (\d+) wrong link\(s\)\.$/,
      (m) => [
        `Błąd na planszy: błędnych zbiorników: ${m[1]}, błędnych X: ${m[2]}, błędnych połączeń: ${m[3]}.`,
        `Ошибка на поле: неверных резервуаров: ${m[1]}, неверных X: ${m[2]}, неверных связей: ${m[3]}.`,
        `Nicht lösbar: ${m[1]} falsche Tanks, ${m[2]} falsche X, ${m[3]} falsche Verbindungen.`,
      ],
    ],
    [
      /^Place a tank at \((\d+),(\d+)\) connected to house \((\d+),(\d+)\)\.$/,
      (m) => [
        `Ustaw zbiornik na (${m[1]},${m[2]}) i połącz z domkiem (${m[3]},${m[4]}).`,
        `Поставьте резервуар на (${m[1]},${m[2]}) и свяжите с домиком (${m[3]},${m[4]}).`,
        `Setze einen Tank auf (${m[1]},${m[2]}) für Haus (${m[3]},${m[4]}).`,
      ],
    ],
    [
      /^Solved uniquely in (\d+) node\(s\)\.$/,
      (m) => [
        `Rozwiązano jednoznacznie (${m[1]} kroków szukania).`,
        `Найдено единственное решение (${m[1]} узлов).`,
        `Eindeutig gelöst (${m[1]} Suchschritte).`,
      ],
    ],
    [
      /^Solved \((\d+)\+ solutions exist, (\d+) node\(s\)\)\.$/,
      (m) => [
        `Rozwiązano (istnieje ${m[1]}+ rozwiązań, ${m[2]} kroków).`,
        `Решено (существует ${m[1]}+ решений, ${m[2]} узлов).`,
        `Gelöst (${m[1]}+ Lösungen, ${m[2]} Schritte).`,
      ],
    ],
    [
      /^Merge conflict at row (\d+), column (\d+)\. Both branches marked this cell differently\.$/,
      (m) => [
        `Obie gałęzie inaczej zmieniły pole w wierszu ${m[1]}, kolumnie ${m[2]}. Niczego nie scalono.`,
        `Ветки по-разному изменили клетку в строке ${m[1]}, столбце ${m[2]}. Слияние не выполнено.`,
        `Beide Zweige haben Zeile ${m[1]}, Spalte ${m[2]} unterschiedlich geändert. Nichts übernommen.`,
      ],
    ],
    // History steps
    [
      /^(Tank|Excluded|Note|Empty) at \((\d+),(\d+)\)$/,
      (m, idx) => {
        const label = markNames[m[1]]?.[idx] ?? m[1];
        return [
          `${label} (${m[2]},${m[3]})`,
          `${label} (${m[2]},${m[3]})`,
          `${label} (${m[2]},${m[3]})`,
        ];
      },
    ],
    [
      /^Paint (\d+) cell\(s\) as (Tank|Excluded|Note|Empty)$/,
      (m, idx) => {
        const label = markNames[m[2]]?.[idx] ?? m[2];
        return [
          `${label} × ${m[1]}`,
          `${label} × ${m[1]}`,
          `${label} × ${m[1]}`,
        ];
      },
    ],
    [
      /^Link \((\d+),(\d+)\) -> \((\d+),(\d+)\)$/,
      (m) => [
        `Połączono (${m[1]},${m[2]}) → (${m[3]},${m[4]})`,
        `Связано (${m[1]},${m[2]}) → (${m[3]},${m[4]})`,
        `Verbunden (${m[1]},${m[2]}) → (${m[3]},${m[4]})`,
      ],
    ],
    [
      /^Unlink \((\d+),(\d+)\)$/,
      (m) => [
        `Rozłączono (${m[1]},${m[2]})`,
        `Связь убрана (${m[1]},${m[2]})`,
        `Getrennt (${m[1]},${m[2]})`,
      ],
    ],
    [
      /^Toggle row (\d+) mark$/,
      (m) => [
        `Przekreślono wiersz ${m[1]}`,
        `Метка строки ${m[1]}`,
        `Zeile ${m[1]} markiert`,
      ],
    ],
    [
      /^Toggle col (\d+) mark$/,
      (m) => [
        `Przekreślono kolumnę ${m[1]}`,
        `Метка столбца ${m[1]}`,
        `Spalte ${m[1]} markiert`,
      ],
    ],
    [
      /^Lazy auto-X \((\d+) cells\)$/,
      (m) => [
        `Lazy Mode (${m[1]} pól)`,
        `Lazy Mode (${m[1]} кл.)`,
        `Lazy Mode (${m[1]} Felder)`,
      ],
    ],
    [
      /^From checkpoint '(.+)'$/,
      (m) => [
        `Z punktu „${m[1]}”`,
        `Из точки «${m[1]}»`,
        `Von Punkt „${m[1]}“`,
      ],
    ],
    [
      /^Restore checkpoint '(.+)'$/,
      (m) => [
        `Przywrócono „${m[1]}”`,
        `Восстановлено «${m[1]}»`,
        `Punkt „${m[1]}“ geladen`,
      ],
    ],
    [
      /^Branched from (.+) @ step (\d+)$/,
      (m) => [
        `Gałąź od ${m[1]} (#${m[2]})`,
        `От ${m[1]} (#${m[2]})`,
        `Von ${m[1]} (#${m[2]})`,
      ],
    ],
    [
      /^Merged '(.+)' into main$/,
      (m) => [
        `Scalono „${m[1]}” z main`,
        `Слияние «${m[1]}» в main`,
        `„${m[1]}“ in main übernommen`,
      ],
    ],
  ];

  const languageIndexes = { pl: 0, ru: 1, de: 2 };
  let language = "en";

  function translateDynamic(text) {
    const idx = languageIndexes[language];
    if (idx === undefined) return text;
    for (const [pattern, format] of dynamicPatterns) {
      const match = pattern.exec(text);
      if (match) return format(match, idx)[idx] ?? text;
    }
    return text;
  }

  function t(english, values) {
    let message = Object.hasOwn(messages, english)
      ? (messages[english][languageIndexes[language]] ?? english)
      : translateDynamic(english);
    if (!values) return message;
    return message.replace(/\{(\w+)\}/g, (token, key) => (
      Object.hasOwn(values, key) ? String(values[key]) : token
    ));
  }

  const staticCopy = [];

  function remember(read, write) {
    const source = read();
    const english = source.trim();
    if (!Object.hasOwn(messages, english)) return;

    let last = source;
    staticCopy.push(() => {
      if (read() !== last) return;
      const translated = source.replace(english, () => t(english));
      if (translated !== last) write(translated);
      last = translated;
    });
  }

  // Snapshot static HTML copy once before app.js renders dynamic parts.
  const root = document.documentElement;
  const excluded = 'svg, script, style, pre, code, option, [translate="no"]';
  const excludedText = `${excluded}, textarea`;
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    if (node.parentElement.closest(excludedText)) continue;
    remember(() => (node.isConnected ? node.data : null), (value) => { node.data = value; });
  }

  for (const element of root.querySelectorAll("[aria-label], [title], [placeholder]")) {
    if (element.closest(excluded)) continue;
    for (const attribute of ["aria-label", "title", "placeholder"]) {
      if (element.hasAttribute(attribute)) {
        remember(() => element.getAttribute(attribute), (value) => element.setAttribute(attribute, value));
      }
    }
  }

  function apply(nextLanguage) {
    const base = typeof nextLanguage === "string" ? nextLanguage.toLowerCase().split("-")[0] : "";
    language = Object.hasOwn(languageIndexes, base) ? base : "en";
    root.lang = language;
    for (const update of staticCopy) update();
  }

  window.aquaI18n = { t, apply };
})();
