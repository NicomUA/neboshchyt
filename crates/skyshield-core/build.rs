fn main() {
  println!("cargo:rerun-if-env-changed=SKYSHIELD_RELEASE_TRACK");
  let base_version = std::env::var("CARGO_PKG_VERSION").expect("CARGO_PKG_VERSION must be set");
  let raw_track = std::env::var("SKYSHIELD_RELEASE_TRACK").ok();
  let version = format_app_version(&base_version, raw_track.as_deref());
  println!("cargo:rustc-env=SKYSHIELD_VERSION={version}");
  println!("cargo:rustc-env=SKYSHIELD_VERSION_LABEL=v{version}");
}

fn format_app_version(base_version: &str, raw_track: Option<&str>) -> String {
  let Some(track) = raw_track.map(str::trim).filter(|t| !t.is_empty()) else {
    return base_version.to_string();
  };
  let track = track.to_ascii_lowercase();
  if track == "stable" {
    return base_version.to_string();
  }
  assert!(
    track
      .bytes()
      .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_')),
    "Invalid SKYSHIELD_RELEASE_TRACK '{track}': use ASCII letters, digits, '-', '.', or '_'"
  );
  format!("{base_version}-{track}")
}
