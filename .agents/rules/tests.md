---
description: Unit test placement, naming, isolation, and invariant rules for Sky Shield.
---

# Tests

- Keep short unit test modules inline at the bottom of the file. Move longer suites to the module’s `tests.rs` and declare them with `#[cfg(test)] mod tests;`.
- Names are full `snake_case` sentences: `worst_guess_does_not_count_twice`, `every_theme_is_readable`.
- Test behaviour through the public API. Use `unreachable!()` for impossible enum branches in tests.
- Temp paths: `std::env::temp_dir().join(format!("skyshield-game-<what>-{}", std::process::id()))`, cleaned up with `let _ = std::fs::remove_dir_all(...)`.
- Never call `AppState::load` in a test: it reads and writes the real user directories. Build state with explicit paths.
- Theme tests assert contrast >= 4.5; localization tests assert key parity across locales.
