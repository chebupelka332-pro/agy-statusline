# Contributing

Thanks for your interest in contributing to `agy-statusline`!

## Getting Started

1. Fork the repository and clone your fork.
2. Create a feature or fix branch from `main`.
3. Make your changes and add unit tests where applicable.

## Checks Before Opening a Pull Request

Please make sure all checks pass locally:

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## Opening a Pull Request

- Keep PRs focused and concise.
- Describe what changed and why.
- Include sample status line output if your change affects rendering.
