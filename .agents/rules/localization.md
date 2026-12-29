---
description: Localization key naming and interpolation rules for Sky Shield.
---

# Localization

- All localization strings and YAML files live exclusively in `crates/skyshield-locales` (`locales/*.yml`). Never hardcode user-facing copy in frontends or other crates.
- Keys are flat dotted names, grouped by prefix: `common`, `menu`, `nav`, `level`, `proximity`, `play`, `stats`, `custom`, `numberline`, `candidates`, `win`, `loss`, `quit`, `settings`, `cli`, `mission`, `tutorial`, and `achievements`. Hint strings use the nested `play.hint` and `play.hint_button` keys. Add keys to the group matching their screen or feature.
- Interpolation is `%{name}`.
