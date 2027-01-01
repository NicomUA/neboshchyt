use super::*;

fn app() -> AppState {
  AppState::with_paths(Screen::Menu { selected: 0 }, None, None)
}

#[test]
fn hint_menu_pauses_input_and_cancel_preserves_choices() {
  let mut app = app();
  app.start_game(Level::Medium, false);
  let now = Instant::now();
  app.mark_playing_frame(now);
  let choices = round(&app).current_buttons().to_vec();
  assert!(app.open_hint_menu(now + Duration::from_secs(1)));
  assert!(!app.accepts_guesses());
  assert!(
    app
      .guess_at(choices[0], now + Duration::from_secs(5))
      .is_none()
  );
  assert_eq!(
    app.mission().unwrap().elapsed(now + Duration::from_secs(5)),
    Duration::from_secs(1)
  );
  app.set_window_active(false);
  app.set_window_active(true);
  assert!(!app.accepts_guesses());
  assert_eq!(
    app.radar_elapsed(now + Duration::from_secs(5)),
    Some(Duration::from_secs(1))
  );
  app.close_hint_menu(now + Duration::from_secs(5));
  assert_eq!(
    app.radar_elapsed(now + Duration::from_secs(6)),
    Some(Duration::from_secs(2))
  );
  assert_eq!(round(&app).current_buttons(), choices);
  assert_eq!(app.mission().unwrap().hint(), None);
  assert!(app.accepts_guesses());
}

#[test]
fn booster_starts_at_activation_and_pauses_with_the_mission() {
  let mut app = app();
  app.start_game(Level::Medium, false);
  let now = Instant::now();
  app.mark_playing_frame(now);
  assert!(app.open_hint_menu(now + Duration::from_secs(3)));
  assert!(app.choose_hint(Hint::Scan, now + Duration::from_secs(8)));
  let start = app.mission().unwrap().boost_started().unwrap();
  assert_eq!(start, Duration::from_secs(3));
  assert_eq!(app.radar_elapsed(now + Duration::from_secs(8)), Some(start));
  app.set_mission_overlay_active_at(true, now + Duration::from_secs(9));
  assert_eq!(
    app.radar_elapsed(now + Duration::from_secs(20)),
    Some(start + Duration::from_secs(1))
  );
  app.set_mission_overlay_active_at(false, now + Duration::from_secs(20));
  assert_eq!(
    app.radar_elapsed(now + Duration::from_secs(21)),
    Some(start + Duration::from_secs(2))
  );
}

#[test]
fn tutorial_radar_sweeps_during_explanations_without_spending_mission_time() {
  let mut app = app();
  assert!(app.start_tutorial(false));
  let now = Instant::now();
  app.mark_playing_frame(now);
  app.tutorial_next(now);
  assert_eq!(app.tutorial_step(), Some(TutorialStep::Radar));
  let later = now + Duration::from_secs(2);
  assert_eq!(
    app.radar_elapsed(later).unwrap() - app.radar_elapsed(now).unwrap(),
    Duration::from_secs(2)
  );
  assert_eq!(app.mission().unwrap().elapsed(later), Duration::ZERO);
}

#[test]
fn opening_help_after_time_expires_cannot_rescue_the_mission() {
  let mut app = app();
  app.start_game(Level::Medium, false);
  let now = Instant::now();
  app.mark_playing_frame(now);
  assert!(!app.open_hint_menu(now + Duration::from_secs(180)));
  assert_eq!(app.outcome(), Some(Outcome::TimeExpired));
  assert_eq!(app.mission().unwrap().hint(), None);
}

#[test]
fn ordinary_training_hides_hints_while_tutorial_allows_only_scan() {
  let mut app = app();
  let now = Instant::now();
  app.start_game(Level::Easy, false);
  app.mark_playing_frame(now);
  assert!(!app.open_hint_menu(now));

  assert!(app.start_tutorial(false));
  app.mark_playing_frame(now);
  for _ in 0..7 {
    app.tutorial_next(now);
  }
  assert_eq!(app.tutorial_step(), Some(TutorialStep::Destroy));
  assert!(app.open_hint_menu(now));
  let mission = app.mission().unwrap();
  assert!(mission.hint_available(Hint::Scan));
  assert!(!mission.hint_available(Hint::Time));
  assert!(!mission.hint_available(Hint::Shots));
  app.close_hint_menu(now);
}

#[test]
fn app_state_can_move_to_a_background_thread() {
  fn assert_send<T: Send>() {}
  assert_send::<AppState>();
}

