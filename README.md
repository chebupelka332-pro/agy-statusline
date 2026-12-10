# agy-statusline

[English](README.md) | [Русский](README.ru.md)

[![CI](https://github.com/chebupelka332-pro/agy-statusline/actions/workflows/ci.yml/badge.svg)](https://github.com/chebupelka332-pro/agy-statusline/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/chebupelka332-pro/agy-statusline)](https://github.com/chebupelka332-pro/agy-statusline/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

Fast, lightweight Rust status line for [Antigravity CLI (`agy`)](https://antigravity.google).

```text
~/projects/app git:(main) ✗        ⌬ 2 · 4 Neon ◇ high · ⛶ ━━━╾────── 33% · 5h:98% 7d:95%
```

## Features

- **Left section**
  - **Shortened path:** collapses `$HOME` / `%USERPROFILE%` to `~` and trims deep paths to `.../<last 3 segments>`.
  - **Git status (`robbyrussell` palette):** displays branch and dirty indicator (`✗`). Uses `vcs` from the CLI payload when present, or falls back to reading `.git/HEAD` (including worktrees) and running `git status --porcelain --untracked-files=no` with a 1-second timeout.
- **Right section** (right-aligned using `terminal_width` or `$COLUMNS`, gracefully collapsing when narrow)
  - **Active subagents (`⌬ N`):** counts running subagents/workers (hidden when `0`).
  - **Model & effort:** individual TrueColor accents for `Neon`, `Carbon`, `Hydrogen`, `Flash`, `Pro`, and `Argon`, plus effort levels (`minimal`/`low`, `medium`, `high`, `xhigh`/`max`).
  - **Context window bar (`⛶ ━━━╾────── 33%`):** 10-cell progress bar with half-step (5%) precision and a 10-stop TrueColor gradient sampled from the Antigravity palette.
  - **Quota summary (`5h:98% 7d:95%`):** color-coded remaining quota (`>=50%` green, `20-49%` yellow, `<20%` red).
- **Zero Nerd Font dependency:** uses standard Unicode glyphs and 24-bit TrueColor ANSI escape sequences.

## Installation

### Pre-built binaries (Recommended)

Download the latest archive for **Linux**, **Windows**, or **macOS** from [GitHub Releases](https://github.com/chebupelka332-pro/agy-statusline/releases/latest):

- **Linux (`x86_64`, static musl):**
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
- **macOS (`aarch64` / `x86_64`):** extract the `.tar.gz` archive and copy `agy-statusline` to `~/.gemini/antigravity-cli/`.

### Via Cargo

```bash
cargo install --git https://github.com/chebupelka332-pro/agy-statusline
```

### Build from source

Requires Rust (`rustup` / `cargo`):

```bash
git clone https://github.com/chebupelka332-pro/agy-statusline.git
cd agy-statusline
cargo build --release
```

The compiled binary will be at `target/release/agy-statusline` (`target\release\agy-statusline.exe` on Windows).

Optionally copy it into `~/.gemini/antigravity-cli/`:

```bash
mkdir -p ~/.gemini/antigravity-cli
cp target/release/agy-statusline ~/.gemini/antigravity-cli/agy-statusline
chmod +x ~/.gemini/antigravity-cli/agy-statusline
```

## Antigravity CLI Configuration

Add `statusLine` to `~/.gemini/antigravity-cli/settings.json` (on Windows: `%USERPROFILE%\.gemini\antigravity-cli\settings.json`):

```json
{
  "statusLine": {
    "type": "command",
    "command": "~/.gemini/antigravity-cli/agy-statusline",
    "enabled": true
  }
}
```

On Windows, point `"command"` to `C:/Users/<you>/.gemini/antigravity-cli/agy-statusline.exe` (or `agy-statusline.exe` if it is on your `PATH`). If you installed via `cargo install` and `~/.cargo/bin` is on your `PATH`, you can set `"command": "agy-statusline"`.

## Quick Manual Test

Pipe a sample JSON payload into the binary:

```bash
printf '%s\n' '{"cwd":"/tmp/demo","vcs":{"branch":"main","dirty":true},"model":{"display_name":"Gemini 4 Neon (High)","effort":"high"},"context_window":{"used_percentage":33},"quota":{"gemini-5h":{"remaining_fraction":0.98},"gemini-weekly":{"remaining_fraction":0.95}},"subagents":[{"status":"running"},{"status":"running"}],"terminal_width":100}' \
  | ./target/release/agy-statusline
```

## Input Payload

`agy-statusline` reads a single JSON object from `stdin` and prints one formatted line to `stdout`:

| Field | Description |
| --- | --- |
| `workspace.current_dir` / `cwd` | Working directory path (`workspace.current_dir` takes precedence) |
| `vcs` | Optional `{ "type", "branch", "dirty" }` object; falls back to local Git inspection |
| `model` | `{ "id", "display_name", "effort" }` |
| `context_window.used_percentage` | Context usage percentage (`0`–`100`) |
| `quota` | Map of quota buckets with `remaining_fraction`, `reset_in_seconds`, `disabled` |
| `subagents` | List of `{ "status" }` entries; counts entries with `status == "running"` |
| `terminal_width` | Target width in columns (falls back to `$COLUMNS`) |

## Development

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## Contributing

Contributions are welcome! See [CONTRIBUTING.md](CONTRIBUTING.md) for guidelines.

## License

Licensed under the [MIT License](LICENSE).
