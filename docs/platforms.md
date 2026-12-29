# Sky Shield platforms, CI and releases

## Desktop

- **Linux** — needs `libfontconfig1-dev libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev`. Wayland first, X11 fallback. Wayland takes the icon from the desktop entry, so the app id must match `packaging/linux/ua.com.nicom.skyshield.desktop`.
- **macOS** — arm64 only; the release ships one Apple Silicon binary, with no Intel build and no `lipo` step. Sets the process name to `НЕБОЩИТ` and the Dock icon itself, so a bare `cargo run` looks right.
- **App bundle** — `script/make-macos-app.sh BINARY OUT.zip [VERSION]` creates `Sky Shield.app` with `Contents/MacOS/skyshield-game`; bundle ID in `packaging/macos/Info.plist` is `ua.com.nicom.skyshield`. Not signed or notarized: Gatekeeper needs `xattr -dr com.apple.quarantine "/Applications/Sky Shield.app"` on first launch.
- **Branding** — launcher and bundle display names are Sky Shield, localized in Ukrainian; executable and bundle filenames stay unlocalized.
- **Flatpak** — `packaging/flatpak/` holds the manifest, AppStream metadata and `cargo-sources.json` for the Flathub submission; Flathub rebuilds the app from source with `org.freedesktop.Sdk.Extension.rust-stable`, so `release.yml` is untouched. Both x86_64 and aarch64 are supported; see `packaging/flatpak/README.md` for build and update steps.

## Android

| Setting                   | Value                                                                    |
| ------------------------- | ------------------------------------------------------------------------ |
| Application ID            | `ua.com.nicom.skyshield`                                                 |
| Gradle namespace          | `ua.com.nicom.skyshield`                                                 |
| minSdk / compile / target | 26 / 36 / 36                                                             |
| NDK / ABI                 | 27.3.13750724; `arm64-v8a`, or `-Pabi=x86_64` for emulators and Waydroid |
| Signing                   | local release APK is debug-signed; CI release builds sign APK/AAB from `ANDROID_KEYSTORE_*` secrets |

CI installs JDK 17 and 25; Gradle's daemon criteria request JDK 25. The Rust build uses `RUST_FONTCONFIG_DLOPEN=on`; build commands are in the README.

`android_main` exits when the event loop ends because GPUI cannot reinitialize for a recreated Activity. System back uses `OnBackInvokedCallback` on API 33+ and the native back key on API 26–32. It closes open pickers, the stats-reset confirmation, tutorial offer, or Help menu before returning from secondary screens. On Home and gameplay (including tutorial and result overlays), it shows a toast and exits on a second press within two seconds. On API 26–32, the pinned GPUI key callback omits the native event timestamp: if its input loop stalls, presses more than two seconds apart can be processed together and incorrectly confirm exit. API 33+ timestamps the system callback. The edge-to-edge Rust UI pads itself by the reported inset.

Android status-bar styling is currently an experimental workaround: Rust forwards changes to the Activity, which applies them on the UI thread and retries when the window attaches or regains focus. This is intended to avoid a possible platform thread-affinity issue; whether it fixes a reported Xiaomi HyperOS crash is unconfirmed. Validate on affected Xiaomi/HyperOS devices before treating it as a fix.

## iOS

- Bundle ID: `ua.com.nicom.skyshield`. `ios/project.yml` generates the gitignored Xcode project and `Info.plist`; project, scheme and product are `SkyShield` (`SkyShield.app`).
- iOS 16+, arm64, portrait. Device and Apple Silicon simulator; no Intel simulators.
- FFI: `skyshield_game_ios_register_app`, `set_preferences` (dark mode, reduce motion). Fatal Rust panics abort through the shared panic hook so Apple crash diagnostics capture them; panic messages are also written to `os_log`.
- `os-logging` only for real Apple builds. The device build and unsigned IPA are disabled in CI.

## CI and releases

| Workflow      | Trigger                                        | Does                                                                                |
| ------------- | ---------------------------------------------- | ----------------------------------------------------------------------------------- |
| `test.yml`    | pull requests, called by release, manual       | Desktop and mobile tests, iOS cross-check on Linux (plus Android debug APK on PRs)  |
| `release.yml` | manual (`workflow_dispatch`, `bump` choice)    | Bump version, test, build, create GitHub Release, update Homebrew and Google Play   |

`release.yml` takes a `bump` choice (`patch`, `minor`, or `major`, defaulting to `patch`), updates `Cargo.toml` and `Cargo.lock` in a local snapshot commit, and runs tests plus Linux x86_64/arm64, Apple Silicon macOS, and signed Android builds in parallel (iOS simulator build is kept commented out as a template). Android APK/AAB signatures are verified inside `.github/actions/build-android/action.yml` right after assembly. If every check and build passes, a single final `publish` job writes `SHA256SUMS`, pushes the tested commit, creates or updates the GitHub Release, updates the Homebrew cask using the checksum from `SHA256SUMS` when `HOMEBREW_TAP_TOKEN` is set (install with `brew install --cask NicomUA/tap/neboshchyt`), and uploads the AAB to Google Play Closed testing (Alpha) when `GOOGLE_PLAY_SERVICE_ACCOUNT` is set.

Release assets in `NicomUA/neboshchyt`:

- `skyshield-game-linux`, `skyshield-game-linux-arm64`
- `skyshield-game-linux.desktop`, `skyshield-game-linux.png`
- `skyshield-game-macos.zip`
- `skyshield-game-android-arm64.apk`
- `skyshield-game-linux.debug`, `skyshield-game-linux-arm64.debug`
- `skyshield-game-macos.dSYM.zip`
- `SHA256SUMS`

`script/install.sh` verifies downloads against `SHA256SUMS` and installs `skyshield-game-linux.desktop` and `skyshield-game-linux.png` under `ua.com.nicom.skyshield.*` on Linux.

## Crash diagnostics

All graphical entry points install the shared `install_abort_on_panic_hook()` (Android after `android_logger` and gpui-mobile's logcat panic hook, iOS after `os_log` logging, desktop after the CLI branch) so a Rust panic runs the existing panic hook and then aborts the process. CLI/TUI panics keep their normal behavior. Android keeps its native debug symbols in the AAB; Linux release binaries are stripped and shipped alongside a matching ELF `.debug` file; macOS and iOS release builds emit matching `.dSYM` archives. Symbolicate Linux crashes with `addr2line -e skyshield-game-linux.debug`, macOS/iOS crashes with `atos -o <binary> -arch arm64 -l <load-address>` after loading the `.dSYM` in Xcode, and Android crashes from Play Console with the AAB's native debug symbols.