#[test]
fn shutdown_records_expired_mission_and_resets_streak() {
  let dir = std::env::temp_dir().join(format!(
    "skyshield-game-shutdown-streak-{}",
    std::process::id()
  ));
  let _ = std::fs::remove_dir_all(&dir);
  let path = dir.join("missions.json");
  let mut app = AppState::with_paths(Screen::Menu { selected: 0 }, None, Some(path.clone()));
  app.start_game(Level::Easy, false);
  let now = Instant::now();
  app.mark_playing_frame(now);
  assert_eq!(app.guess_at(round(&app).secret, now), Some(Feedback::Hit));
  app.advance_mission(now, true);
  assert_eq!(app.achievements.victory_streak(), 1);
  app.start_game(Level::Medium, false);
  app.mark_playing_frame(now - Duration::from_secs(200));
  drop(app);
  let reloaded = AppState::with_paths(Screen::Menu { selected: 0 }, None, Some(path));
  assert_eq!(reloaded.achievements.victory_streak(), 0);
  assert_eq!(reloaded.stats.totals(None).lost, 1);
  drop(reloaded);
  let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn final_hit_commits_achievements_without_skipping_feedback() {
  let mut app = app();
  app.start_game(Level::Easy, false);
  let now = Instant::now();
  app.mark_playing_frame(now);
  assert_eq!(app.guess_at(round(&app).secret, now), Some(Feedback::Hit));
  assert_eq!(app.mission().unwrap().phase(), Phase::HitFeedback);
  assert_eq!(app.achievements.victories(), 1);
  assert!(
    app
      .achievements
      .is_unlocked(crate::achievements::AchievementId::FlawlessVictory)
  );
  assert_eq!(app.stats.totals(None).completed(), 0);
  app.advance_mission(now, true);
  assert_eq!(app.outcome(), Some(Outcome::Won));
  assert_eq!(app.achievements.victories(), 1);
  assert_eq!(app.stats.totals(None).won, 1);
}

#[test]
fn reset_during_final_hit_does_not_replay_victory() {
  let mut app = app();
  app.start_game(Level::Easy, false);
  let now = Instant::now();
  app.mark_playing_frame(now);
  app.guess_at(round(&app).secret, now);
  assert_eq!(app.achievements.victories(), 1);
  app.reset_stats();
  app.advance_mission(now, true);
  assert_eq!(app.achievements.victories(), 0);
  assert_eq!(app.achievements.targets_destroyed(), 0);
}

#[test]
fn shutdown_abandonment_preserves_streak() {
  let dir = std::env::temp_dir().join(format!(
    "skyshield-game-shutdown-abandon-{}",
    std::process::id()
  ));
  let _ = std::fs::remove_dir_all(&dir);
  let path = dir.join("missions.json");
  let mut app = AppState::with_paths(Screen::Menu { selected: 0 }, None, Some(path.clone()));
  app.start_game(Level::Easy, false);
  let now = Instant::now();
  app.mark_playing_frame(now);
  app.guess_at(round(&app).secret, now);
  app.advance_mission(now, true);
  app.start_game(Level::Medium, false);
  app.mark_playing_frame(now);
  drop(app);
  let reloaded = AppState::with_paths(Screen::Menu { selected: 0 }, None, Some(path));
  assert_eq!(reloaded.achievements.victory_streak(), 1);
  assert_eq!(reloaded.stats.totals(None).lost, 0);
  drop(reloaded);
  let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn resetting_finished_mission_does_not_replay_achievement_events() {
  let mut app = app();
  app.start_game(Level::Easy, false);
  let now = Instant::now();
  app.mark_playing_frame(now);
  app.guess_at(round(&app).secret, now);
  app.advance_mission(now, true);
  assert_eq!(app.achievements.victories(), 1);
  app.reset_stats();
  app.advance_mission(now, true);
  assert_eq!(app.achievements.victories(), 0);
  assert_eq!(app.achievements.targets_destroyed(), 0);
}

#[test]
fn first_game_offers_tutorial_and_skip_persists_completion() {
  let dir = std::env::temp_dir().join(format!(
    "skyshield-game-tutorial-offer-{}",
    std::process::id()
  ));
  let _ = std::fs::remove_dir_all(&dir);
  let settings_path = dir.join("settings.json");
  let mut app = AppState::with_paths(
    Screen::Menu { selected: 0 },
    Some(settings_path.clone()),
    None,
  );
  assert!(!app.request_start_game(Level::Medium, false));
  assert!(app.tutorial_offer_pending());
  assert!(app.mission().is_none());
  assert!(app.transition.is_none());

  app.dismiss_tutorial_offer();
  assert!(!app.tutorial_offer_pending());
  assert!(!Settings::load(&settings_path).tutorial_completed);

  assert!(!app.request_start_game(Level::Medium, false));
  app.skip_tutorial_offer(false);
  assert!(app.settings.tutorial_completed);
  assert!(Settings::load(&settings_path).tutorial_completed);
  assert!(matches!(app.screen, Screen::Playing));
  assert!(matches!(
    app.mission().unwrap().config().level,
    Some(Level::Medium)
  ));

  let mut next = AppState::with_paths(
    Screen::Menu { selected: 0 },
    Some(settings_path.clone()),
    None,
  );
  assert!(next.request_start_game(Level::Easy, false));
  assert!(matches!(next.screen, Screen::Playing));
  let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn custom_game_offer_skip_starts_the_original_custom_config() {
  let mut app = app();
  let target = app.custom_setup_target().unwrap();
  app.begin_transition(target, false);
  app.step_custom(CustomField::Min, Step::Up);
  let config = match &app.screen {
    Screen::CustomSetup(config) => *config,
    _ => unreachable!(),
  };
  assert!(!app.request_custom_game(false));
  assert!(app.tutorial_offer_pending());
  app.skip_tutorial_offer(false);
  assert!(matches!(app.screen, Screen::Playing));
  assert_eq!(app.mission().unwrap().config().min, config.min);
  assert_eq!(app.mission().unwrap().config().max, config.max);
}

#[test]
fn tutorial_pauses_info_steps_and_completes_after_two_targets() {
  let dir = std::env::temp_dir().join(format!(
    "skyshield-game-tutorial-flow-{}",
    std::process::id()
  ));
  let _ = std::fs::remove_dir_all(&dir);
  let settings_path = dir.join("settings.json");
  let stats_path = dir.join("missions.json");
  let mut app = AppState::with_paths(
    Screen::Menu { selected: 0 },
    Some(settings_path.clone()),
    Some(stats_path.clone()),
  );
  assert!(!app.request_start_game(Level::Hard, false));
  assert!(app.accept_tutorial_offer(false));
  assert_eq!(app.tutorial_step(), Some(TutorialStep::Objective));
  assert!(matches!(app.screen, Screen::Playing));
  let now = Instant::now();
  app.mark_playing_frame(now);
  assert!(!app.mission().unwrap().is_running());
  assert!(!app.accepts_guesses());
  let secret = round(&app).secret;
  assert!(app.guess(secret).is_none());
  for expected in [
    TutorialStep::Radar,
    TutorialStep::Help,
    TutorialStep::Attempts,
    TutorialStep::Countdown,
    TutorialStep::Range,
    TutorialStep::Options,
    TutorialStep::Destroy,
  ] {
    app.tutorial_next(now);
    assert_eq!(app.tutorial_step(), Some(expected));
  }
  assert!(app.mission().unwrap().is_running());
  assert!(app.accepts_guesses());
  let mission = app.mission().unwrap();
  assert_eq!(mission.config().min, 1);
  assert_eq!(mission.config().max, 30);
  assert_eq!(mission.config().target_count, 2);
  assert_eq!(mission.round().current_buttons().len(), 20);
  assert_eq!(app.mission().unwrap().hint(), None);
  let secret = round(&app).secret;
  let wrong = if secret == 1 { 2 } else { 1 };
  assert!(app.accepts_number(secret));
  assert!(!app.accepts_number(wrong));
  assert!(app.guess(wrong).is_none());
  assert_eq!(app.guess(secret), Some(Feedback::Hit));
  assert_eq!(app.mission().unwrap().hits(), 1);
  assert_eq!(app.tutorial_step(), Some(TutorialStep::Destroy));
  app.advance_mission(now + Duration::from_secs(1), true);
  assert_eq!(app.tutorial_step(), Some(TutorialStep::SecondTarget));
  assert!(!app.accepts_guesses());
  app.tutorial_next(now + Duration::from_secs(1));
  assert_eq!(app.tutorial_step(), Some(TutorialStep::Independent));
  let current_round = round(&app);
  let secret = current_round.secret;
  let wrong = *current_round
    .current_buttons()
    .iter()
    .find(|&&number| number != secret)
    .expect("tutorial offers a wrong choice");
  assert!(app.accepts_number(wrong));
  assert!(app.guess(wrong).is_some());
  assert_eq!(app.tutorial_step(), Some(TutorialStep::Independent));
  assert_eq!(app.guess(secret), Some(Feedback::Hit));
  app.advance_mission(now + Duration::from_secs(2), true);
  assert_eq!(app.outcome(), Some(Outcome::Won));
  assert_eq!(app.tutorial_step(), Some(TutorialStep::Completed));
  assert!(Settings::load(&settings_path).tutorial_completed);
  assert!(!stats_path.exists());
  assert_eq!(app.stats.totals(None).completed(), 0);

  app.dismiss_tutorial();
  app.begin_transition(Screen::Menu { selected: 0 }, false);
  assert!(app.tutorial_step().is_none());
  assert!(app.request_start_game(Level::Easy, false));
  assert_eq!(app.tutorial_step(), None);

  app.reset_tutorial();
  assert!(!app.settings.tutorial_completed);
  assert!(!Settings::load(&settings_path).tutorial_completed);
  assert!(app.start_tutorial(false));
  assert_eq!(app.tutorial_step(), Some(TutorialStep::Objective));
  assert!(matches!(app.screen, Screen::Playing));
  let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn exiting_tutorial_preserves_incomplete_status_and_restart() {
  let mut app = app();
  assert!(app.start_tutorial(false));
  let now = Instant::now();
  app.mark_playing_frame(now);
  app.tutorial_next(now);
  app.begin_transition(Screen::Menu { selected: 0 }, false);
  assert!(app.tutorial_step().is_none());
  assert!(!app.settings.tutorial_completed);
  assert_eq!(app.stats.totals(None).completed(), 0);
  assert!(app.start_tutorial(false));
  assert_eq!(app.tutorial_step(), Some(TutorialStep::Objective));
}

#[test]
fn tutorial_timeout_allows_retry_or_exit_without_completing() {
  for step in [TutorialStep::Destroy, TutorialStep::Independent] {
    let mut app = app();
    assert!(app.start_tutorial(false));
    let now = Instant::now();
    app.mark_playing_frame(now);
    for _ in 0..7 {
      app.tutorial_next(now);
    }
    if step == TutorialStep::Independent {
      assert_eq!(app.guess(round(&app).secret), Some(Feedback::Hit));
      app.advance_mission(now + Duration::from_secs(1), true);
      app.tutorial_next(now + Duration::from_secs(1));
    }
    assert_eq!(app.tutorial_step(), Some(step));
    app.advance_mission(now + Duration::from_secs(601), true);
    assert_eq!(app.outcome(), Some(Outcome::TimeExpired));
    assert_eq!(app.tutorial_step(), None);
    assert!(!app.settings.tutorial_completed);
    assert_eq!(app.stats.totals(None).completed(), 0);

    app.replay();
    app.finish_transition();
    assert!(app.mission().unwrap().is_tutorial());
    assert_eq!(app.tutorial_step(), Some(TutorialStep::Objective));
    assert!(!app.settings.tutorial_completed);
    app.mark_playing_frame(now);
    for _ in 0..7 {
      app.tutorial_next(now);
    }
    app.advance_mission(now + Duration::from_secs(601), true);
    assert_eq!(app.outcome(), Some(Outcome::TimeExpired));
    app.begin_transition(Screen::Menu { selected: 0 }, false);
    assert!(matches!(app.screen, Screen::Menu { .. }));
    assert!(!app.settings.tutorial_completed);
  }
}

#[test]
fn tutorial_mission_counts_down_ten_minutes() {
  let mut app = app();
  assert!(app.start_tutorial(false));
  let mission = app.mission().unwrap();
  assert!(mission.is_tutorial());
  let limit = mission
    .config()
    .time_limit
    .expect("tutorial has a time limit");
  assert_eq!(limit, Duration::from_secs(600));
  assert_eq!(mission.time_remaining(Instant::now()), Some(limit));
}

fn config(target_count: usize, attempt_budget: Option<usize>) -> MissionConfig {
  MissionConfig {
    level: None,
    min: 1,
    max: 10,
    target_count,
    attempt_budget,
    movement: Movement::Still,
    time_limit: None,
    assault: false,
  }
}

fn round(app: &AppState) -> &GameState {
  app.mission().unwrap().round()
}

static HAPTIC_CUES: std::sync::Mutex<Vec<Haptic>> = std::sync::Mutex::new(Vec::new());

fn record_haptic(cue: Haptic) {
  HAPTIC_CUES.lock().unwrap().push(cue);
}

fn take_haptic_cues() -> Vec<Haptic> {
  std::mem::take(&mut *HAPTIC_CUES.lock().unwrap())
}

#[test]
fn haptic_mapping_distinguishes_feedback_and_penalty() {
  assert_eq!(Haptic::for_guess(Feedback::Higher, false), Haptic::Higher);
  assert_eq!(Haptic::for_guess(Feedback::Lower, false), Haptic::Lower);
  assert_eq!(Haptic::for_guess(Feedback::Hit, false), Haptic::Hit);
  assert_eq!(Haptic::for_guess(Feedback::Higher, true), Haptic::Penalty);
  assert_eq!(Haptic::for_guess(Feedback::Lower, true), Haptic::Penalty);
}

#[test]
fn haptic_cues_follow_gameplay_events() {
  let _ = take_haptic_cues();
  let mut won = app();
  won.set_haptic(record_haptic);
  won.start_game(Level::Easy, false);
  let now = Instant::now();
  won.mark_playing_frame(now);
  let secret = round(&won).secret;
  let wrong = if secret == 1 { 2 } else { 1 };
  let missed = if wrong < secret {
    Haptic::Higher
  } else {
    Haptic::Lower
  };
  assert!(won.guess_at(wrong, now).is_some());
  assert_eq!(take_haptic_cues(), vec![missed]);
  assert_eq!(won.guess_at(secret, now), Some(Feedback::Hit));
  assert_eq!(take_haptic_cues(), vec![Haptic::Hit]);
  won.advance_mission(now, true);
  assert_eq!(won.outcome(), Some(Outcome::Won));
  assert_eq!(take_haptic_cues(), vec![Haptic::Win]);

  let mut lost = app();
  lost.set_haptic(record_haptic);
  lost.start_mission(config(1, Some(1)), false);
  let now = Instant::now();
  lost.mark_playing_frame(now);
  let secret = round(&lost).secret;
  let wrong = if secret == 1 { 2 } else { 1 };
  assert!(lost.guess_at(wrong, now).is_some());
  assert_eq!(lost.outcome(), Some(Outcome::AttemptsExhausted));
  assert_eq!(take_haptic_cues(), vec![Haptic::Loss]);
}

#[test]
fn vibration_toggle_persists_independently_of_audio() {
  let dir = std::env::temp_dir().join(format!("guess-game-sonar-vibration-{}", std::process::id()));
  let _ = std::fs::remove_dir_all(&dir);
  let path = dir.join("settings.json");
  let mut app = AppState::with_paths(Screen::Menu { selected: 0 }, Some(path.clone()), None);
  assert!(app.settings.vibration_enabled);
  assert!(app.settings.audio_enabled);

  app.toggle_vibration_setting();
  let saved = Settings::load(&path);
  assert!(!saved.vibration_enabled);
  assert!(saved.audio_enabled);

  app.settings.audio_enabled = false;
  app.toggle_vibration_setting();
  let saved = Settings::load(&path);
  assert!(saved.vibration_enabled);
  assert!(!saved.audio_enabled);
  let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn ambient_track_selection_persists() {
  let dir = std::env::temp_dir().join(format!(
    "skyshield-game-ambient-track-{}",
    std::process::id()
  ));
  let _ = std::fs::remove_dir_all(&dir);
  let path = dir.join("settings.json");
  let mut app = AppState::with_paths(Screen::Menu { selected: 0 }, Some(path.clone()), None);
  assert_eq!(app.settings.ambient_track, AmbientTrack::Original);
  app.set_ambient_track(AmbientTrack::RetroWave);
  assert_eq!(Settings::load(&path).ambient_track, AmbientTrack::RetroWave);
  let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn window_suspension_leaves_audio_activation_to_the_frontend() {
  let mut app = app();
  app.audio_active(true);
  app.set_window_active(false);
  assert!(app.audio_active);
  assert!(app.suspended);
  app.set_window_active(true);
  assert!(app.audio_active);
  assert!(!app.suspended);
}

#[test]
fn gameplay_begins_after_the_transition_and_hits_gate_input() {
  let mut app = app();
  app.start_game(Level::Medium, true);
  let secret = round(&app).secret;
  assert!(app.guess(secret).is_none());
  assert!(app.finish_transition());
  assert!(matches!(app.screen, Screen::Playing));
  assert!(!app.accepts_guesses());
  let now = Instant::now();
  app.mark_playing_frame(now);
  assert!(app.accepts_guesses());
  assert_eq!(app.guess_at(secret, now), Some(Feedback::Hit));
  assert_eq!(app.mission().unwrap().hits(), 1);
  assert!(app.guess_at(secret, now).is_none());
  assert!(app.outcome().is_none());
  app.advance_mission(now + HIT_DURATION - Duration::from_millis(1), false);
  assert_eq!(app.mission().unwrap().target_index(), 0);
  app.advance_mission(now + HIT_DURATION, false);
  let mission = app.mission().unwrap();
  assert_eq!(mission.target_index(), 1);
  assert_eq!(mission.history().len(), 1);
  assert_eq!(mission.round().attempts, 0);
  assert_eq!(
    mission.attempts_remaining(),
    mission.config().attempt_budget.map(|budget| budget - 1)
  );
  assert!(app.accepts_guesses());
}

#[test]
fn saves_only_completed_missions_and_reset_clears_the_injected_file() {
  let dir = std::env::temp_dir().join(format!("skyshield-game-app-stats-{}", std::process::id()));
  let _ = std::fs::remove_dir_all(&dir);
  let path = dir.join("missions.json");
  let mut app = AppState::with_paths(Screen::Menu { selected: 0 }, None, Some(path.clone()));
  app.start_game(Level::Easy, false);
  let now = Instant::now();
  app.mark_playing_frame(now);
  assert_eq!(app.guess_at(round(&app).secret, now), Some(Feedback::Hit));
  assert!(!path.exists());
  app.advance_mission(now, true);
  assert_eq!(app.outcome(), Some(Outcome::Won));
  app.advance_mission(now + HIT_DURATION, true);
  let totals = MissionStats::load(&path).totals(Some(Level::Easy.stat_key()));
  assert_eq!((totals.won, totals.lost, totals.hits), (1, 0, 1));
  assert_eq!(totals.best_attempts, Some(1));

  app.reset_stats();
  app.advance_mission(now, true);
  assert_eq!(app.stats.totals(None).completed(), 0);
  assert_eq!(MissionStats::load(&path).totals(None).completed(), 0);
  let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn reset_stats_explicitly_replaces_a_file_after_a_failed_load() {
  let dir = std::env::temp_dir().join(format!(
    "guess-game-sonar-reset-blocked-{}",
    std::process::id()
  ));
  let _ = std::fs::remove_dir_all(&dir);
  std::fs::create_dir_all(&dir).unwrap();
  let path = dir.join("missions.json");
  std::fs::write(&path, "broken").unwrap();
  std::fs::create_dir(path.with_extension("json.corrupt")).unwrap();
  let mut app = AppState::with_paths(Screen::Menu { selected: 0 }, None, Some(path.clone()));
  app.save_stats();
  assert_eq!(std::fs::read_to_string(&path).unwrap(), "broken");
  app.reset_stats();
  assert_eq!(MissionStats::load(&path).totals(None).completed(), 0);
  let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_hit_on_the_last_try_can_end_in_a_mission_loss() {
  let mut app = app();
  app.start_mission(config(2, Some(1)), false);
  let now = Instant::now();
  app.mark_playing_frame(now);
  assert_eq!(app.guess_at(round(&app).secret, now), Some(Feedback::Hit));
  assert!(round(&app).won());
  assert_eq!(app.outcome(), None);
  app.advance_mission(now, true);
  assert_eq!(app.outcome(), Some(Outcome::AttemptsExhausted));
  let totals = app.stats.totals(None);
  assert_eq!((totals.won, totals.lost, totals.hits), (0, 1, 1));
}

#[test]
fn hit_feedback_preserves_progress_across_overlapping_pauses() {
  for level in [Level::Medium, Level::Easy] {
    for overlay_first in [true, false] {
      for overlay_closes_first in [true, false] {
        let mut app = app();
        app.start_game(level, false);
        let start = Instant::now() - Duration::from_secs(60);
        app.mark_playing_frame(start);
        assert_eq!(app.guess_at(round(&app).secret, start), Some(Feedback::Hit));
        let first_pause = start + Duration::from_millis(200);
        let second_pause = start + Duration::from_secs(2);
        let first_resume = start + Duration::from_secs(4);
        let last_resume = start + Duration::from_secs(6);
        if overlay_first {
          app.set_mission_overlay_active_at(true, first_pause);
          app.set_window_active_at(false, second_pause);
        } else {
          app.set_window_active_at(false, first_pause);
          app.set_mission_overlay_active_at(true, second_pause);
        }
        assert!((app.hit_progress().unwrap() - 0.4).abs() < 0.001);
        if overlay_closes_first {
          app.set_mission_overlay_active_at(false, first_resume);
        } else {
          app.set_window_active_at(true, first_resume);
        }
        app.advance_mission(first_resume, true);
        assert_eq!(app.mission().unwrap().phase(), Phase::HitFeedback);
        assert!((app.hit_progress().unwrap() - 0.4).abs() < 0.001);
        if overlay_closes_first {
          app.set_window_active_at(true, last_resume);
        } else {
          app.set_mission_overlay_active_at(false, last_resume);
        }
        app.set_mission_overlay_active_at(true, last_resume + Duration::from_millis(100));
        assert!((app.hit_progress().unwrap() - 0.6).abs() < 0.001);
        let final_resume = last_resume + Duration::from_secs(3);
        app.set_mission_overlay_active_at(false, final_resume);
        app.advance_mission(final_resume + Duration::from_millis(199), false);
        assert_eq!(app.mission().unwrap().phase(), Phase::HitFeedback);
        app.advance_mission(final_resume + Duration::from_millis(200), false);
        assert_ne!(app.mission().unwrap().phase(), Phase::HitFeedback);
      }
    }
  }
}

#[test]
fn hit_feedback_progress_survives_settings_and_overlay() {
  let mut app = app();
  app.start_game(Level::Medium, false);
  let start = Instant::now() - Duration::from_millis(200);
  app.mark_playing_frame(start);
  assert_eq!(app.guess_at(round(&app).secret, start), Some(Feedback::Hit));
  app.remember_settings_return();
  app.begin_transition(Screen::Settings, false);
  let paused_at = app.hit_paused_at.unwrap();
  app.phase_started = paused_at - Duration::from_millis(200);
  let paused_progress = app.hit_progress().unwrap();
  assert!((paused_progress - 0.4).abs() < 0.001);
  app.set_mission_overlay_active_at(true, paused_at + Duration::from_secs(1));
  let target = app.take_settings_return(Screen::Menu { selected: 0 });
  app.begin_transition(target, false);
  assert_eq!(app.hit_progress(), Some(paused_progress));
  app.set_window_active_at(false, paused_at + Duration::from_secs(2));
  app.set_mission_overlay_active_at(false, paused_at + Duration::from_secs(3));
  assert_eq!(app.hit_progress(), Some(paused_progress));
  let resumed_at = paused_at + Duration::from_secs(10);
  app.set_window_active_at(true, resumed_at);
  app.advance_mission(resumed_at + Duration::from_millis(299), false);
  assert_eq!(app.mission().unwrap().phase(), Phase::HitFeedback);
  app.advance_mission(resumed_at + Duration::from_millis(300), false);
  assert_ne!(app.mission().unwrap().phase(), Phase::HitFeedback);
}

#[test]
fn mission_overlay_pauses_clock_until_closed_and_window_is_active() {
  let mut app = app();
  let limit = Duration::from_secs(10);
  app.start_mission(
    MissionConfig {
      time_limit: Some(limit),
      ..config(2, None)
    },
    false,
  );
  let now = Instant::now();
  app.mark_playing_frame(now - Duration::from_secs(1));
  let id = app.mission().unwrap().id();
  app.set_mission_overlay_active(true);
  let elapsed = app.mission().unwrap().elapsed(now + limit * 2);
  assert!(elapsed >= Duration::from_secs(1) && elapsed < limit);
  assert!(!app.accepts_guesses());
  assert!(!app.mission_needs_start());
  app.advance_mission(now + limit * 2, true);
  app.set_window_active(false);
  app.set_window_active(true);
  app.mark_playing_frame(now + limit * 2);
  assert_eq!(app.mission().unwrap().elapsed(now + limit * 2), elapsed);
  assert_eq!(app.outcome(), None);
  app.set_window_active(false);
  app.set_mission_overlay_active(false);
  assert!(!app.mission().unwrap().is_running());
  app.set_window_active(true);
  assert!(app.accepts_guesses());
  assert_eq!(app.mission().unwrap().id(), id);
  app.advance_mission(Instant::now() + limit * 2, true);
  assert_eq!(app.outcome(), Some(Outcome::TimeExpired));
}

#[test]
fn closing_mission_overlay_preserves_settings_pause_and_first_frame() {
  let mut app = app();
  app.start_game(Level::Medium, false);
  app.set_mission_overlay_active(true);
  app.mark_playing_frame(Instant::now());
  app.set_mission_overlay_active(false);
  assert!(!app.mission().unwrap().is_running());
  assert!(app.mission_needs_start());
  app.mark_playing_frame(Instant::now());
  assert!(app.mission().unwrap().is_running());
  app.remember_settings_return();
  app.begin_transition(Screen::Settings, false);
  app.set_mission_overlay_active(true);
  app.set_mission_overlay_active(false);
  assert!(!app.mission().unwrap().is_running());
  let target = app.take_settings_return(Screen::Menu { selected: 0 });
  app.begin_transition(target, false);
  assert!(app.mission().unwrap().is_running());
}

#[test]
fn settings_suspend_the_clock_and_restore_the_same_mission() {
  let mut app = app();
  let limit = Duration::from_secs(10);
  app.start_mission(
    MissionConfig {
      time_limit: Some(limit),
      ..config(2, None)
    },
    false,
  );
  app.mark_playing_frame(Instant::now());
  let id = app.mission().unwrap().id();
  app.remember_settings_return();
  app.begin_transition(Screen::Settings, false);
  let far_future = Instant::now() + limit * 2;
  app.advance_mission(far_future, false);
  assert!(app.mission().unwrap().time_remaining(far_future).unwrap() > Duration::ZERO);
  assert_eq!(app.outcome(), None);
  let target = app.take_settings_return(Screen::Menu { selected: 0 });
  app.begin_transition(target, false);
  assert_eq!(app.mission().unwrap().id(), id);
  app.advance_mission(far_future, true);
  assert_eq!(app.outcome(), Some(Outcome::TimeExpired));
  assert_eq!(app.stats.totals(None).lost, 1);
}

#[test]
fn leaves_an_abandoned_mission_out_of_stats_and_replays_the_custom_setup() {
  let mut app = app();
  let target = app.custom_setup_target().unwrap();
  app.begin_transition(target, false);
  for _ in 0..99 {
    app.step_custom(CustomField::Min, Step::Up);
  }
  for _ in 0..10 {
    app.step_custom(CustomField::Attempts, Step::Down);
  }
  app.step_custom(CustomField::Targets, Step::Up);
  app.step_custom(CustomField::Movement, Step::Down);
  app.step_custom(CustomField::TimeLimit, Step::Up);
  app.start_custom_game();
  assert_eq!(round(&app).current_buttons(), &[100]);
  let id = app.mission().unwrap().id();
  app.replay();
  let mission = app.mission().unwrap();
  assert_ne!(mission.id(), id);
  let config = mission.config();
  assert_eq!(config.stat_key(), crate::game::CUSTOM_KEY);
  assert_eq!(
    (config.min, config.max, config.attempt_budget),
    (100, 100, None)
  );
  assert_eq!(config.target_count, 2);
  assert_eq!(config.movement, Movement::Continuous);
  assert_eq!(config.time_limit, Some(Duration::from_secs(5)));
  app.begin_transition(Screen::Menu { selected: 0 }, false);
  assert!(app.mission().is_none());
  assert_eq!(app.stats.totals(None).completed(), 0);
}

#[test]
fn custom_steppers_respect_bundled_capacity_and_can_turn_off_the_timer() {
  let mut app = app();
  let target = app.custom_setup_target().unwrap();
  app.begin_transition(target, false);
  let capacity = MissionLimits::bundled().target_capacity();
  for _ in 0..=capacity {
    app.step_custom(CustomField::Targets, Step::Up);
  }
  for _ in 0..100 {
    app.step_custom(CustomField::Max, Step::Down);
  }
  app.step_custom(CustomField::TimeLimit, Step::Up);
  app.step_custom(CustomField::TimeLimit, Step::Down);
  app.step_custom(CustomField::TimeLimit, Step::Down);
  app.step_custom(CustomField::Movement, Step::Up);
  app.step_custom(CustomField::Movement, Step::Up);
  app.start_custom_game();
  let config = app.mission().unwrap().config();
  assert_eq!(config.target_count, capacity);
  assert_eq!((config.min, config.max), (1, 1));
  assert_eq!(config.time_limit, None);
  assert_eq!(config.movement, Movement::OnMiss);
}

#[test]
fn rapid_guesses_continue_from_the_displayed_range_and_repeats_cost_attempts() {
  let mut app = app();
  app.mission =
    Some(MissionState::seeded(config(1, None), MissionLimits::default(), 1, 2).unwrap());
  app.begin_transition(Screen::Playing, false);
  let now = Instant::now();
  app.mark_playing_frame(now);
  let secret = round(&app).secret;
  let (first, second) = if secret >= 3 { (1, 2) } else { (10, 9) };
  assert!(app.guess_at(first, now).is_some());
  assert!(app.guess_at(0, now).is_none());
  let displayed = app.range_track(round(&app), Some(0.25));
  let next = now + GUESS_EFFECT_DURATION / 4;
  assert!(app.guess_at(second, next).is_some());
  assert_eq!(app.range_track(round(&app), Some(0.0)), displayed);
  assert_eq!(app.mission().unwrap().attempts_spent(), 2);
}

#[test]
fn panel_transitions_reverse_on_back_and_settle_at_the_destination() {
  let transition = |target| Transition {
    started: Instant::now() - PANEL_DURATION,
    target,
    first_frame_rendered: true,
  };
  let menu = Screen::Menu { selected: 0 };
  let stats = transition(Screen::Stats);
  assert_eq!(stats.panel_frame(&menu, Duration::ZERO), Some((1.0, 0.0)));
  assert_eq!(
    stats.panel_frame(&menu, PANEL_DURATION / 2),
    Some((1.0, 0.5))
  );
  assert!(stats.is_finished(&menu));
  assert_eq!(
    transition(Screen::Settings).panel_frame(&Screen::Stats, PANEL_DURATION),
    Some((1.0, 1.0))
  );
  assert_eq!(
    stats.panel_frame(&Screen::Settings, PANEL_DURATION * 2),
    Some((-1.0, 1.0))
  );
  let custom = transition(Screen::CustomSetup(config(1, None)));
  assert_eq!(custom.panel_frame(&menu, Duration::ZERO), Some((1.0, 0.0)));
  assert_eq!(
    custom.panel_frame(&menu, PANEL_DURATION / 2),
    Some((1.0, 0.5))
  );
  let back = transition(menu);
  assert_eq!(
    back.panel_frame(&Screen::Stats, Duration::ZERO),
    Some((-1.0, 0.0))
  );
  assert_eq!(
    back.panel_frame(&Screen::CustomSetup(config(1, None)), Duration::ZERO),
    Some((-1.0, 0.0))
  );
  assert!(
    back
      .panel_frame(&Screen::Menu { selected: 0 }, Duration::ZERO)
      .is_none()
  );
}

#[test]
fn transition_clock_starts_after_first_rendered_frame() {
  let mut trans = Transition {
    started: Instant::now() - PANEL_DURATION * 2,
    target: Screen::Stats,
    first_frame_rendered: false,
  };
  let menu = Screen::Menu { selected: 0 };
  assert_eq!(trans.elapsed(), Duration::ZERO);
  assert_eq!(trans.panel_motion(&menu), Some((1.0, 0.0)));
  assert!(!trans.is_finished(&menu));

  trans.mark_rendered(Instant::now());
  assert!(trans.first_frame_rendered);
  assert!(trans.elapsed() < PANEL_DURATION);
}

#[test]
fn menu_playing_morph_restores_the_base_version_timing() {
  assert_eq!(MORPH_DURATION, Duration::from_millis(600));
  let menu = Screen::Menu { selected: 0 };
  let to_game = Transition {
    started: Instant::now(),
    target: Screen::Playing,
    first_frame_rendered: true,
  };
  let to_menu = Transition {
    started: Instant::now(),
    target: Screen::Menu { selected: 0 },
    first_frame_rendered: true,
  };
  assert!(to_game.is_morph(&menu));
  assert!(to_menu.is_morph(&Screen::Playing));
  assert!(!to_game.is_morph(&Screen::Stats));
}

#[test]
fn custom_setup_opens_with_the_shared_panel_transition() {
  let mut app = app();
  let target = app.custom_setup_target().unwrap();
  app.begin_transition(target, true);
  assert!(matches!(app.screen, Screen::Menu { .. }));
  let transition = app.transition.as_ref().unwrap();
  assert!(matches!(transition.target, Screen::CustomSetup(_)));
  assert!(app.finish_transition());
  assert!(matches!(app.screen, Screen::CustomSetup(_)));
}

#[test]
fn settings_return_keeps_current_screen_for_the_transition() {
  let mut app = app();
  app.screen = Screen::Stats;
  app.remember_settings_return();
  // The screen must not change yet: the transition animates from it.
  assert!(matches!(app.screen, Screen::Stats));
  assert!(matches!(app.settings_return, Some(Screen::Stats)));
  assert!(matches!(
    app.take_settings_return(Screen::Menu { selected: 0 }),
    Screen::Stats
  ));
  assert!(app.settings_return.is_none());
}

#[test]
fn a_timed_mission_starts_on_the_first_played_frame_and_can_be_replayed() {
  let mut app = app();
  let limit = Duration::from_secs(5);
  app.start_mission(
    MissionConfig {
      time_limit: Some(limit),
      ..config(1, None)
    },
    false,
  );
  assert!(matches!(app.screen, Screen::Playing));
  let frame = Instant::now();
  assert!(!app.accepts_guesses());
  assert_eq!(
    app.mission().unwrap().elapsed(frame + limit),
    Duration::ZERO
  );
  app.mark_playing_frame(frame);
  assert!(app.accepts_guesses());
  app.advance_mission(frame + limit, true);
  assert_eq!(app.outcome(), Some(Outcome::TimeExpired));
  app.replay();
  assert!(app.finish_transition());
  assert!(matches!(app.screen, Screen::Playing));
  assert!(!app.accepts_guesses());
  app.mark_playing_frame(frame + limit);
  assert!(app.accepts_guesses());
  assert_eq!(app.outcome(), None);
  app.begin_transition(Screen::Menu { selected: 0 }, false);
  assert!(app.mission().is_none());
  assert_eq!(app.stats.totals(None).completed(), 1);
}

#[test]
fn a_mission_selected_while_inactive_starts_on_activation() {
  let mut app = app();
  app.set_window_active(false);
  app.start_game(Level::Easy, false);
  assert!(!app.accepts_guesses());
  assert_eq!(
    app.mission().unwrap().elapsed(Instant::now()),
    Duration::ZERO
  );
  app.mark_playing_frame(Instant::now());
  assert!(!app.accepts_guesses());
  app.set_window_active(true);
  assert!(app.accepts_guesses());
}

#[test]
fn inactive_time_does_not_count_toward_the_mission_clock() {
  let mut app = app();
  let limit = Duration::from_secs(5);
  app.start_mission(
    MissionConfig {
      time_limit: Some(limit),
      ..config(1, None)
    },
    false,
  );
  let now = Instant::now();
  app.mark_playing_frame(now - Duration::from_secs(1));
  app.set_window_active(false);
  assert!(!app.mission().unwrap().is_running());
  assert!(!app.accepts_guesses());
  let paused = app.mission().unwrap().elapsed(now + limit * 2);
  assert!(paused >= Duration::from_secs(1));
  assert!(paused < limit);
  app.advance_mission(now + limit * 2, true);
  assert_eq!(app.mission().unwrap().elapsed(now + limit * 2), paused);
  app.set_window_active(true);
  assert!(app.accepts_guesses());
  app.advance_mission(Instant::now() + limit, true);
  assert_eq!(app.outcome(), Some(Outcome::TimeExpired));
  assert_eq!(app.stats.totals(None).completed(), 1);
}

#[test]
fn splash_fade_eases_in_and_out_over_the_transition() {
  assert_eq!(Transition::splash_fade_at(Duration::ZERO), 0.0);
  assert_eq!(
    Transition::splash_fade_at(SPLASH_FLIGHT_DURATION / 4),
    0.15625
  );
  assert_eq!(Transition::splash_fade_at(SPLASH_FLIGHT_DURATION / 2), 0.5);
  assert_eq!(Transition::splash_fade_at(SPLASH_FLIGHT_DURATION), 1.0);
  assert_eq!(Transition::splash_fade_at(SPLASH_FLIGHT_DURATION * 2), 1.0);
}

#[test]
fn splash_reveals_rows_only_after_the_logo_arrives() {
  assert_eq!(
    Transition::splash_reveal_at(SPLASH_FLIGHT_DURATION, 0),
    (0.0, 0.0)
  );
  assert_eq!(
    Transition::splash_reveal_at(SPLASH_FLIGHT_DURATION + SPLASH_ROW_DURATION, 0),
    (1.0, 0.0)
  );
  assert_eq!(
    Transition::splash_reveal_at(SPLASH_FADE_DURATION, 3),
    (1.0, 1.0)
  );
  assert!(SPLASH_FADE_DURATION >= SPLASH_FLIGHT_DURATION + SPLASH_ROW_DURATION * 5);
}

#[test]
fn splash_waits_for_the_first_frame_and_resources() {
  assert_eq!(SPLASH_DURATION, Duration::from_millis(1500));
  let frame = Instant::now();
  let end = frame + SPLASH_DURATION;
  assert!(!splash_ready(None, end, true, true));
  assert!(!splash_ready(Some(frame), end, false, false));
  assert!(!splash_ready(
    Some(frame),
    end - Duration::from_millis(1),
    true,
    false
  ));
  assert!(splash_ready(Some(frame), end, true, false));
  assert!(splash_ready(Some(frame), frame, true, true));
}

#[test]
fn assault_impact_reports_result_progress() {
  let mut app = app();
  app.start_assault(false);
  let now = Instant::now();
  app.mark_playing_frame(now);
  for step in 0..4 {
    let secret = app.mission().unwrap().round().secret;
    let guess = *round(&app)
      .current_buttons()
      .iter()
      .find(|&&n| n != secret)
      .unwrap();
    app.guess_at(guess, now + Duration::from_secs(step));
  }
  assert_eq!(app.outcome(), Some(Outcome::Impact));
  assert!(app.result_progress().is_some());
}
