use super::*;

fn keys_from(source: &str) -> std::collections::BTreeSet<String> {
  source
    .lines()
    .filter_map(|line| {
      let line = line.trim();
      if line.is_empty() || line.starts_with('#') || line.starts_with("_version") {
        return None;
      }
      line.split_once(':').map(|(key, _)| key.trim().to_string())
    })
    .collect()
}

#[test]
fn locale_codes_resolve_with_english_fallback() {
  assert_eq!(Lang::from_code("uk"), Lang::Uk);
  assert_eq!(Lang::from_code("uk-UA"), Lang::Uk);
  assert_eq!(Lang::from_code("uk_UA"), Lang::Uk);
  assert_eq!(Lang::from_code("fr"), Lang::Fr);
  assert_eq!(Lang::from_code("fr-CA"), Lang::Fr);
  assert_eq!(Lang::from_code("es"), Lang::Es);
  assert_eq!(Lang::from_code("es-419"), Lang::Es);
  assert_eq!(Lang::from_code("pl-PL"), Lang::Pl);
  assert_eq!(Lang::from_code("pl_PL"), Lang::Pl);
  assert_eq!(Lang::from_code("en-US"), Lang::En);
  assert_eq!(Lang::from_code("de"), Lang::En);
  assert_eq!(Lang::from_code(""), Lang::En);
}

#[test]
fn explicit_override_wins() {
  assert_eq!(resolve(Some(Lang::En)), Lang::En);
  assert_eq!(resolve(Some(Lang::Uk)), Lang::Uk);
  assert_eq!(resolve(Some(Lang::Fr)), Lang::Fr);
  assert_eq!(resolve(Some(Lang::Es)), Lang::Es);
}

#[test]
fn polish_can_be_saved_and_has_its_own_wordmark() {
  assert_eq!(serde_json::to_string(&Lang::Pl).unwrap(), "\"pl\"");
  assert_eq!(serde_json::from_str::<Lang>("\"pl\"").unwrap(), Lang::Pl);
  assert_eq!(rust_i18n::t!("menu.brand", locale = "pl"), "TARCZA NIEBA");
}

#[test]
fn tutorial_settings_button_resolves_to_localized_text() {
  assert_eq!(
    rust_i18n::t!("settings.start_tutorial", locale = "en"),
    "START TUTORIAL"
  );
  assert_eq!(
    rust_i18n::t!("settings.start_tutorial", locale = "uk"),
    "ПОЧАТИ НАВЧАННЯ"
  );
}

#[test]
fn leaderboard_refresh_resolves_for_all_locales() {
  for lang in Lang::ALL {
    let code = lang.code();
    let val = rust_i18n::t!("leaderboard.refresh", locale = code);
    assert!(
      !val.is_empty() && val != "leaderboard.refresh",
      "leaderboard.refresh missing or unlocalized for {code}: {val}"
    );
  }
}

#[test]
fn every_locale_has_the_same_keys() {
  let en_keys = keys_from(include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/locales/en.yml"
  )));
  assert!(!en_keys.is_empty(), "en.yml has no keys");
  for (name, source) in [
    (
      "uk",
      include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/locales/uk.yml")),
    ),
    (
      "fr",
      include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/locales/fr.yml")),
    ),
    (
      "es",
      include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/locales/es.yml")),
    ),
    (
      "pl",
      include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/locales/pl.yml")),
    ),
  ] {
    assert_eq!(
      en_keys,
      keys_from(source),
      "en.yml and {name}.yml have diverged"
    );
  }
}
