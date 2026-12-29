---
description: Code conventions for Rust idioms, naming, and comments in Sky Shield.
---

# Rust, naming, and comments

## Rust

- Prefer small focused functions and `match` over chained conditionals for enum dispatch.
- Idioms already in use: `let ... else`, `if let` chains, `Option::is_some_and`, `saturating_*`, `abs_diff`, `is_multiple_of`.
- Localization helpers return owned `String`: `t!("key").to_string()`, `t!("key", name = value).to_string()`.
- Errors are non-fatal by default: `let _ = ...`, `.ok().and_then(...).unwrap_or_default()`. `expect("...")` only for true invariants, with a short lowercase message.
- Persisted JSON uses the shared writer, which serializes to a per-process temporary file and renames it into place; this applies to settings, mission statistics, and achievements.
- Derive order follows the file being edited; usual set `Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize`, plus `Default` where needed.
- Serde: persisted ids never change. Add `#[serde(rename = "...")]` when the Rust name moves (see `ThemePref`).
- `use` groups are per file: `std` separate where the file already does it; GUI files take crate state/types first, then external crates, then `super::*` in submodules.

## Naming

- `UpperCamelCase` types and variants, `snake_case` functions/locals/fields, `SCREAMING_SNAKE_CASE` constants.
- Frontend structs: `SkyShieldApp` (desktop) and `MobileSkyShield` (mobile); each holds an `AppState`.
- Render helpers called from the parent module are `pub(super)`; the rest stay private.
- Domain words: secret, guess, attempts, mission, target, phase, outcome, feedback, hint.

## Comments

- Sparse and short. Explain intent, constraints, or tradeoffs the code cannot show; never narrate what the line does.
- They commonly mark: layout metric coupling (ring size, title-bar height), platform workarounds, persistence stability, animation timing.
- `///` only on public API where behaviour or a side effect matters (`AppState::load`, `GuiPalette::for_theme`). Not on obvious getters.
- Never delete or shorten an existing comment unless the code it describes is gone.
