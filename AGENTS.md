# AGENTS.md

Sky Shield (`NicomUA/neboshchyt`) is a radar-themed number-guessing game: desktop GPUI Kit by default, Ratatui/crossterm via `--cli`, and touch UI on Android/iOS.

## Working rules

- If stuck, ask the user; don't guess. Use `rg` when available.
- Follow `.agents/rules/*.md` for naming, error handling, UI, localization, and test conventions. Use the skill tool for matching `.agents/skills/<name>/SKILL.md` files.
- Parallelize independent research, test/build investigations, and isolated work. Keep write scopes/worktrees separate; never share the index. One agent owns staging and commits; coordinate before resetting, amending, or committing another agent's work.
- Use existing patterns, avoid unnecessary dependencies, and comment only intent, constraints, or tradeoffs. Run `cargo fmt` (2 spaces) and keep Clippy clean. Use behavioral `snake_case` test names; keep short suites inline at the bottom, longer ones in `<module>/tests.rs` (crate root: `src/tests.rs`).

## Workspace

One `Cargo.lock`; `[workspace.package]` owns version and Rust edition (`2024`). Crates under `crates/`:

| Crate                  | Boundary                                                                                                                                                       |
| ---------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `skyshield-core`       | `game`, `app`, `settings`, `audio`; no GUI/terminal UI deps. Rules live in `game.rs`; platform-agnostic `AppState` in `app.rs`. Frontends render and delegate. |
| `skyshield-locales`    | `Lang`, `apply`, `t!`, and `locales/*.yml`. Compiles YAML once; `t!` consumers call `rust_i18n::i18n!("", backend = skyshield_locales::shared_backend())`.     |
| `skyshield-components` | Shared GPUI `gui_theme`, `mission_assets`, `volume`.                                                                                                           |
| `skyshield-cli`        | Ratatui/crossterm; depends only on core and locales for workspace code.                                                                                        |
| `skyshield-desktop`    | Thin `skyshield-game` binary (`main.rs`, `gui/`); desktop window and `--cli`.                                                                                  |
| `skyshield-mobile`     | Android/iOS entry points, `mobile_gui/`, `haptics`, `safe_area`; no symlinks. Hosts: `android/`, `ios/`.                                                       |

## Gameplay and UI contracts

- Code defines current behavior; the approved НЕБОЩИТ handoff, not old Sonar, defines visual acceptance. For desktop/mobile UI changes or reviews, follow [UI_STYLE_GUIDE.md](.agents/UI_STYLE_GUIDE.md) for all eight states, read `docs/design/DESIGN_HANDOFF.md`, inspect `docs/design/final/*.png`, and use `assets/neboshchyt/theme/layout_tokens.json`. CLI has its own presentation.
- Always reuse shared UI components from `crates/skyshield-components` (`controls/`, `screens/`, etc.) instead of styling ad-hoc replacements in screens/frontends. If a needed component or variant is missing there, stop and ask the user before inventing a local one.
- Preserve tested presets in `crates/skyshield-core/src/game/mission.rs` unless asked to rebalance (range / targets / shared attempts / seconds): Easy `1–10 / 1 / unlimited / untimed`; Medium `1–50 / 3 / 24 / 180`; Hard `1–100 / 5 / 15 / 120`; Extreme `1–250 / 10 / 30 / 120`. Custom capacity: 48.
- GUI choices always include the secret and sample the original range: Easy 10, Medium/Hard/Extreme 20, Custom 10 or 20 if the range spans at least 50. Wrong guesses reshuffle without shrinking the count. Repeated wrong guesses cost an extra attempt on Hard/Extreme; history resets per target. Active-range indicators don't filter choices. Non-Training GUI missions allow one hint per mission; ordinary Training hides hints, and the tutorial offers Scan only. CLI has no hint menu and accepts any number in range.
- Mission selection enters Playing immediately, with no intro screen, phase, or timer. Start the clock after the first rendered active frame; splash is cold-start only. Keep transitions nonblocking: fades 190 ms, panels 170 ms, Home ↔ Gameplay radar morph 600 ms.

## Localization and settings

