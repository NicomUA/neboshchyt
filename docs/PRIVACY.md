# Sky Shield — Privacy Policy

**Last updated:** 2026-12-27

Sky Shield (Ukrainian: **НЕБОЩИТ**) is a radar-themed number-guessing game
developed by NicomDecision. This policy explains what data the game handles on
desktop, terminal (CLI), Android, and iOS.

In short: gameplay data stays on your device. If you choose to submit feedback,
the information described below is sent to the feedback service.

## Data we collect

The game has no accounts, analytics, telemetry, advertising SDK, or automatic
crash reporting. Optional feedback can include your message and email address,
as well as a screenshot, which may contain personal or sensitive information.
The app also sends its version, platform, operating-system name and, when
available, display dimensions in logical pixels. It does not currently send an
OS version or device model. Feedback may be published in a public GitHub issue.
Personal information is masked on a best-effort basis, but masking may miss
information. Do not include sensitive information in feedback or screenshots.

## Data stored on your device

To remember your preferences and progress, the game writes two small local
files:

- `settings.json` — language, appearance and theme, audio and vibration
  toggles, ambient track and volume, reduced-motion preference.
- `missions.json` — per-mission results and aggregate statistics (missions
  played, wins and losses, attempts, best results).

Where they live:

- **Desktop / CLI (Linux, macOS):** `~/.skyshield-game/`, or
  `$XDG_DATA_HOME/skyshield-game/` if `XDG_DATA_HOME` is set. On first launch
  after an upgrade, files from the earlier `guess-game-sonar` or `guess-game`
  directories are moved here once.
- **Android / iOS:** the app's private data directory inside the app sandbox.
  Other apps cannot read it.

These files never leave your device and are never uploaded. You can delete
them at any time to reset the game:

```bash
rm -rf ~/.skyshield-game          # desktop / CLI
adb uninstall ua.com.nicom.skyshield   # Android
```

On iOS, deleting the app removes its data.

## Network access

When you submit the in-app feedback form, the app sends the feedback over HTTPS
to the configured feedback service for delivery to the feedback team. A problem
report may include an automatically captured screenshot; you can remove it or
choose another before sending. The screenshot is not sent for other feedback
types. If delivery is unavailable, or the service is not configured, the app
can open an external feedback form in your browser. The game has no analytics
or updates-over-the-network code.

Some screens show optional links (developer site, Ukrainian support
fundraisers, a YouTube channel, and a bug-report form). These open in your
system browser **only when you tap them**. Once opened, the destination site's
own privacy policy applies; the game sends nothing along with the link.

Installing or updating the game (the install script, Homebrew, GitHub Releases,
Google Play, or the App Store) is handled by those services under their own
policies.

## Permissions

- **Android:** the app requests `VIBRATE` for optional haptic feedback and
  `INTERNET` for submitting feedback.
- **iOS:** no special permissions are requested.
- **Desktop / CLI:** no special permissions are requested.

## Children's privacy

The optional feedback form can collect personal information provided by a user,
including a child. Please do not submit personal or sensitive information.

## Third-party services

The game uses no third-party analytics, advertising, or tracking services.
Feedback is processed by the configured feedback service. App stores, download
hosts, and websites opened through optional links have their own policies.

## Changes to this policy

If this policy changes, the updated version will appear in the project
repository with a new "Last updated" date.

## Contact

Questions about privacy: open an issue at
[NicomUA/neboshchyt](https://github.com/NicomUA/neboshchyt/issues), use the
in-app bug-report link.
