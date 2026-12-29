---
description: UI, animation, theme, and shared component rules for Sky Shield desktop and mobile frontends.
---

# UI conventions

- Frontends render and delegate; transitions and persistence go through `AppState`. No desktop-only or mobile-only logic in `app.rs`.
- Always use shared components from `crates/skyshield-components` (`controls/`, `screens/`, etc.). Do not create ad-hoc styled duplicates in screens or frontends; if a component or variant is missing, ask the user first.
- Home <-> Gameplay keeps the restored base-version 600 ms radar morph (`MORPH_DURATION`): logo radar slot to gameplay radar slot, rings/crosshair/sweep travel, content fades out over the first 60% and in over the last 40%, mirrored in reverse. Do not replace it with a plain fade or add a second radar engine.
- Morph endpoints come from shared geometry (`menu_logo_slot`, `playing_radar_slot`, `PLAY_MODE_ROW_HEIGHT`); keep them coupled to the rendered layout. Regular screen fades stay 190 ms and panel pushes 170 ms.
- Colours come from `GuiPalette`. Raw hex is allowed only for text drawn on an accent fill (win, loss, quit buttons).
- Typography: registered Neboshchyt Pixel for headings and statuses; a legible shared number/body face for controls. Follow the design handoff and logical layout tokens, not legacy Sonar sizing.
- Layout metrics shared between animation and render live in one constant, with a comment on why they must match.
- Check `cx.reduce_motion()` before animating.
- Desktop and mobile may render separate trees for platform compatibility, but must use shared visual tokens and identical hierarchy; share compatible components where possible. Verify screenshots, not only compile success.
