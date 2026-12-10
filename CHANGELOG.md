# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-10

### Added
- Initial public release of `agy-statusline`.
- Shortened working directory display with `~` home substitution and 3-segment truncation.
- Git branch and dirty indicator with `vcs` payload support and `.git` / `git status` fallback (1s timeout).
- Model family and reasoning effort formatting with TrueColor palette.
- 10-cell half-step context usage bar with TrueColor gradient.
- Grouped `5h` / `7d` quota indicator with threshold-based colors.
- Active subagent counter (`⌬ N`) and terminal-width right alignment.
