(() => {
  "use strict";

  // English source text → Polish, Russian, German.
  const messages = {
    // App bar and board
    "AquaGrid — Architekt Puzzle Studio": ["AquaGrid — studio łamigłówek Architekt", "AquaGrid — студия головоломок «Архитект»", "AquaGrid — Architekt-Rätselstudio"],
    "Language": ["Język", "Язык", "Sprache"],
    "Library": ["Biblioteka", "Библиотека", "Bibliothek"],
    "Generate": ["Generuj", "Создать", "Generieren"],
    "New puzzle": ["Nowa łamigłówka", "Новая головоломка", "Neues Rätsel"],
    "Light theme": ["Jasny motyw", "Светлая тема", "Helles Design"],
    "Dark theme": ["Ciemny motyw", "Тёмная тема", "Dunkles Design"],
    "Loading puzzle…": ["Wczytywanie łamigłówki…", "Загрузка головоломки…", "Rätsel wird geladen…"],
    "Tanks placed": ["Ustawione zbiorniki", "Установлено резервуаров", "Gesetzte Tanks"],
    "Puzzle options": ["Opcje łamigłówki", "Параметры головоломки", "Rätseloptionen"],
    "Import or export JSON": ["Import lub eksport JSON", "Импорт или экспорт JSON", "JSON importieren oder exportieren"],
    "Download progress": ["Pobierz zapis postępu", "Скачать сохранение", "Spielstand herunterladen"],
    "Reset board": ["Wyczyść planszę", "Очистить поле", "Spielfeld zurücksetzen"],
    "Delete puzzle": ["Usuń łamigłówkę", "Удалить головоломку", "Rätsel löschen"],
    "Puzzle board": ["Plansza łamigłówki", "Игровое поле", "Spielfeld"],
    "Board tools": ["Narzędzia planszy", "Инструменты игрового поля", "Werkzeuge fürs Spielfeld"],
    "Tank": ["Zbiornik", "Резервуар", "Tank"],
    "Mark X": ["Oznacz X", "Отметить X", "X markieren"],
    "Note": ["Notatka", "Заметка", "Notiz"],
    "Link": ["Połącz", "Связать", "Verbinden"],
    "Erase": ["Wymaż", "Стереть", "Radieren"],
    "Place or remove a tank (T or 1)": ["Ustaw lub usuń zbiornik (T lub 1)", "Поставить или убрать резервуар (T или 1)", "Tank setzen oder entfernen (T oder 1)"],
    "Mark cells as excluded (X or 2)": ["Oznacz wykluczone pola (X lub 2)", "Отметить исключённые клетки (X или 2)", "Felder ausschließen (X oder 2)"],
    "Mark a possible tank location (N or 3)": ["Zaznacz możliwe miejsce na zbiornik (N lub 3)", "Отметить возможное место для резервуара (N или 3)", "Möglichen Standort für einen Tank markieren (N oder 3)"],
    "Connect a house and tank (L or 4)": ["Połącz domek ze zbiornikiem (L lub 4)", "Связать домик с резервуаром (L или 4)", "Haus mit einem Tank verbinden (L oder 4)"],
    "Erase marks (E or 5)": ["Wymaż oznaczenia (E lub 5)", "Стереть отметки (E или 5)", "Markierungen entfernen (E oder 5)"],
    "Undo and redo": ["Cofanie i ponawianie", "Отмена и повтор", "Rückgängig machen und wiederholen"],
    "Undo": ["Cofnij", "Отменить", "Rückgängig"],
    "Redo": ["Ponów", "Повторить", "Wiederholen"],
    "Undo (Ctrl+Z)": ["Cofnij (Ctrl+Z)", "Отменить (Ctrl+Z)", "Rückgängig (Strg+Z)"],
    "Redo (Ctrl+Y)": ["Ponów (Ctrl+Y)", "Повторить (Ctrl+Y)", "Wiederholen (Strg+Y)"],
    "Puzzle cells and clues": ["Pola i wskazówki łamigłówki", "Клетки и числа головоломки", "Rätselfelder und Zahlenhinweise"],
    "Select a cell to place or remove a tank.": ["Wybierz pole, aby ustawić lub usunąć zbiornik.", "Выберите клетку, чтобы поставить или убрать резервуар.", "Wähle ein Feld, um einen Tank zu setzen oder zu entfernen."],
    "Mark cells that cannot hold a tank.": ["Zaznacz pola, na których nie może być zbiornika.", "Отметьте клетки, в которых нельзя поставить резервуар.", "Markiere Felder, auf denen kein Tank stehen kann."],
    "Mark cells that might hold a tank.": ["Zaznacz pola, na których może być zbiornik.", "Отметьте клетки, в которых может стоять резервуар.", "Markiere mögliche Standorte für Tanks."],
    "Select a house, then select an adjacent cell.": ["Wybierz domek, a potem sąsiednie pole.", "Выберите домик, а затем соседнюю клетку.", "Wähle ein Haus und dann ein angrenzendes Feld."],
    "Select cells to clear their marks.": ["Wybierz pola, aby usunąć ich oznaczenia.", "Выберите клетки, чтобы стереть отметки.", "Wähle Felder aus, um ihre Markierungen zu entfernen."],
    "Select an adjacent cell to finish the link, or press Escape to cancel.": ["Wybierz sąsiednie pole, aby połączyć, lub naciśnij Escape, aby anulować.", "Выберите соседнюю клетку, чтобы завершить связь, или нажмите Esc для отмены.", "Wähle ein angrenzendes Feld zum Verbinden oder drücke Esc zum Abbrechen."],
    "Row": ["Wiersz", "Строка", "Zeile"],
    "Column": ["Kolumna", "Столбец", "Spalte"],
    "House": ["Domek", "Домик", "Haus"],
    "Empty": ["Puste pole", "Пустая клетка", "Leeres Feld"],
    "Linked": ["Połączono", "Связано", "Verbunden"],
    "Conflict": ["Konflikt", "Нарушение правил", "Konflikt"],
    "Select to cross off": ["Wybierz, aby przekreślić", "Нажмите, чтобы зачеркнуть", "Zum Durchstreichen auswählen"],

    // How to play
    "How to play?": ["Jak grać?", "Как играть?", "Wie geht das?"],
    "How to play Architekt": ["Jak grać w Architekta", "Как играть в «Архитект»", "So spielst du Architekt"],
    "Rules": ["Zasady", "Правила", "Regeln"],
    "Controls": ["Sterowanie", "Управление", "Steuerung"],
    "Give every house exactly one tank in a cell directly above, below, left, or right of it. Link each tank to its house. Tanks cannot touch, even diagonally.": [
      "Przypisz każdemu domkowi dokładnie jeden zbiornik na polu bezpośrednio nad nim, pod nim, po lewej lub po prawej. Połącz każdy zbiornik z jego domkiem. Zbiorniki nie mogą się stykać, nawet po przekątnej.",
      "У каждого домика должен быть ровно один резервуар в соседней клетке сверху, снизу, слева или справа. Свяжите каждый резервуар с его домиком. Резервуары не должны соприкасаться даже по диагонали.",
      "Setze für jedes Haus genau einen Tank auf ein Feld direkt darüber, darunter, links oder rechts davon. Verbinde jeden Tank mit seinem Haus. Tanks dürfen sich nicht berühren, auch nicht diagonal.",
    ],
    "The clues tell you how many tanks belong in each row or column. Select a clue to cross it off.": [
      "Liczby przy planszy wskazują, ile zbiorników ma być w każdym wierszu i każdej kolumnie. Wybierz liczbę, aby ją przekreślić.",
      "Числа у поля показывают, сколько резервуаров должно быть в каждой строке и каждом столбце. Выберите число, чтобы зачеркнуть его.",
      "Die Zahlen am Rand zeigen, wie viele Tanks in jede Zeile und Spalte gehören. Wähle eine Zahl aus, um sie durchzustreichen.",
    ],
    "Select a tool, then click or tap a cell. On a mouse, right-click to mark X or drag to mark several cells.": [
      "Wybierz narzędzie, a potem kliknij lub dotknij pola. Kliknij prawym przyciskiem myszy, aby oznaczyć pole znakiem X, lub przeciągnij, aby oznaczyć kilka pól naraz.",
      "Выберите инструмент, затем нажмите на клетку. Щёлкните правой кнопкой мыши, чтобы поставить X, или проведите мышью, чтобы отметить несколько клеток.",
      "Wähle ein Werkzeug und klicke oder tippe dann auf ein Feld. Setze mit einem Rechtsklick ein X oder markiere mehrere Felder durch Ziehen mit der Maus.",
    ],
    "With the Link tool, select a house and then an adjacent cell, or drag from the house. An empty cell gets a tank automatically.": [
      "Narzędziem „Połącz” wybierz domek, a potem sąsiednie pole, lub przeciągnij od domku do tego pola. Na pustym polu zbiornik pojawi się automatycznie.",
      "Инструментом «Связать» выберите домик, а затем соседнюю клетку или проведите от домика к этой клетке. В пустой клетке автоматически появится резервуар.",
      "Wähle mit „Verbinden“ ein Haus und dann ein angrenzendes Feld oder ziehe vom Haus zum Feld. Auf einem leeren Feld wird automatisch ein Tank gesetzt.",
    ],
    "Use arrow keys to move around the board and Enter or Space to use a tool. Press 1–5 to choose a tool, Ctrl+Z to undo, and Ctrl+Y to redo (use ⌘ on Mac).": [
      "Poruszaj się po planszy strzałkami. Naciśnij Enter lub spację, aby użyć narzędzia. Naciśnij 1–5, aby wybrać narzędzie, Ctrl+Z, aby cofnąć ruch, lub Ctrl+Y, aby go ponowić (na Macu użyj ⌘ zamiast Ctrl).",
      "Передвигайтесь по полю клавишами со стрелками. Нажмите Enter или пробел, чтобы применить инструмент. Клавиши 1–5 выбирают инструмент, Ctrl+Z отменяет ход, а Ctrl+Y повторяет его (на Mac используйте ⌘ вместо Ctrl).",
      "Bewege dich mit den Pfeiltasten über das Spielfeld und wende das Werkzeug mit der Eingabe- oder Leertaste an. Mit 1–5 wählst du ein Werkzeug, mit Strg+Z machst du einen Zug rückgängig und mit Strg+Y wiederholst du ihn (auf dem Mac mit ⌘ statt Strg).",
    ],

    // Solve and progress
    "Solving and progress": ["Rozwiązywanie i postęp", "Решение и ход игры", "Lösen und Fortschritt"],
    "Solve": ["Rozwiązywanie", "Решение", "Lösen"],
    "Check board": ["Sprawdź planszę", "Проверить поле", "Spielfeld prüfen"],
    "Place a hint": ["Wstaw podpowiedź", "Применить подсказку", "Hinweis anwenden"],
    "Place and link one tank": ["Ustaw i połącz jeden zbiornik", "Поставить один резервуар и связать его с домиком", "Einen Tank setzen und mit seinem Haus verbinden"],
    "Show conflicts": ["Pokaż konflikty", "Показывать конфликты", "Konflikte anzeigen"],
    "Flag rule violations as you play.": ["Wskazuj naruszenia zasad w trakcie gry.", "Отмечать нарушения правил во время игры.", "Regelverstöße schon beim Spielen markieren."],
    "Mark impossible cells": ["Wyklucz pola automatycznie", "Отмечать неподходящие клетки", "Unmögliche Felder markieren"],
    "Add X marks automatically.": ["Automatycznie oznaczaj pola znakiem X.", "Автоматически ставить отметки X.", "X-Markierungen automatisch setzen."],
    "Fill X marks now": ["Uzupełnij znaki X", "Расставить отметки X", "X-Markierungen setzen"],
    "Show solution": ["Pokaż rozwiązanie", "Показать решение", "Lösung anzeigen"],
    "Progress": ["Postęp", "Ход игры", "Fortschritt"],
    "Step 0": ["Krok 0", "Шаг 0", "Schritt 0"],
    "Save a position or try a different path in a separate branch.": ["Zapisz stan planszy lub wypróbuj inny sposób rozwiązania w osobnej gałęzi.", "Сохраните положение на поле или попробуйте другой ход в отдельной ветке.", "Speichere einen Zwischenstand oder probiere einen anderen Lösungsweg in einem eigenen Zweig aus."],
    "History & branches": ["Historia i gałęzie", "История и ветки", "Verlauf und Zweige"],
    "Checkpoint or branch name (optional)": ["Nazwa punktu zapisu lub gałęzi (opcjonalna)", "Название точки сохранения или ветки (необязательно)", "Name des Speicherpunkts oder Zweigs (optional)"],
    "Save checkpoint": ["Zapisz stan planszy", "Создать точку сохранения", "Speicherpunkt setzen"],
    "New branch": ["Nowa gałąź", "Новая ветка", "Neuer Zweig"],
    "Branches": ["Gałęzie", "Ветки", "Zweige"],
    "Checkpoints": ["Punkty zapisu", "Точки сохранения", "Speicherpunkte"],
    "Move history": ["Historia ruchów", "История ходов", "Zugverlauf"],

    // Import, export, and editor
    "Close": ["Zamknij", "Закрыть", "Schließen"],
    "Cancel": ["Anuluj", "Отмена", "Abbrechen"],
    "Import / Save JSON & LLM Prompt": ["Import i zapis JSON oraz polecenie dla LLM", "Импорт и сохранение JSON и запрос для LLM", "JSON importieren und speichern · LLM-Prompt"],
    "Transfer Game or Photo → JSON via LLM": ["Przenieś grę lub przekształć zdjęcie w JSON za pomocą LLM", "Перенос игры или преобразование фото в JSON с помощью LLM", "Spielstand übertragen oder Foto per LLM in JSON umwandeln"],
    "Download/copy your current progress (marks, links, branches, checkpoints) to move to another PC, or copy the LLM prompt for a puzzle photo.": [
      "Pobierz lub skopiuj swój postęp (oznaczenia, połączenia, gałęzie i punkty zapisu), aby przenieść go na inny komputer, lub skopiuj polecenie dla LLM dołączane do zdjęcia łamigłówki.",
      "Скачайте или скопируйте текущий прогресс (отметки, связи, ветки и точки сохранения), чтобы перенести его на другой компьютер, или скопируйте запрос для LLM для обработки фото головоломки.",
      "Lade deinen Spielstand herunter oder kopiere ihn (Markierungen, Verbindungen, Zweige und Speicherpunkte), um auf einem anderen Computer weiterzuspielen. Oder kopiere den LLM-Prompt für ein Rätselfoto.",
    ],
    "Download Save (.json)": ["Pobierz zapis (.json)", "Скачать сохранение (.json)", "Spielstand herunterladen (.json)"],
    "Copy Save JSON": ["Kopiuj zapis JSON", "Копировать сохранение в JSON", "Spielstand als JSON kopieren"],
    "Copy LLM Prompt": ["Kopiuj polecenie dla LLM", "Копировать запрос для LLM", "LLM-Prompt kopieren"],
    "Copy Blank JSON": ["Kopiuj pustą planszę w JSON", "Копировать пустое поле в JSON", "Leeres Rätsel als JSON kopieren"],
    "Preview LLM Prompt & JSON Contract": ["Podgląd polecenia dla LLM i formatu JSON", "Просмотр запроса для LLM и формата JSON", "Vorschau: LLM-Prompt und JSON-Format"],
    "Upload .json file": ["Wczytaj plik .json", "Загрузить файл .json", ".json-Datei hochladen"],
    "Paste either a Blank Puzzle JSON or a Saved Game JSON below:": ["Wklej poniżej JSON pustej planszy lub zapisanej gry:", "Вставьте ниже JSON пустого поля или сохранённой игры:", "Füge hier das JSON eines leeren Rätsels oder eines Spielstands ein:"],
    "Also publish to Shared Presets (so other people can start their own copy)": ["Opublikuj też wśród udostępnionych plansz, aby inni mogli grać na własnej kopii", "Также опубликовать для всех, чтобы другие могли начать игру на своей копии", "Auch als öffentliche Vorlage veröffentlichen, damit andere eine eigene Kopie spielen können"],
    "Import & Validate": ["Importuj i sprawdź", "Импортировать и проверить", "Importieren und prüfen"],
    "Create Puzzle (Editor)": ["Edytor łamigłówek", "Редактор головоломок", "Rätseleditor"],
    "Title": ["Tytuł", "Название", "Titel"],
    "Width": ["Szerokość", "Ширина", "Breite"],
    "Height": ["Wysokość", "Высота", "Höhe"],
    "Apply Size": ["Zastosuj rozmiar", "Применить размер", "Größe übernehmen"],
    "Sums: 0 / 0 · Houses: 0": ["Sumy: 0 / 0 · Domki: 0", "Суммы: 0 / 0 · Домики: 0", "Summen: 0 / 0 · Häuser: 0"],
    "Click grid cells to toggle houses, and enter column/row tank counts along the edges.": [
      "Klikaj pola, aby dodawać lub usuwać domki. Na krawędziach planszy wpisz liczby zbiorników w poszczególnych wierszach i kolumnach.",
      "Нажимайте на клетки, чтобы добавлять и удалять домики. Введите по краям поля число резервуаров для каждой строки и каждого столбца.",
      "Klicke auf Felder, um Häuser zu setzen oder zu entfernen. Gib am Rand die Anzahl der Tanks pro Zeile und Spalte ein.",
    ],
    "Also publish to Shared Presets": ["Opublikuj też wśród udostępnionych plansz", "Также опубликовать для всех", "Auch als öffentliche Vorlage veröffentlichen"],
    "Create Puzzle": ["Utwórz łamigłówkę", "Создать головоломку", "Rätsel erstellen"],

    // Random Puzzle Generator
    "Generate random puzzle": ["Wygeneruj losową łamigłówkę", "Случайная головоломка", "Zufälliges Rätsel erstellen"],
    "Difficulty": ["Poziom trudności", "Сложность", "Schwierigkeit"],
    "Easy": ["Łatwy", "Лёгкая", "Leicht"],
    "Medium": ["Średni", "Средняя", "Mittel"],
    "Hard": ["Trudny", "Сложная", "Schwer"],
    "Very hard": ["Bardzo trudny", "Очень сложная", "Sehr schwer"],
    "Direct logic only": ["Tylko prosta logika", "Только базовая логика", "Nur direkte Logik"],
    "Line packing & commitments": ["Pakowanie linii i układy domków", "Упаковка линий и привязки", "Linienpackung & Zuordnungen"],
    "Deep logical chains": ["Głębokie łańcuchy logiczne", "Глубокие логические цепочки", "Tiefe Logikketten"],
    "Expert 1-step forcing": ["Eksperckie wymuszenia bez zgadywania", "Сложные выводы без угадывания", "Experten-Logik ohne Raten"],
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

    // Library and workspaces
    "Puzzle library": ["Biblioteka łamigłówek", "Библиотека головоломок", "Rätselbibliothek"],
    "Library sections": ["Sekcje biblioteki", "Разделы библиотеки", "Bibliotheksbereiche"],
    "My puzzles": ["Moje łamigłówki", "Мои головоломки", "Meine Rätsel"],
    "Public catalog": ["Katalog publiczny", "Публичный каталог", "Öffentlicher Katalog"],
    "Find a puzzle": ["Znajdź łamigłówkę", "Найти головоломку", "Rätsel suchen"],
    "Add a puzzle to play your own copy. Only blank puzzles are shared.": ["Dodaj łamigłówkę, by grać na własnej kopii. Udostępniane są tylko puste plansze.", "Добавьте головоломку, чтобы играть на своей копии. В каталоге только чистые поля.", "Füge ein Rätsel hinzu und spiele deine eigene Kopie. Geteilt werden nur leere Rätsel."],
    "Add & play": ["Dodaj i graj", "Добавить и играть", "Hinzufügen und spielen"],
    "No puzzles match your search.": ["Nie znaleziono pasujących łamigłówek.", "По запросу ничего не найдено.", "Keine passenden Rätsel gefunden."],
    "Workspace name": ["Nazwa obszaru roboczego", "Имя рабочего пространства", "Name des Arbeitsbereichs"],
    "Puzzle or saved game JSON": ["JSON planszy lub zapisu gry", "JSON головоломки или сохранения", "Rätsel oder Spielstand als JSON"],
    "Your puzzles": ["Twoje łamigłówki", "Ваши головоломки", "Deine Rätsel"],
    "Shared presets": ["Udostępnione plansze", "Общие шаблоны", "Öffentliche Vorlagen"],
    "Starting a preset creates/opens your own independent copy without affecting anyone else.": ["Gdy otwierasz udostępnioną planszę, grasz na własnej kopii. Twoje ruchy nie wpływają na grę innych osób.", "При запуске шаблона открывается ваша личная копия. Ваши ходы не влияют на игру других пользователей.", "Wenn du eine Vorlage öffnest, spielst du deine eigene Kopie. Deine Züge wirken sich nicht auf andere aus."],
    "Share Current Puzzle": ["Udostępnij bieżącą łamigłówkę", "Поделиться текущей головоломкой", "Aktuelles Rätsel teilen"],
    "Workspaces": ["Obszary robocze", "Рабочие пространства", "Arbeitsbereiche"],
    "Progress is saved in this browser. Download a JSON backup to keep it or move it to another device.": ["Postęp jest zapisywany w tej przeglądarce. Pobierz kopię zapasową JSON, aby ją zachować lub przenieść na inne urządzenie.", "Прогресс сохраняется в этом браузере. Скачайте резервную копию JSON, чтобы сохранить её или перенести игру на другое устройство.", "Dein Fortschritt wird in diesem Browser gespeichert. Lade eine JSON-Sicherung herunter, um ihn zu sichern oder auf ein anderes Gerät zu übertragen."],
    "Workspace name (e.g. default, alex)…": ["Nazwa obszaru roboczego (np. default, alex)…", "Имя рабочего пространства (например, default, alex)…", "Name des Arbeitsbereichs (z. B. default, alex)…"],
    "Switch": ["Przełącz", "Переключиться", "Wechseln"],
    "New Private": ["Nowy prywatny obszar", "Новое личное пространство", "Neuer privater Bereich"],

    // App-generated UI; server diagnostics and user data are not message keys.
    "Play": ["Graj", "Играть", "Spielen"],
    "New copy": ["Nowa kopia", "Новая копия", "Neue Kopie"],
    "Download puzzle": ["Pobierz łamigłówkę", "Скачать головоломку", "Rätsel herunterladen"],
    "Delete": ["Usuń", "Удалить", "Löschen"],
    "Built-in": ["Wbudowana", "Встроенная", "Integriert"],
    "Shared": ["Udostępniona", "Общая", "Öffentlich"],
    "Imported": ["Zaimportowana", "Импортированная", "Importiert"],
    "Custom": ["Własna", "Пользовательская", "Eigene"],
    "Source": ["Źródło", "Источник", "Quelle"],
    "Source: {source}": ["Źródło: {source}", "Источник: {source}", "Quelle: {source}"],
    "Solved": ["Rozwiązana", "Решена", "Gelöst"],
    "In progress": ["W trakcie", "В процессе", "In Arbeit"],
    "Open": ["Otwórz", "Открыть", "Öffnen"],
    "Resume": ["Wznów", "Продолжить", "Fortsetzen"],
    "Current workspace": ["Bieżący obszar roboczy", "Текущее рабочее пространство", "Aktueller Arbeitsbereich"],
    "Workspace: {name}": ["Obszar roboczy: {name}", "Рабочее пространство: {name}", "Arbeitsbereich: {name}"],
    "Started fresh copy in your workspace": ["Utworzono nową kopię w Twoim obszarze roboczym", "В вашем рабочем пространстве создана новая копия", "Neue Kopie in deinem Arbeitsbereich erstellt"],
    "Opened puzzle in your workspace": ["Otwarto łamigłówkę w Twoim obszarze roboczym", "Головоломка открыта в вашем рабочем пространстве", "Rätsel in deinem Arbeitsbereich geöffnet"],
    "Invalid workspace ID": ["Nieprawidłowy identyfikator obszaru roboczego", "Недопустимый идентификатор рабочего пространства", "Ungültige Kennung für den Arbeitsbereich"],
    "Switched to workspace {name}": ["Przełączono na obszar roboczy „{name}”", "Вы перешли в рабочее пространство «{name}»", "Zum Arbeitsbereich „{name}“ gewechselt"],
    "Open a workspace before continuing.": ["Otwórz obszar roboczy, aby kontynuować.", "Откройте рабочее пространство, чтобы продолжить.", "Öffne zuerst einen Arbeitsbereich."],
    "Browser storage is unavailable. Progress was not saved.": ["Pamięć przeglądarki jest niedostępna. Postęp nie został zapisany.", "Хранилище браузера недоступно. Прогресс не сохранён.", "Browserspeicher nicht verfügbar. Der Fortschritt wurde nicht gespeichert."],
    "Close other AquaGrid tabs and reload to unlock browser storage.": ["Zamknij inne karty AquaGrid i odśwież stronę.", "Закройте другие вкладки AquaGrid и обновите страницу.", "Schließe andere AquaGrid-Tabs und lade die Seite neu."],
    "Could not read progress from browser storage.": ["Nie udało się odczytać postępu z pamięci przeglądarki.", "Не удалось прочитать прогресс из хранилища браузера.", "Der Fortschritt konnte nicht aus dem Browserspeicher gelesen werden."],
    "Progress changed in another tab. Reload before continuing.": ["Postęp zmienił się w innej karcie. Odśwież stronę przed kontynuowaniem.", "Прогресс изменился в другой вкладке. Обновите страницу.", "Der Fortschritt wurde in einem anderen Tab geändert. Lade die Seite neu."],
    "Could not save progress in this browser. Check available storage and try again.": ["Nie udało się zapisać postępu. Sprawdź wolne miejsce i spróbuj ponownie.", "Не удалось сохранить прогресс. Проверьте свободное место и попробуйте снова.", "Der Fortschritt konnte nicht gespeichert werden. Prüfe den freien Speicherplatz und versuche es erneut."],
    "Request failed ({status})": ["Żądanie nie powiodło się ({status})", "Не удалось выполнить запрос ({status})", "Anfrage fehlgeschlagen ({status})"],
    "Houses: {count}": ["Domki: {count}", "Домики: {count}", "Häuser: {count}"],
    "Tanks: {count}": ["Zbiorniki: {count}", "Резервуары: {count}", "Tanks: {count}"],
    "Conflicts: {count}": ["Konflikty: {count}", "Нарушения: {count}", "Konflikte: {count}"],
    "…and {count} more": ["…i jeszcze {count}", "…и ещё {count}", "… und {count} weitere"],
    "No puzzles yet.": ["Nie ma jeszcze łamigłówek.", "Головоломок пока нет.", "Noch keine Rätsel vorhanden."],
    "No shared presets yet.": ["Nie ma jeszcze udostępnionych plansz.", "Общих шаблонов пока нет.", "Noch keine öffentlichen Vorlagen vorhanden."],
    "No checkpoints yet. Save one before trying a guess.": ["Nie ma jeszcze punktów zapisu. Zapisz stan planszy, zanim zaryzykujesz ruch.", "Точек сохранения пока нет. Создайте одну, прежде чем пробовать ход наугад.", "Noch keine Speicherpunkte. Setze einen, bevor du einen Zug auf Verdacht machst."],
    "No moves yet.": ["Nie wykonano jeszcze żadnych ruchów.", "Ходов пока нет.", "Noch keine Züge gemacht."],
    "Branch": ["Gałąź", "Ветка", "Zweig"],
    "Branch: {name}": ["Gałąź: {name}", "Ветка: {name}", "Zweig: {name}"],
    "Step": ["Krok", "Шаг", "Schritt"],
    "Step {current} / {total}": ["Krok {current} / {total}", "Шаг {current} / {total}", "Schritt {current} / {total}"],
    "Active worktree": ["Aktywna gałąź", "Активная ветка", "Aktiver Zweig"],
    "Active branch": ["Aktywna gałąź", "Активная ветка", "Aktiver Zweig"],
    "Merge into main": ["Scal z main", "Влить в main", "In main übernehmen"],
    "Merge {name} into main? The source branch will be kept.": ["Scalić {name} z main? Gałąź źródłowa zostanie zachowana.", "Влить «{name}» в main? Исходная ветка останется.", "{name} in main übernehmen? Der Quellzweig bleibt erhalten."],
    "Merged {name} into main.": ["Scalono {name} z main.", "Ветка «{name}» влита в main.", "{name} wurde in main übernommen."],
    "No changes to merge.": ["Nie ma zmian do scalenia.", "Нет изменений для слияния.", "Keine Änderungen zum Übernehmen."],
    "The branch has no recorded common base with main.": ["Brak zapisanego wspólnego stanu z main.", "У этой ветки нет сохранённой общей точки с main.", "Es gibt keinen gespeicherten gemeinsamen Ausgangspunkt mit main."],
    "Both branches changed row {row}, column {col} differently. Nothing was merged.": ["Obie gałęzie inaczej zmieniły pole w wierszu {row}, kolumnie {col}. Niczego nie scalono.", "Ветки по-разному изменили клетку в строке {row}, столбце {col}. Слияние не выполнено.", "Die Zweige haben Zeile {row}, Spalte {col} unterschiedlich geändert. Es wurde nichts übernommen."],
    "Merge conflict: the same tank has different links.": ["Konflikt: ten sam zbiornik ma różne połączenia.", "Конфликт: у одного резервуара разные связи.", "Konflikt: Derselbe Tank hat unterschiedliche Verbindungen."],
    "Merge conflict: two tanks link to the same house.": ["Konflikt: dwa zbiorniki łączą się z tym samym domkiem.", "Конфликт: два резервуара связаны с одним домиком.", "Konflikt: Zwei Tanks sind mit demselben Haus verbunden."],
    "Merge conflict: a link no longer has a tank.": ["Konflikt: połączenie nie ma już zbiornika.", "Конфликт: у связи больше нет резервуара.", "Konflikt: Zu einer Verbindung fehlt der Tank."],
    "Rollback": ["Przywróć", "Восстановить", "Wiederherstellen"],
    "Fork Worktree": ["Utwórz gałąź", "Создать ветку", "Zweig anlegen"],
    "Worktree deleted": ["Usunięto gałąź", "Ветка удалена", "Zweig gelöscht"],
    "Forked new worktree from checkpoint": ["Utworzono nową gałąź z punktu zapisu", "Создана новая ветка из точки сохранения", "Neuer Zweig vom Speicherpunkt aus angelegt"],
    "Rolled back to checkpoint": ["Przywrócono zapisany stan planszy", "Восстановлено состояние из точки сохранения", "Spielstand vom Speicherpunkt wiederhergestellt"],
    "Checkpoint saved": ["Zapisano stan planszy", "Точка сохранения создана", "Speicherpunkt gesetzt"],
    "Created and switched to new worktree": ["Utworzono nową gałąź i przełączono na nią", "Создана и открыта новая ветка", "Neuer Zweig angelegt und geöffnet"],
    "Puzzle deleted": ["Usunięto łamigłówkę", "Головоломка удалена", "Rätsel gelöscht"],
    "Delete this puzzle and its saved progress?": ["Usunąć tę łamigłówkę i zapisany postęp?", "Удалить эту головоломку и сохранённый прогресс?", "Dieses Rätsel und seinen Spielstand löschen?"],
    "Clear marks and links on this branch? You can undo this.": ["Usunąć oznaczenia i połączenia w tej gałęzi? Możesz to cofnąć.", "Удалить отметки и связи в этой ветке? Это действие можно отменить.", "Markierungen und Verbindungen in diesem Zweig entfernen? Du kannst das rückgängig machen."],
    "Fill in the full solution? This changes the current board.": ["Wstawić pełne rozwiązanie? Spowoduje to zmianę bieżącej planszy.", "Заполнить поле полным решением? Текущее поле изменится.", "Die vollständige Lösung eintragen? Dadurch ändert sich das aktuelle Spielfeld."],
    "Solved! Every house is paired 1-to-1 and all clues & spacing rules match.": ["Rozwiązano! Każdy domek ma swój zbiornik, a liczby na krawędziach i odstępy się zgadzają.", "Решено! У каждого домика свой резервуар. Все числа и правила размещения соблюдены.", "Gelöst! Jedes Haus hat seinen eigenen Tank und alle Zahlen und Abstände stimmen."],
    "Saved game to {filename}": ["Zapisano grę w pliku {filename}", "Игра сохранена в файле {filename}", "Spielstand in {filename} gespeichert"],
    "Saved game JSON copied": ["Skopiowano zapis gry w formacie JSON", "Сохранение в формате JSON скопировано", "Spielstand als JSON kopiert"],
    "LLM prompt copied to clipboard": ["Skopiowano polecenie dla LLM do schowka", "Запрос для LLM скопирован в буфер обмена", "LLM-Prompt in die Zwischenablage kopiert"],
    "Clipboard unavailable — copy from the preview box below": ["Schowek jest niedostępny — skopiuj treść z podglądu poniżej", "Буфер обмена недоступен — скопируйте текст из предпросмотра ниже", "Zwischenablage nicht verfügbar – kopiere den Text aus der Vorschau unten"],
    "Blank puzzle JSON copied": ["Skopiowano pustą planszę w formacie JSON", "Пустое поле в формате JSON скопировано", "Leeres Rätsel als JSON kopiert"],
    "Saved game restored (branches & checkpoints loaded)!": ["Wczytano zapisaną grę wraz z gałęziami i punktami zapisu!", "Игра восстановлена вместе с ветками и точками сохранения!", "Spielstand mit Zweigen und Speicherpunkten geladen!"],
    "Puzzle imported and verified uniquely solvable!": ["Zaimportowano łamigłówkę i potwierdzono, że ma tylko jedno rozwiązanie!", "Головоломка импортирована. Подтверждено, что решение единственное!", "Rätsel importiert und geprüft: Es gibt genau eine Lösung!"],
    "Custom puzzle created!": ["Utworzono własną łamigłówkę!", "Ваша головоломка создана!", "Eigenes Rätsel erstellt!"],
    "Published active puzzle to Shared Presets": ["Dodano bieżącą łamigłówkę do udostępnionych plansz", "Текущая головоломка опубликована в общих шаблонах", "Aktuelles Rätsel als öffentliche Vorlage veröffentlicht"],
    "Row sum: {rows} · Col sum: {cols} · Houses: {houses}": ["Suma wierszy: {rows} · Suma kolumn: {cols} · Domki: {houses}", "Сумма по строкам: {rows} · Сумма по столбцам: {cols} · Домики: {houses}", "Zeilensumme: {rows} · Spaltensumme: {cols} · Häuser: {houses}"],
  };

  const languageIndexes = { pl: 0, ru: 1, de: 2 };
  let language = "en";

  function t(english, values) {
    const message = Object.hasOwn(messages, english)
      ? (messages[english][languageIndexes[language]] ?? english)
      : english;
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
      // An app-controlled attribute or node may have changed since capture.
      if (read() !== last) return;
      const translated = source.replace(english, () => t(english));
      if (translated !== last) write(translated);
      last = translated;
    });
  }

  // Snapshot once before app.js renders; later data is never scanned for translations.
  const root = document.documentElement;
  const excluded = 'svg, script, style, pre, code, option, [translate="no"]';
  const excludedText = `${excluded}, textarea`;
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    if (node.parentElement.closest(excludedText)) continue;
    remember(() => node.isConnected ? node.data : null, (value) => { node.data = value; });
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
