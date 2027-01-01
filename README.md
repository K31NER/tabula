<p align="center">
  <img src="assets/icono.png" width="112" alt="Tabula logo">
</p>

<h1 align="center">Tabula</h1>

<p align="center">Native table viewer for Windows: open a CSV instantly, without Excel.</p>

<p align="center"><b>English</b> · <a href="README.es.md">Español</a></p>

<p align="center">
  <a href="https://github.com/K31NER/tabula/releases/latest"><img src="https://img.shields.io/github/v/release/K31NER/tabula?style=flat&label=release" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue?style=flat" alt="MIT license"></a>
  <a href="#install"><img src="https://img.shields.io/badge/platform-Windows-0078D4?style=flat" alt="Platform: Windows"></a>
  <a href="https://www.rust-lang.org"><img src="https://img.shields.io/badge/made%20with-Rust-B7410E?style=flat&logo=rust&logoColor=white" alt="Made with Rust"></a>
</p>

A **CSV** viewer for Windows, made for people who open tables just to look at them. Double-click a `.csv`, or run
`tabula ventas.csv` in the terminal, and the table is on screen in a fraction of a second. It is 100% native, written in
Rust and drawn without a browser: a small window that uses a few MB and grows, with a double-click on the title bar, just
enough to fit the data.

The interface is in Spanish only for now. This page gives the Spanish names in parentheses where they help.

![Tabula, Minimal view](capturas/minimal-oscuro.png)

| Dense | Analyst |
|---|---|
| ![Dense view](capturas/densa-claro.png) | ![Analyst view](capturas/analista-oscuro.png) |

## Features

- **Three views**, switched on the fly with **Ctrl + 1 / 2 / 3** or the selector in the title bar:
  - **Minimal**: for a quick look.
  - **Dense** (Densa): for development, with a monospaced font, full grid, column letters, data types, a cell bar and a
    filter you type as an expression.
  - **Analyst** (Analista): a histogram and key figures in every header, filters as chips and a statistics side panel.

  Each view keeps its own settings.
- **Opens what you throw at it, fast**: it detects the delimiter (`,` `;` tab `|`), the encoding (UTF-8, UTF-16, ANSI)
  and whether there is a header row. If it gets one wrong, fix it with a click in the status bar.
- **Huge files**: whatever fits in your memory limit is loaded whole. Anything larger is read **in chunks**, and the table
  is visible while it is being indexed. The recommended limit depends on your RAM (RAM ÷ 80, capped at RAM ÷ 12) and you
  can change it in Settings (Ajustes). Browse with **continuous scroll** or with **pages**.
- **Sort, filter and search**:
  - Click a header to sort (natural order, empty cells last).
  - Filter by column: contains, a range for numbers and dates, or a list of values with checkboxes.
  - Search the whole table.
  - Typed filter: `monto > 100000 and ciudad = "Cali"`. It accepts `and`, `or`, `not`, `contains` and `empty`, or their
    Spanish forms `y`, `o`, `no`, `contiene` and `vacío`. As you type it suggests the file's columns, operators and
    connectors (Tab or Enter to accept).
- **Statistics**: detected type, empty cells, unique values, minimum, maximum, mean, median, standard deviation,
  distribution and most frequent values. The sum and average of the selection appear in the status bar.
- **Copy as**: TSV (pastes straight into Excel), Markdown, JSON or SQL `INSERT`.
- **Editing behind a lock**: everything opens read-only. Unlock it with the padlock (or **Ctrl + E**) to edit cells;
  changes save themselves after 0.7 s. Tabula writes a temporary file that then replaces the original, so the file is
  never left half-written. **Only the cells you touched change**: the delimiter, quotes, encoding and line endings stay as
  they were.
- **Add rows** to a CSV or TSV with **Ctrl + N** or the **+** button: the right panel shows a form with one field per
  column, according to its type.
  - Numbers are checked as you type.
  - Dates start with today's (and the time, if the column has it), in the column's own format, with a month and year
    calendar.
  - Yes/no columns are a switch (Delete leaves them empty), and text columns with few distinct values suggest them.

  When you confirm, the row is written **at the end of the file** in the file's own format, without rewriting it. That
  also holds for files of several GB: only the added part is read. The new row is highlighted for a moment, and you can
  undo the last one added.
- **SQLite databases** (`.db`, `.sqlite`, `.sqlite3`), view only: each table and view is a tab at the bottom, with the same
  filters, sorting, search, statistics and "copy as" as a CSV. Huge tables are not loaded whole (2 million rows open in
  0.2 s).
- **Excel and Parquet**, view only: open them from Tabula (Ctrl + O, or drag the file in). If an Excel file has several
  sheets, they appear as tabs.
- **Windows or tabs**: choose in Settings whether another table opens in a new window or in a tab, as in a browser. In tab
  mode, double-clicking a `.csv` or running `tabula file.csv` opens it in the window you already have.
