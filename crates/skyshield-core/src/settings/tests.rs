use super::*;

#[test]
fn older_settings_default_to_auto_orientation() {
  let settings: Settings = serde_json::from_str("{}").unwrap();
  assert_eq!(settings.orientation, OrientationPref::Auto);
}

#[test]
fn orientation_ids_are_stable() {
  for (preference, id) in [
    (OrientationPref::Auto, "\"auto\""),
    (OrientationPref::Portrait, "\"portrait\""),
    (OrientationPref::Landscape, "\"landscape\""),
  ] {
    assert_eq!(serde_json::to_string(&preference).unwrap(), id);
    assert_eq!(
      serde_json::from_str::<OrientationPref>(id).unwrap(),
      preference
    );
  }
}

#[test]
fn settings_round_trip() {
  let dir = std::env::temp_dir().join(format!("skyshield-game-settings-{}", std::process::id()));
  let path = dir.join("settings.json");
  let settings = Settings {
    language: Some(Lang::Uk),
    theme: Some(ThemePref::AbyssArctic),
    appearance: AppearancePref::Dark,
    orientation: OrientationPref::Landscape,
    audio_enabled: true,
    vibration_enabled: false,
    ambient_sound: true,
    ambient_track: AmbientTrack::RetroWave,
    music_volume: 20,
    effects_volume: 90,
    reduced_motion: true,
    daily_notifications: true,
    tutorial_completed: true,
  };
  settings.save(&path);
  assert_eq!(Settings::load(&path), settings);

  let follow_system = Settings::default();
  follow_system.save(&path);
  assert_eq!(Settings::load(&path), follow_system);
  let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn vibration_defaults_to_enabled_for_new_and_existing_settings() {
  assert!(Settings::default().vibration_enabled);
  for json in [
    "{}",
    r#"{"audio_enabled":false}"#,
    r#"{"audio_enabled":true}"#,
  ] {
    let settings: Settings = serde_json::from_str(json).unwrap();
    assert!(settings.vibration_enabled);
  }
  let disabled: Settings = serde_json::from_str(r#"{"vibration_enabled":false}"#).unwrap();
  assert!(!disabled.vibration_enabled);
}

#[test]
fn audio_defaults_to_enabled_and_preserves_saved_preferences() {
  let fresh = Settings::default();
  assert!(fresh.audio_enabled && fresh.ambient_sound);
  assert_eq!((fresh.music_volume, fresh.effects_volume), (20, 70));
  let existing: Settings = serde_json::from_str(r#"{"appearance":"dark"}"#).unwrap();
  assert!(existing.audio_enabled && existing.ambient_sound);
  assert_eq!((existing.music_volume, existing.effects_volume), (20, 70));
  let disabled: Settings =
    serde_json::from_str(r#"{"audio_enabled":false,"ambient_sound":false}"#).unwrap();
  assert!(!disabled.audio_enabled && !disabled.ambient_sound);
}

#[test]
fn ambient_track_defaults_to_original_and_preserves_saved_choice() {
  assert_eq!(Settings::default().ambient_track, AmbientTrack::Original);
  for (json, track) in [
    ("{}", AmbientTrack::Original),
    (r#"{"ambient_track":"16bit"}"#, AmbientTrack::Original),
    (
      r#"{"ambient_track":"fall_no_more"}"#,
      AmbientTrack::FallNoMore,
    ),
    (
      r#"{"ambient_track":"tiers_is_rain"}"#,
      AmbientTrack::TearsInRain,
    ),
    (
      r#"{"ambient_track":"tears_in_rain"}"#,
      AmbientTrack::TearsInRain,
    ),
    (r#"{"ambient_track":"retro_wave"}"#, AmbientTrack::RetroWave),
    (r#"{"ambient_track":"phantom"}"#, AmbientTrack::Phantom),
    (r#"{"ambient_track":"gothic_organ"}"#, AmbientTrack::Phantom),
    (r#"{"ambient_track":"original"}"#, AmbientTrack::Original),
  ] {
    let settings: Settings = serde_json::from_str(json).unwrap();
    assert_eq!(settings.ambient_track, track);
  }
  assert_eq!(AmbientTrack::ALL[0], AmbientTrack::Original);
  let mut track = AmbientTrack::Original;
  for _ in 0..AmbientTrack::ALL.len() {
    track = track.step(true);
  }
  assert_eq!(track, AmbientTrack::Original);
  assert_eq!(AmbientTrack::FallNoMore.step(false), AmbientTrack::Original);
  assert_eq!(AmbientTrack::Original.step(false), AmbientTrack::Phantom);
}

#[test]
fn legacy_palette_ids_select_their_theme_pair() {
  for (ids, pair) in [
    (["dark", "light"], ThemePref::AbyssArctic),
    (["magma", "solstice"], ThemePref::MagmaSolstice),
    (["voltaic", "blossom"], ThemePref::VoltaicBlossom),
    (["cypress", "glacier"], ThemePref::CypressGlacier),
  ] {
    for id in ids {
      let settings: Settings = serde_json::from_value(serde_json::json!({ "theme": id })).unwrap();
      assert_eq!(settings.theme, Some(pair));
      assert_eq!(settings.appearance, AppearancePref::Auto);
    }
    assert_eq!(serde_json::to_value(pair).unwrap(), ids[0]);
  }
  for json in ["{}", r#"{"theme":null}"#] {
    let settings: Settings = serde_json::from_str(json).unwrap();
    assert_eq!(settings.theme.unwrap_or_default(), ThemePref::AbyssArctic);
  }
}

#[test]
fn unreadable_settings_are_kept_aside() {
  let dir = std::env::temp_dir().join(format!(
    "skyshield-game-corrupt-settings-{}",
    std::process::id()
  ));
  let _ = std::fs::remove_dir_all(&dir);
  std::fs::create_dir_all(&dir).unwrap();
  let path = dir.join("settings.json");
  std::fs::write(&path, "{\"language\": ").unwrap();

  assert_eq!(Settings::load(&path), Settings::default());
  assert!(!path.exists());
  assert!(dir.join("settings.json.corrupt").exists());
  let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn failed_backup_blocks_saves_until_a_successful_reload() {
  let dir = std::env::temp_dir().join(format!(
    "guess-game-sonar-blocked-settings-{}",
    std::process::id()
  ));
  let _ = std::fs::remove_dir_all(&dir);
  std::fs::create_dir_all(&dir).unwrap();
  let path = dir.join("settings.json");
  std::fs::write(&path, "broken").unwrap();
  std::fs::create_dir(path.with_extension("json.corrupt")).unwrap();
  assert_eq!(Settings::load(&path), Settings::default());
  Settings::default().save(&path);
  assert_eq!(std::fs::read_to_string(&path).unwrap(), "broken");
  std::fs::write(&path, "{}").unwrap();
  Settings::default().save(&path);
  assert_eq!(std::fs::read_to_string(&path).unwrap(), "{}");
  let mut recovered = Settings::load(&path);
  recovered.language = Some(Lang::Fr);
  recovered.save(&path);
  assert_eq!(Settings::load(&path).language, Some(Lang::Fr));
  let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn failed_read_blocks_saves_even_if_the_path_becomes_writable() {
  let dir = std::env::temp_dir().join(format!(
    "guess-game-sonar-read-error-{}",
    std::process::id()
  ));
  let _ = std::fs::remove_dir_all(&dir);
  std::fs::create_dir_all(&dir).unwrap();
  let path = dir.join("settings.json");
  std::fs::create_dir(&path).unwrap();
  Settings::load(&path);
  std::fs::remove_dir(&path).unwrap();
  std::fs::write(&path, "{}").unwrap();
  Settings::default().save(&path);
  assert_eq!(std::fs::read_to_string(&path).unwrap(), "{}");
  Settings::load(&path);
  Settings::default().save(&path);
  assert_ne!(std::fs::read_to_string(&path).unwrap(), "{}");
  let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn save_leaves_no_temp_file_behind() {
  let dir = std::env::temp_dir().join(format!("skyshield-game-save-temp-{}", std::process::id()));
  let _ = std::fs::remove_dir_all(&dir);
  std::fs::create_dir_all(&dir).unwrap();
  let path = dir.join("settings.json");
  Settings {
    language: Some(Lang::Fr),
    ..Settings::default()
  }
  .save(&path);

  let leftovers: Vec<String> = std::fs::read_dir(&dir)
    .unwrap()
    .filter_map(|entry| entry.ok())
    .map(|entry| entry.file_name().to_string_lossy().into_owned())
    .filter(|name| name != "settings.json")
    .collect();
  assert!(leftovers.is_empty(), "left {leftovers:?} behind");
  let _ = std::fs::remove_dir_all(dir);
}