- All in-app copy uses flat dotted `rust_i18n` keys living in `crates/skyshield-locales` (`locales/*.yml`); never hardcode user-facing copy elsewhere. Keep key sets identical across `en`, `uk`, `fr`, `es`, `pl`. `sys-locale` detects OS locale; unknown locales and `rust_i18n` fall back to `en`. Prefer `Label: N`; localize display only, keeping persisted keys canonical (`Level::stat_key()`, `"Custom"`).
- Store settings and `missions.json` in `~/.skyshield-game/` (respect `$XDG_DATA_HOME`); migrate `~/.guess-game/` once. Keep `missions.json` separate from old `stats.json`; don't import aggregates.
- `language: null` follows OS locale; `theme: null` uses Abyss / Arctic. Appearance defaults to Auto (OS), with Dark/Light overrides. Preserve settings capabilities across frontends and shared GUI design; audio must degrade gracefully.
- Launcher/package labels: **НЕБОЩИТ** in Ukrainian, **Sky Shield** otherwise. Don't use localized labels for executable names, bundle paths, or IDs.

## Platform and release constraints

- Move desktop/shared and mobile `gpui-kit` git pins together. Keep the non-mobile dead-code allowance in `crates/skyshield-mobile/src/lib.rs` so mobile UI builds on Linux.
- Android: JDK 17, minSdk 26, compile/target 36, NDK 27.3.13750724, `arm64-v8a` only, `RUST_FONTCONFIG_DLOPEN=on`. Gradle wrapper 9.6.0 requests JDK 25 for its daemon; CI installs JDK 17. API 33+ requires a second back swipe within 2 s to exit. Release APKs are debug-signed; no repo/CI keystore, so don't claim update-safe releases.
- iOS: macOS + Xcode 15+; XcodeGen project/scheme/product is `SkyShield` (`SkyShield.app`). Enable `os-logging` only on real Apple builds.
- Preserve `ua.com.nicom.skyshield` for mobile app/bundle IDs, Android namespace, and Linux/macOS desktop IDs. Don't change IDs or native release metadata without an explicit request. In-app version is the platform crate's `CARGO_PKG_VERSION`.
- GitHub releases go to `NicomUA/neboshchyt`. If renaming `skyshield-game-*` assets, sync workflows, `SHA256SUMS` keys, installers, and package URLs. The macOS ZIP always contains `Sky Shield.app/Contents/MacOS/skyshield-game`; align `script/make-macos-app.sh`, `script/install.sh`, and `packaging/homebrew/neboshchyt.cask.rb`.
- `release.yml` runs on `workflow_dispatch` on `main` with a `bump` choice (`patch`, `minor`, `major`; default `patch`), updates `Cargo.toml` and `Cargo.lock` in a local snapshot commit, runs tests and platform builds in parallel, verifies Android signatures in `build-android`, then publishes the tested commit, GitHub Release, Homebrew cask (`NicomUA/homebrew-tap` via `HOMEBREW_TAP_TOKEN`; install: `brew install --cask NicomUA/tap/neboshchyt`), and Google Play Alpha (`GOOGLE_PLAY_SERVICE_ACCOUNT`). Don't bump versions by hand on `main`. `test.yml` runs desktop/mobile tests and an iOS cross-check on PRs; headless host tests don't replace native builds or device checks.

## Rust / Cargo / Tools Rules

- Always run Cargo with `-q --message-format=short` (e.g., `cargo check -q --message-format=short`).
- Never run `cargo build` just to verify syntax or types; use `cargo check`.
- When running tests, use `cargo test -q` and filter by test name when debugging a single failure.
- Fix compiler errors in batches per file rather than re-running cargo after every single line edit.
- All tools should use silent (quite) output mode and show only if something is wront(err, warn, alert, etc).

## Commands

```bash
cargo build --workspace
cargo run -p skyshield-desktop                 # GUI; pass -- --cli or -- --level hard
cargo test --workspace
cargo test -p skyshield-game-android --features test-support
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check

# Android check, then debug APK. android-release keeps symbols for AGP to strip
# from the shipped .so and bundle into release AABs.
(cd crates/skyshield-mobile && RUST_FONTCONFIG_DLOPEN=on cargo ndk -t arm64-v8a --platform 26 check --lib --locked)
(cd crates/skyshield-mobile && RUST_FONTCONFIG_DLOPEN=on cargo ndk -t arm64-v8a -o ../../android/app/src/main/jniLibs --platform 26 build --lib --profile android-release)
./android/gradlew -p android :app:assembleDebug

# iOS
(cd ios && xcodegen generate --spec project.yml)
xcodebuild -project ios/SkyShield.xcodeproj -scheme SkyShield -destination 'generic/platform=iOS' CODE_SIGNING_ALLOWED=NO build
```
