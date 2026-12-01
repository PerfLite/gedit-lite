<div align="center">

<img src="assets/banner.svg" alt="gedit-lite" width="100%">

<p>
  <a href="#english">🇬🇧 English</a> ·
  <a href="#русский">🇷🇺 Русский</a>
</p>

<p>
  <img src="https://img.shields.io/github/v/release/PerfLite/gedit-lite?style=flat-square" alt="release">
  <img src="https://img.shields.io/github/license/PerfLite/gedit-lite?style=flat-square" alt="license">
  <img src="https://img.shields.io/github/languages/top/PerfLite/gedit-lite?style=flat-square" alt="language">
  <img src="https://img.shields.io/github/stars/PerfLite/gedit-lite?style=flat-square" alt="stars">
  <img src="https://img.shields.io/github/downloads/PerfLite/gedit-lite/total?style=flat-square" alt="downloads">
</p>

<p>
  <a href="https://github.com/PerfLite/gedit-lite/releases/latest"><b>⬇️ Download / Скачать</b></a> ·
  <a href="https://github.com/PerfLite/gedit-lite/releases">📦 All releases / Все релизы</a>
</p>

</div>

## ⬇️ Download / Скачать

| File / Файл | Description / Описание | Link / Ссылка |
|---|---|---|
| `gedit-lite.exe` | Windows x64 build · Сборка для Windows x64 | [Download](https://github.com/PerfLite/gedit-lite/releases/latest/download/gedit-lite.exe) |

> Older versions and changelogs: [Releases](https://github.com/PerfLite/gedit-lite/releases) ·
> Старые версии и список изменений: [Релизы](https://github.com/PerfLite/gedit-lite/releases)

---

## English

Lightweight text and Markdown editor built with Rust and GPUI Kit.

### Features

- Multiple tabs with new/open/save/save-as and unsaved changes prompt on close.
- Folder explorer, recent files list, in-editor search, and Tree-sitter syntax highlighting.
- Markdown editing, resizable split view, and live Markdown preview.
- Dark and light themes, configurable font size, line numbers, word wrap, welcome screen, and Zen mode (`F11`).
- UI language switching between English and Russian in settings.
- Persistent settings and recent files in `%LOCALAPPDATA%/gedit-lite/settings.json`, plus window state saving.
- Crash recovery for unsaved tabs via alternating `recovery-0.json` and `recovery-1.json` snapshots.
- Single-instance handling on Windows (opening a file passes it to the running instance).

### Install

Download the latest `gedit-lite.exe` from [Releases](https://github.com/PerfLite/gedit-lite/releases/latest) or clone the source repository:

```
https://github.com/PerfLite/gedit-lite
```

### Build

Requires up-to-date stable Rust and Visual Studio Build Tools with C++ components on Windows:

```powershell
cargo build --release
cargo run -- path/to/file.rs
```

### License

MIT — see [LICENSE](LICENSE).

<p align="right"><a href="#english">↑ Back to top</a> · <a href="#русский">Русский ↓</a></p>

---

## Русский

Лёгкий текстовый и Markdown-редактор на Rust и GPUI Kit.

### Возможности

- Несколько вкладок, создание, открытие, сохранение и «Сохранить как» с проверкой несохранённых изменений при закрытии.
- Проводник папки, список недавних файлов, поиск в редакторе и подсветка синтаксиса через Tree-sitter.
- Редактирование Markdown, разделённый вид с изменяемой шириной и просмотр Markdown.
- Тёмная и светлая темы, настройка размера шрифта, номера строк, перенос длинных строк, приветственный экран и Zen-режим (`F11`).
- Переключение языка интерфейса между русским и английским в настройках.
- Сохранение настроек, недавних файлов в `%LOCALAPPDATA%/gedit-lite/settings.json` и состояния окна при закрытии.
- Автоматическое резервное сохранение несохранённых вкладок в `recovery-0.json` и `recovery-1.json` для восстановления после сбоя.
- На Windows второй запуск передаёт открываемый файл уже работающему экземпляру.

### Установка

Скачайте `gedit-lite.exe` со страницы [релизов](https://github.com/PerfLite/gedit-lite/releases/latest) или клонируйте репозиторий:

```
https://github.com/PerfLite/gedit-lite
```

### Сборка

Нужны актуальный stable Rust и Visual Studio Build Tools с компонентами C++ на Windows:

```powershell
cargo build --release
cargo run -- path/to/file.rs
```

### Лицензия

MIT — см. [LICENSE](LICENSE).

<p align="right"><a href="#русский">↑ Наверх</a> · <a href="#english">English ↑</a></p>