- **Start screen** with a button to find a file and the list of recent tables.
- Follows the Windows light or dark theme and offers 8 accent colors. If another program changes the file, the table
  updates when you come back to the window.

![Adding a row with the form and the calendar](capturas/agregar.png)

| Settings (Ctrl + ,) | Shortcuts (F1) |
|---|---|
| ![Settings](capturas/ajustes.png) | ![Shortcuts](capturas/atajos.png) |

## Install

1. Download `Tabula-0.2.1-x64.exe` (or the current version) from the
   [latest release](https://github.com/K31NER/tabula/releases/latest).
2. Double-click it. Tabula opens right away, without installing anything: press **Ctrl + O** or drag a table into the
   window. The program is not signed, so Windows SmartScreen may show a warning; choose **More info → Run anyway** if you
   trust it. `SHA256SUMS.txt`, in the same release, lets you check the download.
3. To open `.csv` files with a double-click and use the `tabula` command, install it from PowerShell:

```powershell
& "$env:USERPROFILE\Downloads\Tabula-0.2.1-x64.exe" --instalar
```

Change the path or version if yours are different. `--instalar` does this:

- Copies Tabula to `%LOCALAPPDATA%\Programs\Tabula`. It does not ask for administrator rights.
- Registers Tabula to open `.csv` and `.tsv`.
- Adds Tabula to your user `PATH`, so `tabula file.csv` works in any new terminal.
- Adds a Start menu shortcut.
- Opens the Windows page where you pick Tabula as the **default app**. Windows does not let a program make itself the
  default, so choose Tabula for `.csv` there.

After that you can delete the downloaded file. To update, download the new version and run the same command again.

### Uninstall

```powershell
& "$env:LOCALAPPDATA\Programs\Tabula\Tabula.exe" --desinstalar
```

This removes the file associations, the `PATH` entry and the Start menu shortcut. The program itself stays in
`%LOCALAPPDATA%\Programs\Tabula`, and your settings in `%APPDATA%\Tabula`; delete both folders if you no longer want them.

### Build from source

You need [Rust](https://rustup.rs) with the MSVC toolchain and the Visual Studio C++ build tools.

```powershell
git clone https://github.com/K31NER/tabula.git
cd tabula
cargo build --release
.\target\release\tabula.exe --instalar
```

Run the tests with `cargo test`.

## Usage

```powershell
tabula ventas.csv          # relative or absolute path
tabula                     # opens the last table
```

If there is no last table, `tabula` shows the start screen.

Settings are stored in `%APPDATA%\Tabula\ajustes.json`. If a save fails, a copy of your edits is kept in
`%APPDATA%\Tabula\recuperadas`.

## Shortcuts

| Shortcut | What it does |
|---|---|
| **File** | |
| Ctrl + O | Open a table |
| Ctrl + W | Close the tab (closing the last one returns to the start screen) |
| Ctrl + Tab / Ctrl + Shift + Tab | Next / previous tab |
| F5 | Read the file again |
| Ctrl + S | Save now (large files are saved this way, when you lock the table or when you exit) |
| **Navigate** | |
| Arrow keys | Move between cells |
| Page Up / Page Down | One screen up or down |
| Home / End | First or last column |
| Ctrl + Home / End | First or last cell |
| Ctrl + G | Go to a row (or `row, column`) |
| Alt + ← / → | Previous or next page (when using pages) |
| **Select** | |
| Shift + arrow keys, Shift + click | Extend the selection |
| Ctrl + A | Select all |
| Ctrl + Space / Shift + Space | Whole column / whole row |
| Ctrl + C | Copy (TSV, to paste into Excel) |
| Ctrl + Shift + C, right-click | Copy as Markdown, JSON or SQL |
| **Data** | |
| Click a header | Sort: ascending, descending, unsorted |
| Ctrl + F | Search the table |
| F3 / Shift + F3 | Next or previous match |
| Ctrl + Shift + F | Filter the current column |
| Ctrl + Shift + L | Clear all filters |
| Tab / ↑ ↓ (in the typed filter) | Accept or choose a suggestion |
| Ctrl + I | Statistics panel |
| **Edit** | |
| Ctrl + E | Unlock or lock editing |
| Enter, F2, double-click | Edit the cell |
| Delete | Clear the selected cells |
| Ctrl + Z / Ctrl + Y | Undo / redo |
| Esc | Cancel the edit |
| Ctrl + N | Add rows (form in the right panel) |
| Tab / Enter | Next field in the form (Enter on the last one confirms) |
| Ctrl + Enter | Confirm the new row |
| **Window** | |
| Double-click the title bar | Fit the window to the data (again for the previous size) |
| Ctrl + 1 / 2 / 3 | Minimal, Dense, Analyst view |
| Ctrl + wheel, Ctrl + + / − / 0 | Text size |
| Ctrl + , | Settings |
| F1 | List of shortcuts |

## License

[MIT](LICENSE). The libraries it includes keep their own licenses.
