# agy-statusline

[English](README.md) | [Русский](README.ru.md)

[![CI](https://github.com/chebupelka332-pro/agy-statusline/actions/workflows/ci.yml/badge.svg)](https://github.com/chebupelka332-pro/agy-statusline/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/chebupelka332-pro/agy-statusline)](https://github.com/chebupelka332-pro/agy-statusline/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

Быстрый и лёгкий кастомный status line для Antigravity CLI (`agy`) на Rust.

```text
~/projects/app git:(main) ✗        ⌬ 2 · 4 Neon ◇ high · ⛶ ━━━╾────── 33% · 5h:98% 7d:95%
```

## Возможности

- **Слева:**
  - **Сокращённый путь:** заменяет `$HOME` / `%USERPROFILE%` на `~` и сокращает глубокие пути до `.../<3 последних сегмента>`.
  - **Ветка Git (`robbyrussell`-цвета):** показывает ветку и индикатор изменений `✗`. Использует `vcs` из JSON-входа или сам читает `.git/HEAD` (включая worktree) и запускает `git status --porcelain --untracked-files=no` с таймаутом 1 с.
- **Справа** (выровнено по правому краю с учётом `terminal_width` / `$COLUMNS`):
  - **Активные субагенты (`⌬ N`):** число запущенных субагентов/воркеров (скрыто, когда `0`).
  - **Модель и `effort`:** индивидуальные TrueColor-цвета для `Neon`, `Carbon`, `Hydrogen`, `Flash`, `Pro`, `Argon` и уровней `minimal`/`low`, `medium`, `high`, `xhigh`/`max`.
  - **Контекст-бар (`⛶ ━━━╾────── 33%`):** 10-ячеечный индикатор с полушагом (точность 5%) и 10-ступенчатым градиентом из палитры Antigravity.
  - **Остаток квот (`5h:98% 7d:95%`):** цветная индикация остатка (`>=50%` зелёный, `20–49%` жёлтый, `<20%` красный).
- **Не требует Nerd Font:** использует стандартные Unicode-символы и 24-bit TrueColor ANSI-коды.

## Установка

### Готовые бинарники (рекомендуется)

Скачайте последний архив для **Linux**, **Windows** или **macOS** со страницы [GitHub Releases](https://github.com/chebupelka332-pro/agy-statusline/releases/latest):

- **Linux (`x86_64`, статическая сборка musl):**
  ```bash
  mkdir -p ~/.gemini/antigravity-cli
  tar -xzf agy-statusline-*-x86_64-unknown-linux-musl.tar.gz
  cp agy-statusline-*-x86_64-unknown-linux-musl/agy-statusline ~/.gemini/antigravity-cli/
  chmod +x ~/.gemini/antigravity-cli/agy-statusline
  ```
- **Windows (`x86_64`, PowerShell):**
  ```powershell
  Expand-Archive agy-statusline-*-x86_64-pc-windows-msvc.zip -DestinationPath .
  New-Item -ItemType Directory -Force -Path "$env:USERPROFILE\.gemini\antigravity-cli" | Out-Null
  Copy-Item agy-statusline-*-x86_64-pc-windows-msvc\agy-statusline.exe "$env:USERPROFILE\.gemini\antigravity-cli\"
  ```
- **macOS (`aarch64` / `x86_64`):** распакуйте `.tar.gz` и скопируйте `agy-statusline` в `~/.gemini/antigravity-cli/`.

### Через Cargo

```bash
cargo install --git https://github.com/chebupelka332-pro/agy-statusline
```

### Сборка из исходников

Требуется установленный Rust (`rustup` / `cargo`):

```bash
git clone https://github.com/chebupelka332-pro/agy-statusline.git
cd agy-statusline
cargo build --release
```

Готовый бинарник появится в `target/release/agy-statusline`.

При желании скопируйте его в `~/.gemini/antigravity-cli/`:

```bash
mkdir -p ~/.gemini/antigravity-cli
cp target/release/agy-statusline ~/.gemini/antigravity-cli/agy-statusline
chmod +x ~/.gemini/antigravity-cli/agy-statusline
```

## Настройка в Antigravity CLI

Добавьте `statusLine` в `~/.gemini/antigravity-cli/settings.json` (на Windows: `%USERPROFILE%\.gemini\antigravity-cli\settings.json`):

```json
{
  "statusLine": {
    "type": "command",
    "command": "~/.gemini/antigravity-cli/agy-statusline",
    "enabled": true
  }
}
```

На Windows укажите в `"command"` путь `C:/Users/<имя>/.gemini/antigravity-cli/agy-statusline.exe` (или просто `agy-statusline.exe`, если папка есть в `PATH`). Если устанавливали через `cargo install` и `~/.cargo/bin` есть в `PATH`, можно указать `"command": "agy-statusline"`.

## Быстрая проверка вручную

```bash
printf '%s\n' '{"cwd":"/tmp/demo","vcs":{"branch":"main","dirty":true},"model":{"display_name":"Gemini 4 Neon (High)","effort":"high"},"context_window":{"used_percentage":33},"quota":{"gemini-5h":{"remaining_fraction":0.98},"gemini-weekly":{"remaining_fraction":0.95}},"subagents":[{"status":"running"},{"status":"running"}],"terminal_width":100}' \
  | ./target/release/agy-statusline
```

## Разработка

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## Лицензия

Распространяется под лицензией [MIT](LICENSE).
