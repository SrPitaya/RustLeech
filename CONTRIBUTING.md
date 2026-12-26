# Contributing

Thanks for helping improve RustLeech!

## Local Setup

1. Install [Rust](https://rustup.rs/) with the MSVC toolchain on Windows.
2. Run checks before opening a pull request:
   ```powershell
   cargo fmt --all -- --check
   cargo clippy --all-targets -- -D warnings -W dead_code -W unused_imports -W unused_variables
   cargo test --bin RustLeech
   ```
3. If you change UI layout or styling, regenerate visual snapshots and inspect them:
   ```powershell
   cargo run --example render_snapshot
   ```

## Guidelines

- Keep pull requests small and focused on one change.
- Keep code, comments, UI text, and documentation in English.
- Do not commit binaries from `target/` or `installer/output/`.
- Use `ui/theme.slint` for colors instead of hardcoding hex values in components.
