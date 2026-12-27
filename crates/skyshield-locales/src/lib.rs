rust_i18n::i18n!("locales", fallback = "en");

use serde::{Deserialize, Serialize};
use std::borrow::Cow;

/// Owned `Backend` view so downstream crates can do `i18n!(backend = ...)`.
pub struct SharedBackend(&'static dyn rust_i18n::Backend);

impl rust_i18n::Backend for SharedBackend {
  fn available_locales(&self) -> Vec<Cow<'_, str>> {
    self.0.available_locales()
  }

  fn translate(&self, locale: &str, key: &str) -> Option<Cow<'_, str>> {
    self.0.translate(locale, key)
  }

  fn messages_for_locale(&self, locale: &str) -> Option<Vec<(Cow<'_, str>, Cow<'_, str>)>> {
    self.0.messages_for_locale(locale)
  }
}

pub fn shared_backend() -> SharedBackend {
  SharedBackend(_rust_i18n_backend())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
  #[default]
  En,
  Uk,
  Fr,
  Es,
  Pl,
}

impl Lang {
  pub const ALL: [Lang; 5] = [Lang::En, Lang::Uk, Lang::Fr, Lang::Es, Lang::Pl];

  pub fn code(self) -> &'static str {
    match self {
      Lang::En => "en",
      Lang::Uk => "uk",
      Lang::Fr => "fr",
      Lang::Es => "es",
      Lang::Pl => "pl",
    }
  }

  // Match the primary subtag; everything unknown falls back to English.
  pub fn from_code(code: &str) -> Self {
    let primary = code
      .split(['-', '_'])
      .next()
      .unwrap_or("")
      .to_ascii_lowercase();
    match primary.as_str() {
      "uk" => Lang::Uk,
      "fr" => Lang::Fr,
      "es" => Lang::Es,
      "pl" => Lang::Pl,
      _ => Lang::En,
    }
  }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub fn language_option_icon(language: Option<Lang>) -> &'static str {
  match language {
    None => "🌐",
    Some(Lang::En) => "🇬🇧",
    Some(Lang::Uk) => "🇺🇦",
    Some(Lang::Fr) => "🇫🇷",
    Some(Lang::Es) => "🇪🇸",
    Some(Lang::Pl) => "🇵🇱",
  }
}

pub fn language_option_label(language: Option<Lang>) -> String {
  let key = match language {
    None => "settings.follow_system",
    Some(Lang::En) => "settings.english",
    Some(Lang::Uk) => "settings.ukrainian",
    Some(Lang::Fr) => "settings.french",
    Some(Lang::Es) => "settings.spanish",
    Some(Lang::Pl) => "settings.polish",
  };
  rust_i18n::t!(key).to_string()
}

pub fn app_name() -> String {
  rust_i18n::t!("menu.brand").to_string()
}

pub fn system_lang() -> Lang {
  sys_locale::get_locale()
    .map(|code| Lang::from_code(&code))
    .unwrap_or(Lang::En)
}

pub fn resolve(override_lang: Option<Lang>) -> Lang {
  override_lang.unwrap_or_else(system_lang)
}

pub fn apply(override_lang: Option<Lang>) -> Lang {
  let lang = resolve(override_lang);
  rust_i18n::set_locale(lang.code());
  lang
}

/// The locale is process-wide, so a test that switches it must not share a process
/// with other tests. Runs the `#[ignore]`d test `$inner` of the current module in
/// its own test process, so the rest of the suite can stay parallel.
#[macro_export]
macro_rules! run_isolated_test {
  ($inner:ident) => {{
    let module = module_path!().split_once("::").map_or("", |(_, path)| path);
    let name = format!("{module}::{}", stringify!($inner));
    let output = std::process::Command::new(std::env::current_exe().unwrap())
      .args([name.as_str(), "--exact", "--ignored"])
      .output()
      .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
      output.status.success() && stdout.contains("1 passed"),
      "{name} failed:\n{stdout}\n{}",
      String::from_utf8_lossy(&output.stderr)
    );
  }};
}

#[cfg(test)]
mod tests;
