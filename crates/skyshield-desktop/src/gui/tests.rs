use super::{
  AppState, AppearancePref, Bounds, Context, CustomField, GuessFlight, GuiPalette, Instant, Lang,
  Level, MissionConfig, PaletteTransition, Rc, RefCell, Screen, ScrollHandle, SkyShieldApp, Step,
  Theme, ThemePref, Transition, Window, content_in_anim, content_in_anim_for, content_in_progress,
  content_out_anim, content_out_anim_for, content_out_progress, ease_in_out, key_bindings,
  key_to_easy_number, settings,
};
use gpui::{
  AppContext, KeyDownEvent, Keystroke, TestAppContext, VisualTestContext, point, px, size,
};
use skyshield_core::game::mission::Movement;
use std::path::PathBuf;
use std::time::Duration;

fn temp_paths(name: &str) -> (PathBuf, PathBuf, PathBuf) {
  let dir = std::env::temp_dir().join(format!("skyshield-game-{name}-{}", std::process::id()));
  let _ = std::fs::remove_dir_all(&dir);
  (dir.join("settings.json"), dir.join("missions.json"), dir)
}

fn build(mut app: AppState, window: &mut Window, cx: &mut Context<SkyShieldApp>) -> SkyShieldApp {
  app.settings.tutorial_completed = true;
  SkyShieldApp::sync_appearance(app.settings.appearance, window, cx);
  let palette = GuiPalette::for_theme(
    app.settings.theme.unwrap_or_default(),
    Theme::global(cx).is_dark(),
  );
  let language_picker = SkyShieldApp::language_picker(app.settings.language, window, cx);
  let ambient_track_picker =
    SkyShieldApp::ambient_track_picker(app.settings.ambient_track, window, cx);
  let custom_config = settings::custom_config(&app);
  let movement_picker = SkyShieldApp::movement_picker(custom_config, window, cx);
  let time_slider = SkyShieldApp::time_slider(
    custom_config.time_limit.map_or(0, |limit| limit.as_secs()),
    cx,
  );
  let volume_sliders = SkyShieldApp::volume_sliders(&app, cx);
  let code_input =
    cx.new(|cx| gpui_kit::base::input::InputState::new(window, cx).placeholder("XXXX-XXXX-XXXX"));
  SkyShieldApp {
    volume_sliders,
    app,
    feedback: None,
    loading: false,
    splash_frame: None,
    menu_frame: None,
    toast_scheduled: None,
    toasts: skyshield_components::toast::ToastQueue::new(),
    dev_screen: skyshield_components::dev_screen::DevScreenState::default(),
    initial_level: None,
    initial_daily: false,
    initial_seed: None,
    code_input,
    code_error: None,
    daily_done_modal: false,
    copied_at: None,
    palette,
    palette_transition: None,
    language_picker,
    ambient_track_picker,
    movement_picker,
    time_slider,
    confirm_stats_reset: false,
    profile_form: None,
    leaderboard: Default::default(),
    focus_handle: cx.focus_handle(),
    hint_trigger_focus: cx.focus_handle().tab_stop(true),
    hint_menu_focus: cx.focus_handle().tab_stop(true),
    win_selected: 0,
    confirm_quit: false,
    flight: None,
    menu_scroll: ScrollHandle::new(),
    playing_scroll: ScrollHandle::new(),
    candidate_selected: None,
    candidate_numbers: Rc::new(RefCell::new(Vec::new())),
    candidate_bounds: Rc::new(RefCell::new(Vec::new())),
    chip_numbers: Rc::new(RefCell::new(Vec::new())),
    chip_bounds: Rc::new(RefCell::new(Vec::new())),
    radar_bounds: Rc::new(RefCell::new(None)),
    hint_bounds: Rc::new(RefCell::new(None)),
    back_bounds: Rc::new(RefCell::new(None)),
    attempt_bounds: Rc::new(RefCell::new(None)),
    countdown_bounds: Rc::new(RefCell::new(None)),
    numberline_bounds: Rc::new(RefCell::new(None)),
    candidates_bounds: Rc::new(RefCell::new(None)),
  }
}

fn open(
  cx: &mut TestAppContext,
  screen: Screen,
  name: &str,
) -> (gpui::WindowHandle<SkyShieldApp>, PathBuf, PathBuf, PathBuf) {
  let (settings, stats, dir) = temp_paths(name);
  let window = cx.open_window(size(px(466.0), px(912.0)), |window, cx| {
    let app = AppState::with_paths(screen, Some(settings.clone()), Some(stats.clone()));
    build(app, window, cx)
  });
  (window, settings, stats, dir)
}

#[gpui::test]
fn feedback_badge_preserves_an_unsaved_draft_on_escape(cx: &mut TestAppContext) {
  if skyshield_core::feedback::configured_endpoint(Some(
    skyshield_core::feedback::FEEDBACK_ENDPOINT,
  ))
  .is_none()
  {
    return;
  }
  cx.update(|cx| {
    gpui_kit::init(cx);
    cx.set_reduce_motion(true);
  });
  let (settings, stats, dir) = temp_paths("desktop-feedback-interaction");
  let mut host = None;
  let (_, visual) = cx.add_window_view(|window, cx| {
    let view = cx.new(|cx| {
      build(
        AppState::with_paths(Screen::Menu { selected: 0 }, Some(settings), Some(stats)),
        window,
        cx,
      )
    });
    host = Some(view.clone());
    gpui_kit::component::Root::new(view, window, cx)
  });
  let host = host.unwrap();
  visual.simulate_resize(size(px(800.0), px(900.0)));
  visual.update(|window, cx| window.draw(cx).clear(cx));
  let badge = visual
    .debug_bounds("home-bug-link")
    .expect("feedback badge");
  visual.simulate_click(badge.center(), gpui::Modifiers::default());
  visual.update(|window, cx| window.draw(cx).clear(cx));
  visual.simulate_keystrokes("escape");
  visual.update(|window, cx| {
    window.draw(cx).clear(cx);
    assert!(host.read(cx).feedback.is_none());
    assert!(host.read(cx).focus_handle.is_focused(window));
  });
  visual.simulate_click(badge.center(), gpui::Modifiers::default());
  visual.update(|window, cx| window.draw(cx).clear(cx));
  let message = visual
    .debug_bounds("feedback-message")
    .expect("feedback screen");
  visual.simulate_click(message.center(), gpui::Modifiers::default());
  visual.simulate_input("unsaved draft");
  visual.simulate_keystrokes("escape");
  visual.update(|window, cx| {
    window.draw(cx).clear(cx);
    assert!(host.read(cx).feedback.is_some());
  });
  assert!(visual.debug_bounds("feedback-discard-confirm").is_some());
  visual.simulate_keystrokes("escape");
  visual.update(|window, cx| {
    window.draw(cx).clear(cx);
    assert!(host.read(cx).feedback.is_some());
  });
  assert!(visual.debug_bounds("feedback-discard-confirm").is_none());
  visual.simulate_keystrokes("escape");
  visual.update(|window, cx| window.draw(cx).clear(cx));
  let discard = visual.debug_bounds("feedback-discard-confirm").unwrap();
  visual.simulate_click(discard.center(), gpui::Modifiers::default());
  visual.update(|_, cx| {
    assert!(host.read(cx).feedback.is_none());
    assert!(matches!(host.read(cx).app.screen, Screen::Menu { .. }));
  });
  let _ = std::fs::remove_dir_all(dir);
}

#[gpui::test]
fn feedback_close_restores_the_previous_screen(cx: &mut TestAppContext) {
  cx.update(gpui_kit::init);
  let (window, _, _, dir) = open(cx, Screen::Stats, "desktop-feedback-route");
  window
    .update(cx, |game, window, cx| {
      game.app.set_window_active(true);
      game.app.start_game(Level::Medium, false);
      game.app.mark_playing_frame(Instant::now());
      assert!(game.app.mission().unwrap().is_running());
      game.open_feedback(window, cx);
      if skyshield_core::feedback::configured_endpoint(Some(
        skyshield_core::feedback::FEEDBACK_ENDPOINT,
      ))
      .is_some()
      {
        assert!(game.feedback.is_some());
        assert!(!game.app.mission().unwrap().is_running());
        game.handle_key(&key_event("escape"), window, cx);
        assert!(game.feedback.is_some());
      } else {
        assert!(game.feedback.is_none());
        assert!(game.app.mission().unwrap().is_running());
      }
    })
    .unwrap();
  cx.run_until_parked();
  window
    .update(cx, |game, _, _| {
      assert!(game.feedback.is_none());
      assert!(matches!(game.app.screen, Screen::Playing));
      assert!(game.app.mission().unwrap().is_running());
    })
    .unwrap();
  let _ = std::fs::remove_dir_all(dir);
}

#[gpui::test]
fn radar_morph_uses_home_and_gameplay_scroll_offsets(cx: &mut TestAppContext) {
  cx.update(gpui_kit::init);
  let (window, _, _, dir) = open(cx, Screen::Menu { selected: 0 }, "desktop-morph-scroll");
  window
    .update(cx, |game, _, _| {
      assert_eq!(game.morph_scroll_offsets(), (0.0, 0.0));
      game.menu_scroll.set_offset(point(px(0.0), px(-30.0)));
      game.playing_scroll.set_offset(point(px(0.0), px(-72.0)));
      assert_eq!(game.morph_scroll_offsets(), (-30.0, -72.0));
    })
    .unwrap();
  let _ = std::fs::remove_dir_all(dir);
}

#[gpui::test]
fn home_links_stay_below_the_scrolling_menu(cx: &mut TestAppContext) {
  cx.update(gpui_kit::init);
  let (settings, stats, dir) = temp_paths("desktop-home-footer");
  let window = cx.open_window(size(px(393.0), px(500.0)), |window, cx| {
    build(
      AppState::with_paths(Screen::Menu { selected: 0 }, Some(settings), Some(stats)),
      window,
      cx,
    )
  });
  let mut visual = VisualTestContext::from_window(*window, cx);
  draw(&mut visual);
  let scroll = visual.debug_bounds("home-scroll").expect("scroll area");
  let footer = visual
    .debug_bounds("home-links-footer")
    .expect("links footer");
  assert!(scroll.bottom() <= footer.top());
  window
    .update(cx, |game, _, cx| {
      game.menu_scroll.set_offset(point(px(0.0), px(-150.0)));
      cx.notify();
    })
    .unwrap();
  draw(&mut visual);
  assert_eq!(visual.debug_bounds("home-links-footer"), Some(footer));
  let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn last_achievement_clears_version_badge_at_scroll_bottom() {
  skyshield_locales::run_isolated_test!(
    last_achievement_clears_version_badge_at_scroll_bottom_isolated
  );
}

#[gpui::test]
#[ignore = "run in its own process by the wrapper above"]
fn last_achievement_clears_version_badge_at_scroll_bottom_isolated(cx: &mut TestAppContext) {
  cx.update(gpui_kit::init);
  let original_locale = rust_i18n::locale();
  for locale in ["en", "uk", "fr", "es", "pl"] {
    rust_i18n::set_locale(locale);
    let window = cx.open_window(size(px(393.0), px(500.0)), |window, cx| {
      let mut view = build(
        AppState::with_paths(Screen::Profile, None, None),
        window,
        cx,
      );
      view.profile_form =
        Some(skyshield_components::screens::profile::ProfileFormState::new(window, cx));
      view
    });
    let mut visual = VisualTestContext::from_window(*window, cx);
    draw(&mut visual);
    let initial = visual
      .debug_bounds("achievement-cell-game_launched_100")
      .unwrap();
    let scroll = gpui::ScrollEvent {
      position: point(px(180.0), px(250.0)),
      delta: gpui::ScrollDelta::Pixels(point(px(0.0), px(-10000.0))),
      modifiers: Default::default(),
      touch_phase: gpui::TouchPhase::Moved,
      source: gpui::ScrollSource::Pointer,
    };
    visual.simulate_event(scroll.clone());
    draw(&mut visual);
    let last = visual
      .debug_bounds("achievement-cell-game_launched_100")
      .unwrap();
    assert!(last.top() < initial.top(), "{locale}: did not scroll");
    visual.simulate_event(scroll);
    draw(&mut visual);
    assert_eq!(
      visual.debug_bounds("achievement-cell-game_launched_100"),
      Some(last)
    );
    let badge = visual.debug_bounds("home-bug-link").unwrap();
    assert!(
      last.top() >= px(0.0) && last.bottom() <= badge.top(),
      "{locale}: {last:?} vs {badge:?}"
    );
  }
  rust_i18n::set_locale(&original_locale);
}

fn draw(visual: &mut VisualTestContext) {
  visual.update(|window, cx| {
    let _ = window.draw(cx);
  });
}

fn key_event(key: &'static str) -> KeyDownEvent {
  KeyDownEvent {
    keystroke: Keystroke::parse(key).expect("valid keystroke"),
    is_held: false,
    prefer_character_input: false,
  }
}

#[gpui::test]
fn achievement_notification_is_shown_during_splash_and_transition(cx: &mut TestAppContext) {
  cx.update(gpui_kit::init);
  let (window, _, _, dir) = open(cx, Screen::Splash, "desktop-achievement-splash");
  let mut visual = VisualTestContext::from_window(*window, cx);
  window
    .update(&mut visual, |game, _, cx| {
      game.loading = true;
      for _ in 0..100 {
        game.app.achievements.record_launch();
      }
      cx.notify();
    })
    .unwrap();
  draw(&mut visual);
  window
    .update(&mut visual, |game, _, cx| {
      assert_eq!(
        game.toast_scheduled,
        Some(skyshield_core::achievements::AchievementId::GameLaunched100)
      );
      assert!(matches!(game.app.screen, Screen::Splash));
      game
        .app
        .begin_transition(Screen::Menu { selected: 0 }, true);
      cx.notify();
    })
    .unwrap();
  draw(&mut visual);
  window
    .update(&mut visual, |game, _, _| {
      assert_eq!(
        game.toast_scheduled,
        Some(skyshield_core::achievements::AchievementId::GameLaunched100)
      );
    })
    .unwrap();
  let _ = std::fs::remove_dir_all(dir);
}

#[gpui::test]
fn every_desktop_screen_and_transition_renders(cx: &mut TestAppContext) {
  cx.update(gpui_kit::init);
  let (window, _, _, dir) = open(cx, Screen::Menu { selected: 2 }, "desktop-screens");
  let mut visual = VisualTestContext::from_window(*window, cx);
  draw(&mut visual);

  // Splash with a stale frame jumps straight into the intro transition.
  window
    .update(&mut visual, |game, _, cx| {
      game.app.screen = Screen::Splash;
      game.splash_frame = Some(Instant::now() - Duration::from_secs(10));
      cx.notify();
    })
    .unwrap();
  draw(&mut visual);

  window
    .update(&mut visual, |game, window, cx| {
      game.finish_transition(window, cx);
      game.app.screen = Screen::Stats;
      cx.notify();
    })
    .unwrap();
  draw(&mut visual);

  window
    .update(&mut visual, |game, _, cx| {
      game.app.screen = Screen::CustomSetup(MissionConfig {
        time_limit: Some(Duration::from_secs(30)),
        movement: Movement::Slow,
        ..MissionConfig::preset(Level::Easy)
      });
      cx.notify();
    })
    .unwrap();
  draw(&mut visual);

  window
    .update(&mut visual, |game, _, cx| {
      game.app.screen = Screen::Settings;
      game.app.settings.theme = Some(ThemePref::AbyssArctic);
      cx.notify();
    })
    .unwrap();
  draw(&mut visual);
  draw(&mut visual);

  window
    .update(&mut visual, |game, _, cx| {
      game.confirm_quit = true;
      cx.notify();
    })
    .unwrap();
  draw(&mut visual);

  window
    .update(&mut visual, |game, _, cx| {
      game.confirm_quit = false;
      game.confirm_stats_reset = true;
      game.app.screen = Screen::Stats;
      cx.notify();
    })
    .unwrap();
  draw(&mut visual);

  // Panel transitions: menu -> settings, menu -> custom, menu -> stats.
  for target in [
    Screen::Settings,
    Screen::CustomSetup(MissionConfig {
      attempt_budget: Some(5),
      ..MissionConfig::preset(Level::Easy)
    }),
    Screen::Stats,
  ] {
    window
      .update(&mut visual, |game, window, cx| {
        game.confirm_stats_reset = false;
        game.app.screen = Screen::Menu { selected: 0 };
        game.begin_transition(target.clone(), window, cx);
      })
      .unwrap();
    draw(&mut visual);
  }
  window
    .update(&mut visual, |game, window, cx| {
      game.finish_transition(window, cx);
      game.app.screen = Screen::Menu { selected: 1 };
      game.app.transition = Some(Transition {
        started: Instant::now() - Duration::from_secs(10),
        target: Screen::Playing,
        first_frame_rendered: true,
      });
      game.palette_transition = Some(PaletteTransition {
        from: game.palette,
        target: GuiPalette::new(true),
        started: Instant::now() - Duration::from_secs(1),
      });
    })
    .unwrap();
  draw(&mut visual);

  let _ = std::fs::remove_dir_all(dir);
}

#[gpui::test]
fn help_keyboard_opens_and_escape_restores_focus_without_consuming_hint(cx: &mut TestAppContext) {
  cx.update(|cx| {
    gpui_kit::init(cx);
    cx.set_reduce_motion(true);
  });
  let (window, _, _, dir) = open(cx, Screen::Menu { selected: 0 }, "desktop-help-keys");
  let mut visual = VisualTestContext::from_window(*window, cx);
  window
    .update(&mut visual, |game, window, cx| {
      game.start_game(Level::Medium, window, cx);
      game.finish_transition(window, cx);
      game.app.mark_playing_frame(Instant::now());
      window.focus(&game.focus_handle, cx);
      cx.notify();
    })
    .unwrap();
  draw(&mut visual);
  visual.simulate_keystrokes("h");
  draw(&mut visual);
  window
    .update(&mut visual, |game, window, cx| {
      assert!(game.app.hint_menu_open());
      assert!(game.hint_menu_focus.is_focused(window));
      game.open_settings(window, cx);
      assert!(matches!(game.app.screen, Screen::Playing));
      assert!(game.app.transition.is_none());
    })
    .unwrap();
  visual.simulate_keystrokes("escape");
  draw(&mut visual);
  window
    .update(&mut visual, |game, window, cx| {
      assert!(!game.app.hint_menu_open());
      assert!(game.app.mission().unwrap().hint().is_none());
      assert!(game.hint_trigger_focus.is_focused(window));
      game.confirm_quit = true;
      cx.notify();
    })
    .unwrap();
  visual.simulate_keystrokes("h");
  window
    .update(&mut visual, |game, _, _| {
      assert!(game.confirm_quit);
      assert!(!game.app.hint_menu_open());
    })
    .unwrap();
  let _ = std::fs::remove_dir_all(dir);
}

#[gpui::test]
fn gameplay_renders_guess_states_and_result_modals(cx: &mut TestAppContext) {
  cx.update(gpui_kit::init);
  let (window, _, _, dir) = open(cx, Screen::Menu { selected: 0 }, "desktop-gameplay");
  let mut visual = VisualTestContext::from_window(*window, cx);

  // Menu -> Playing uses the radar morph transition.
  window
    .update(&mut visual, |game, window, cx| {
      game.start_game(Level::Medium, window, cx);
    })
    .unwrap();
  draw(&mut visual);

  window
    .update(&mut visual, |game, window, cx| {
      game.finish_transition(window, cx);
      game.app.mark_playing_frame(Instant::now());
      cx.notify();
    })
    .unwrap();
  draw(&mut visual);
  let help = window
    .update(&mut visual, |game, _, _| {
      game.hint_bounds.borrow().expect("help button bounds")
    })
    .unwrap();
  assert!(f32::from(help.size.width) >= 44.0 && f32::from(help.size.height) >= 44.0);
  window
    .update(&mut visual, |game, _, cx| {
      assert!(game.app.open_hint_menu(Instant::now()));
      cx.notify();
    })
    .unwrap();
  draw(&mut visual);

  window
    .update(&mut visual, |game, _, cx| {
      game.app.close_hint_menu(Instant::now());
      cx.notify();
    })
    .unwrap();
  draw(&mut visual);

  // >6 guesses show the ellipsis and both direction colours.
  window
    .update(&mut visual, |game, window, cx| {
      for _ in 0..9 {
        let Some(mission) = game.app.mission() else {
          break;
        };
        let state = mission.round();
        let secret = state.secret;
        let Some(number) = state
          .current_buttons()
          .iter()
          .copied()
          .find(|n| *n != secret && !state.guesses.contains(n))
        else {
          break;
        };
        game.guess(number, window, cx);
      }
      game.candidate_selected = Some(2);
      cx.notify();
    })
    .unwrap();
  draw(&mut visual);

  window
    .update(&mut visual, |game, window, cx| {
      let secret = game.app.mission().unwrap().round().secret;
      let bounds = Bounds {
        origin: point(px(10.0), px(10.0)),
        size: size(px(48.0), px(48.0)),
      };
      game.chip_numbers.borrow_mut().push(Some(secret));
      game.chip_bounds.borrow_mut().push(bounds);
      game.flight = Some(GuessFlight {
        number: secret,
        from: bounds,
        to: None,
        started: Some(Instant::now()),
      });
      assert!(game.guess(secret, window, cx));
      cx.notify();
    })
    .unwrap();
  draw(&mut visual);
  draw(&mut visual);

  // Win modal with both selection states.
  window
    .update(&mut visual, |game, _, cx| {
      game.win_selected = 1;
      game.app.advance_mission(Instant::now(), true);
      cx.notify();
    })
    .unwrap();
  draw(&mut visual);
  if !matches!(
    window
      .update(&mut visual, |game, _, _| game.app.screen.clone())
      .unwrap(),
    Screen::Playing
  ) {
    window
      .update(&mut visual, |game, _, cx| {
        game.app.screen = Screen::Playing;
        cx.notify();
      })
      .unwrap();
  }

  // Loss by attempts exhausted in a two-attempt custom mission.
  window
    .update(&mut visual, |game, window, cx| {
      game.app = AppState::with_paths(
        Screen::CustomSetup(MissionConfig {
          level: None,
          min: 1,
          max: 10,
          target_count: 1,
          attempt_budget: Some(2),
          movement: Movement::Still,
          time_limit: None,
          assault: false,
        }),
        None,
        None,
      );
      game.start_custom_game(window, cx);
      game.finish_transition(window, cx);
      game.app.mark_playing_frame(Instant::now());
      for _ in 0..2 {
        let Some(mission) = game.app.mission() else {
          break;
        };
        let state = mission.round();
        let secret = state.secret;
        if let Some(number) = state
          .current_buttons()
          .iter()
          .copied()
          .find(|n| *n != secret)
        {
          game.guess(number, window, cx);
        }
      }
      cx.notify();
    })
    .unwrap();
  draw(&mut visual);

  // Loss by time expiry shows the other reason label.
  window
    .update(&mut visual, |game, window, cx| {
      game.app = AppState::with_paths(
        Screen::CustomSetup(MissionConfig {
          level: None,
          min: 1,
          max: 10,
          target_count: 1,
          attempt_budget: None,
          movement: Movement::Still,
          time_limit: Some(Duration::from_secs(1)),
          assault: false,
        }),
        None,
        None,
      );
      game.start_custom_game(window, cx);
      game.finish_transition(window, cx);
      game.app.mark_playing_frame(Instant::now());
      game
        .app
        .advance_mission(Instant::now() + Duration::from_secs(5), false);
      cx.notify();
    })
    .unwrap();
  draw(&mut visual);

  // Easy game shows digit shortcuts and a win modal.
  window
    .update(&mut visual, |game, window, cx| {
      game.app = AppState::with_paths(Screen::Menu { selected: 0 }, None, None);
      game.app.settings.tutorial_completed = true;
      game.start_game(Level::Easy, window, cx);
      game.finish_transition(window, cx);
      game.app.mark_playing_frame(Instant::now());
      let secret = game.app.mission().unwrap().round().secret;
      game.guess(secret, window, cx);
      game.app.advance_mission(Instant::now(), true);
      cx.notify();
    })
    .unwrap();
  draw(&mut visual);

  let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn keyboard_shortcuts_cover_menu_playing_and_modals() {
  skyshield_locales::run_isolated_test!(keyboard_shortcuts_cover_menu_playing_and_modals_isolated);
}

#[gpui::test]
#[ignore = "run in its own process by the wrapper above"]
fn keyboard_shortcuts_cover_menu_playing_and_modals_isolated(cx: &mut TestAppContext) {
  cx.update(gpui_kit::init);
  let (window, settings, _, dir) = open(cx, Screen::Menu { selected: 0 }, "desktop-keys");
  let mut visual = VisualTestContext::from_window(*window, cx);
  draw(&mut visual);

  let send = |visual: &mut VisualTestContext, key: &'static str| {
    window
      .update(visual, |game, window, cx| {
        game.handle_key(&key_event(key), window, cx);
        cx.notify();
      })
      .unwrap();
  };

  // Splash ignores keys.
  window
    .update(&mut visual, |game, _, cx| {
      game.app.screen = Screen::Splash;
      cx.notify();
    })
    .unwrap();
  send(&mut visual, "enter");

  window
    .update(&mut visual, |game, _, cx| {
      game.app.screen = Screen::Menu { selected: 0 };
      cx.notify();
    })
    .unwrap();
  for key in ["down", "j", "up", "k", "unknown"] {
    send(&mut visual, key);
  }
  send(&mut visual, "enter");
  draw(&mut visual);

  window
    .update(&mut visual, |game, _, cx| {
      game.app.screen = Screen::Menu { selected: 0 };
      cx.notify();
    })
    .unwrap();
  send(&mut visual, "escape");
  send(&mut visual, "escape");
  send(&mut visual, "enter");

  // Playing navigation: replay, candidate move, digit guesses.
  window
    .update(&mut visual, |game, window, cx| {
      game.app = AppState::with_paths(Screen::Menu { selected: 0 }, None, None);
      game.app.settings.tutorial_completed = true;
      game.start_game(Level::Easy, window, cx);
      game.finish_transition(window, cx);
      game.app.mark_playing_frame(Instant::now());
      cx.notify();
    })
    .unwrap();
  send(&mut visual, "r");
  for key in ["left", "right", "up", "down", "enter"] {
    send(&mut visual, key);
  }
  for key in ["1", "2", "9", "0", "5"] {
    send(&mut visual, key);
  }
  draw(&mut visual);

  // Result modal keys.
  window
    .update(&mut visual, |game, window, cx| {
      let secret = game.app.mission().unwrap().round().secret;
      if game.app.accepts_guesses() {
        game.guess(secret, window, cx);
      }
      game.app.advance_mission(Instant::now(), true);
      game.win_selected = 0;
      cx.notify();
    })
    .unwrap();
  send(&mut visual, "enter");
  send(&mut visual, "y");
  window
    .update(&mut visual, |game, window, cx| {
      game.finish_transition(window, cx);
      game.app.mark_playing_frame(Instant::now());
      if let Some(mission) = game.app.mission() {
        let secret = mission.round().secret;
        game.guess(secret, window, cx);
      }
      game.app.advance_mission(Instant::now(), true);
      game.win_selected = 1;
      cx.notify();
    })
    .unwrap();
  send(&mut visual, "enter");
  draw(&mut visual);

  // Escape paths on every screen.
  for screen in [
    Screen::Settings,
    Screen::Stats,
    Screen::CustomSetup(MissionConfig::preset(Level::Easy)),
  ] {
    window
      .update(&mut visual, |game, _, cx| {
        game.app.transition = None;
        game.app.screen = screen.clone();
        cx.notify();
      })
      .unwrap();
    send(&mut visual, "escape");
  }
  window
    .update(&mut visual, |game, _, cx| {
      game.app.transition = None;
      game.app.screen = Screen::Stats;
      game.confirm_stats_reset = true;
      cx.notify();
    })
    .unwrap();
  send(&mut visual, "escape");

  // Settings transitions and appearance changes.
  window
    .update(&mut visual, |game, window, cx| {
      game.app.screen = Screen::Menu { selected: 0 };
      game.open_settings(window, cx);
      game.open_settings(window, cx);
      game.close_settings(window, cx);
      game.set_appearance(AppearancePref::Dark, window, cx);
      game.set_appearance(AppearancePref::Dark, window, cx);
      game.set_appearance(AppearancePref::Auto, window, cx);
      game.set_language(Some(Lang::En), cx);
      game.set_theme(ThemePref::MagmaSolstice, cx);
      cx.notify();
    })
    .unwrap();
  draw(&mut visual);
  assert!(std::fs::metadata(&settings).is_ok() || !settings.exists());
  let _ = std::fs::remove_dir_all(dir);
}

#[gpui::test]
fn settings_and_custom_controls_update_and_render(cx: &mut TestAppContext) {
  cx.update(gpui_kit::init);
  let (window, settings, _, dir) = open(cx, Screen::Settings, "desktop-settings");
  let mut visual = VisualTestContext::from_window(*window, cx);
  draw(&mut visual);

  window
    .update(&mut visual, |game, window, cx| {
      for (music, volume) in [(true, 0.0), (false, 100.0)] {
        let index = usize::from(!music);
        game.volume_sliders[index].update(cx, |slider, cx| {
          slider.set_value(volume, window, cx);
        });
      }
      game.time_slider.update(cx, |slider, cx| {
        slider.set_value(60.0, window, cx);
      });
      let _ = game.ambient_track_picker.read(cx);
      let _ = game.movement_picker.read(cx);
      let _ = game.language_picker.read(cx);
      game.app.toggle_audio_setting(true);
      game.app.toggle_audio_setting(false);
      game.app.settings.reduced_motion = true;
      game.app.persist_settings();
      cx.notify();
    })
    .unwrap();
  draw(&mut visual);

  // Custom setup renders with and without a timer.
  for config in [
    MissionConfig {
      time_limit: None,
      movement: Movement::Still,
      ..MissionConfig::preset(Level::Easy)
    },
    MissionConfig {
      time_limit: Some(Duration::from_secs(45)),
      movement: Movement::OnMiss,
      ..MissionConfig::preset(Level::Easy)
    },
  ] {
    window
      .update(&mut visual, |game, _, cx| {
        game.app.screen = Screen::CustomSetup(config);
        cx.notify();
      })
      .unwrap();
    draw(&mut visual);
  }

  window
    .update(&mut visual, |game, window, cx| {
      game.app.screen = Screen::CustomSetup(MissionConfig::preset(Level::Easy));
      for field in CustomField::ALL {
        game.app.step_custom(field, Step::Up);
        game.app.step_custom(field, Step::Down);
      }
      game.app.set_custom_time_limit(Some(60));
      game.time_slider.update(cx, |slider, cx| {
        slider.set_value(60.0, window, cx);
      });
      game.start_custom_game(window, cx);
      game.finish_transition(window, cx);
      game.app.mark_playing_frame(Instant::now());
      cx.notify();
    })
    .unwrap();
  draw(&mut visual);

  // Stats screen with recorded history exercises the best-hit branch.
  window
    .update(&mut visual, |game, window, cx| {
      game.app = AppState::with_paths(Screen::Menu { selected: 0 }, None, None);
      game.app.settings.tutorial_completed = true;
      game.start_game(Level::Easy, window, cx);
      game.finish_transition(window, cx);
      game.app.mark_playing_frame(Instant::now());
      let secret = game.app.mission().unwrap().round().secret;
      game.guess(secret, window, cx);
      game.app.advance_mission(Instant::now(), true);
      game.app.screen = Screen::Stats;
      cx.notify();
    })
    .unwrap();
  draw(&mut visual);
  assert!(settings.exists());
  let _ = std::fs::remove_dir_all(dir);
}

#[gpui::test]
fn animation_helpers_and_easing_cover_edges(_cx: &mut TestAppContext) {
  for d in [0.0, 0.25, 0.5, 0.75, 1.0] {
    assert!(content_out_progress(d).is_finite());
    assert!(content_in_progress(d).is_finite());
    assert!(ease_in_out(d).is_finite());
  }
  let _ = content_out_anim();
  let _ = content_in_anim();
  assert_eq!(key_bindings().len(), 4);
  let _ = content_in_anim_for(Duration::from_millis(1));
  let _ = content_out_anim_for(Duration::from_millis(1));
  for key in ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "x"] {
    assert!(key_to_easy_number(key).is_some() || key == "x");
  }
}

#[gpui::test]
fn tutorial_flow_renders_offer_spotlight_and_completion(cx: &mut TestAppContext) {
  use skyshield_core::tutorial::TutorialStep;

  cx.update(gpui_kit::init);
  let (window, settings, _, dir) = open(cx, Screen::Menu { selected: 0 }, "desktop-tutorial");
  let mut visual = VisualTestContext::from_window(*window, cx);
  window
    .update(&mut visual, |game, window, cx| {
      game.app.settings.tutorial_completed = false;
      game.start_game(Level::Easy, window, cx);
      cx.notify();
    })
    .unwrap();
  draw(&mut visual);
  window
    .update(&mut visual, |game, _, _| {
      assert!(game.app.tutorial_offer_pending());
      assert!(game.app.mission().is_none());
    })
    .unwrap();
  window
    .update(&mut visual, |game, window, cx| {
      game.accept_tutorial(window, cx);
      game.finish_transition(window, cx);
      cx.notify();
    })
    .unwrap();
  draw(&mut visual);
  for expected in [
    TutorialStep::Radar,
    TutorialStep::Help,
    TutorialStep::Attempts,
    TutorialStep::Countdown,
    TutorialStep::Range,
    TutorialStep::Options,
  ] {
    window
      .update(&mut visual, |game, _, cx| {
        game.app.tutorial_next(Instant::now());
        cx.notify();
      })
      .unwrap();
    draw(&mut visual);
    window
      .update(&mut visual, |game, _, _| {
        assert_eq!(game.app.tutorial_step(), Some(expected));
        match expected {
          TutorialStep::Radar => assert!(game.radar_bounds.borrow().is_some()),
          TutorialStep::Attempts => assert!(game.attempt_bounds.borrow().is_some()),
          TutorialStep::Countdown => assert!(game.countdown_bounds.borrow().is_some()),
          TutorialStep::Range => assert!(game.numberline_bounds.borrow().is_some()),
          TutorialStep::Options => assert!(game.candidates_bounds.borrow().is_some()),
          _ => {}
        }
      })
      .unwrap();
  }
  window
    .update(&mut visual, |game, _, cx| {
      game.app.tutorial_next(Instant::now());
      cx.notify();
    })
    .unwrap();
  draw(&mut visual);
  let now = Instant::now();
  window
    .update(&mut visual, |game, _, _| {
      assert_eq!(game.app.tutorial_step(), Some(TutorialStep::Destroy));
      assert!(game.hint_bounds.borrow().is_some());
      assert_eq!(
        game.app.mission().unwrap().round().current_buttons().len(),
        20
      );
      assert_eq!(game.app.mission().unwrap().config().min, 1);
      assert_eq!(game.app.mission().unwrap().config().max, 30);
      assert_eq!(game.app.mission().unwrap().config().target_count, 2);
      game.app.mark_playing_frame(now);
    })
    .unwrap();
  draw(&mut visual);
  let hint = window
    .update(&mut visual, |game, _, _| game.hint_bounds.borrow().unwrap())
    .unwrap();
  visual.simulate_click(hint.center(), gpui::Modifiers::default());
  draw(&mut visual);
  window
    .update(&mut visual, |game, _, _| assert!(game.app.hint_menu_open()))
    .unwrap();
  let panel = visual
    .debug_bounds("mission-help-panel")
    .expect("hint panel");
  visual.simulate_click(
    gpui::point(panel.center().x, panel.bottom() - px(38.0)),
    gpui::Modifiers::default(),
  );
  draw(&mut visual);
  window
    .update(&mut visual, |game, _, _| {
      assert!(!game.app.hint_menu_open());
      assert_eq!(game.app.mission().unwrap().hint(), None);
      assert_eq!(game.app.tutorial_step(), Some(TutorialStep::Destroy));
    })
    .unwrap();
  let now = Instant::now();
  window
    .update(&mut visual, |game, o, cx| {
      let secret = game.app.mission().unwrap().round().secret;
      assert!(game.guess(secret, o, cx));
      game.app.advance_mission(now, true);
      assert_eq!(game.app.tutorial_step(), Some(TutorialStep::SecondTarget));
      cx.notify();
    })
    .unwrap();
  draw(&mut visual);
  assert!(visual.debug_bounds("tutorial-tooltip").is_some());
  let tooltip = visual
    .debug_bounds("tutorial-tooltip")
    .expect("tutorial tooltip");
  visual.simulate_click(
    gpui::point(tooltip.center().x, tooltip.bottom() - px(25.0)),
    gpui::Modifiers::default(),
  );
  draw(&mut visual);
  window
    .update(&mut visual, |game, o, cx| {
      assert_eq!(game.app.tutorial_step(), Some(TutorialStep::Independent));
      let round = game.app.mission().unwrap().round();
      let wrong = *round
        .current_buttons()
        .iter()
        .find(|&&number| number != round.secret)
        .expect("tutorial offers a wrong choice");
      assert!(game.guess(wrong, o, cx));
      cx.notify();
    })
    .unwrap();
  draw(&mut visual);
  assert!(visual.debug_bounds("tutorial-tooltip").is_none());
  window
    .update(&mut visual, |game, o, cx| {
      let next_secret = game.app.mission().unwrap().round().secret;
      assert!(game.guess(next_secret, o, cx));
      game.app.advance_mission(now + Duration::from_secs(1), true);
      cx.notify();
    })
    .unwrap();
  draw(&mut visual);
  assert!(visual.debug_bounds("tutorial-second-target").is_none());
  window
    .update(&mut visual, |game, _, _| {
      assert_eq!(game.app.tutorial_step(), Some(TutorialStep::Completed));
      assert!(instance_settings_tutorial_completed(&settings));
    })
    .unwrap();
  window
    .update(&mut visual, |game, window, cx| {
      game.finish_tutorial(window, cx);
      game.finish_transition(window, cx);
      cx.notify();
    })
    .unwrap();
  draw(&mut visual);
  window
    .update(&mut visual, |game, _, _| {
      assert!(matches!(game.app.screen, Screen::Menu { .. }));
      assert!(game.app.tutorial_step().is_none());
    })
    .unwrap();
  let _ = std::fs::remove_dir_all(dir);
}

fn instance_settings_tutorial_completed(path: &std::path::Path) -> bool {
  skyshield_core::settings::Settings::load(path).tutorial_completed
}

#[gpui::test]
fn tutorial_spotlight_tracks_radar_after_resize(cx: &mut TestAppContext) {
  use skyshield_core::tutorial::TutorialStep;

  cx.update(gpui_kit::init);
  cx.update(|cx| cx.set_reduce_motion(true));
  let (window, _, _, dir) = open(cx, Screen::Menu { selected: 0 }, "desktop-tutorial-resize");
  let mut visual = VisualTestContext::from_window(*window, cx);
  window
    .update(&mut visual, |game, window, cx| {
      game.app.settings.tutorial_completed = false;
      game.start_game(Level::Easy, window, cx);
      game.accept_tutorial(window, cx);
      game.finish_transition(window, cx);
      game.app.tutorial_next(Instant::now());
      cx.notify();
    })
    .unwrap();
  draw(&mut visual);

  let before = window
    .update(&mut visual, |game, _, _| {
      assert_eq!(game.app.tutorial_step(), Some(TutorialStep::Radar));
      *game.radar_bounds.borrow()
    })
    .unwrap()
    .expect("radar bounds");
  cx.simulate_window_resize(window.into(), gpui::size(px(760.0), px(1000.0)));
  draw(&mut visual);
  let after = window
    .update(&mut visual, |game, _, _| {
      game.radar_bounds.borrow().expect("resized radar bounds")
    })
    .unwrap();
  assert!(before.origin.x >= px(0.0) && before.origin.x + before.size.width <= px(466.0));
  assert!(after.origin.x >= px(0.0) && after.origin.x + after.size.width <= px(760.0));
  assert!(after.origin.y >= px(0.0) && after.origin.y + after.size.height <= px(1000.0));
  assert!((f32::from(before.center().x) - 233.0).abs() < 1.0);
  window
    .update(&mut visual, |game, _, _| {
      let (x, y, diameter) = game.playing_radar_slot((760.0, 966.0));
      let scroll = game.playing_scroll.offset().y;
      assert!((f32::from(after.center().x) - x).abs() < 1.0);
      assert!((f32::from(after.center().y - scroll) - 34.0 - y).abs() < 1.0);
      assert!((f32::from(after.size.width) - diameter).abs() < 1.0);
    })
    .unwrap();
  let _ = std::fs::remove_dir_all(dir);
}

#[gpui::test]
fn bottom_nav_visibility_and_profile_dot_match_screen_contract(cx: &mut TestAppContext) {
  cx.update(gpui_kit::init);
  let (settings, stats, dir) = temp_paths("desktop-bottom-nav");
  let window = cx.open_window(size(px(800.0), px(700.0)), |window, cx| {
    build(
      AppState::with_paths(Screen::Menu { selected: 0 }, Some(settings), Some(stats)),
      window,
      cx,
    )
  });
  let mut visual = VisualTestContext::from_window(*window, cx);
  draw(&mut visual);
  assert!(visual.debug_bounds("bottom-nav").is_some());
  assert!(visual.debug_bounds("home-links-footer").is_some());
  assert!(visual.debug_bounds("profile-dot").is_none());

  let play = visual.debug_bounds("nav-tab-play").expect("play tab");
  let settings_tab = visual
    .debug_bounds("nav-tab-settings")
    .expect("settings tab");
  let nav = visual.debug_bounds("bottom-nav").expect("bottom nav");
  // Wide floating pill dock is narrower than the full viewport width.
  assert!(settings_tab.right() - play.left() < nav.size.width);

  window
    .update(cx, |game, _, cx| {
      game.app.profile = Some(skyshield_core::leaderboard::PlayerProfile {
        player_code: "TESTCODE".into(),
        callsign: "Pilot".into(),
        recovery_key: "RECOVERY".into(),
        rank_all: None,
        rank_week: None,
        hits_total: None,
        submitted_missions: Vec::new(),
      });
      cx.notify();
    })
    .unwrap();
  draw(&mut visual);
  assert!(visual.debug_bounds("profile-dot").is_some());

  window
    .update(cx, |game, _, cx| {
      game.app.start_game(Level::Easy, false);
      cx.notify();
    })
    .unwrap();
  draw(&mut visual);
  assert!(visual.debug_bounds("bottom-nav").is_none());
  assert!(visual.debug_bounds("home-links-footer").is_none());

  let _ = std::fs::remove_dir_all(dir);
}

#[gpui::test]
fn profile_button_visibility_and_open_profile_guards(cx: &mut TestAppContext) {
  cx.update(|cx| {
    gpui_kit::init(cx);
    cx.set_reduce_motion(true);
  });
  let (settings, stats, dir) = temp_paths("desktop-profile-guard");
  let window = cx.open_window(size(px(800.0), px(700.0)), |window, cx| {
    build(
      AppState::with_paths(Screen::Menu { selected: 0 }, Some(settings), Some(stats)),
      window,
      cx,
    )
  });
  let mut visual = VisualTestContext::from_window(*window, cx);

  for (label, screen) in [
    ("Menu", Screen::Menu { selected: 0 }),
    ("Stats", Screen::Stats),
    ("Leaderboard", Screen::Leaderboard),
    ("Settings", Screen::Settings),
  ] {
    window
      .update(&mut visual, |game, _, cx| {
        game.app.screen = screen;
        cx.notify();
      })
      .unwrap();
    draw(&mut visual);
    assert!(
      visual.debug_bounds("profile-btn").is_some(),
      "profile-btn should be visible on {label}"
    );
  }

  // Opening Profile twice must be a no-op and preserve an edited callsign draft.
  window
    .update(&mut visual, |game, window, cx| {
      game.app.screen = Screen::Menu { selected: 0 };
      game.app.profile = Some(skyshield_core::leaderboard::PlayerProfile {
        player_code: "TESTCODE".into(),
        callsign: "Pilot".into(),
        recovery_key: "RECOVERY".into(),
        rank_all: None,
        rank_week: None,
        hits_total: None,
        submitted_missions: Vec::new(),
      });
      game.open_profile(window, cx);
      game.finish_transition(window, cx);
      assert!(matches!(game.app.screen, Screen::Profile));
      game
        .profile_form
        .as_ref()
        .unwrap()
        .callsign_input
        .update(cx, |input, cx| input.set_value("Edited", window, cx));
      game.open_profile(window, cx);
      assert!(matches!(game.app.screen, Screen::Profile));
      assert!(game.app.transition.is_none());
      let value = game
        .profile_form
        .as_ref()
        .unwrap()
        .callsign_input
        .read(cx)
        .value()
        .to_string();
      assert_eq!(value, "Edited");
    })
    .unwrap();

  // During Playing, profile-btn is hidden and open_profile is a no-op.
  window
    .update(&mut visual, |game, window, cx| {
      game.app.screen = Screen::Menu { selected: 0 };
      game.start_game(Level::Easy, window, cx);
      game.finish_transition(window, cx);
      cx.notify();
    })
    .unwrap();
  draw(&mut visual);
  assert!(visual.debug_bounds("profile-btn").is_none());

  window
    .update(&mut visual, |game, window, cx| {
      game.open_profile(window, cx);
      assert!(matches!(game.app.screen, Screen::Playing));
      assert!(game.app.transition.is_none());
    })
    .unwrap();

  let _ = std::fs::remove_dir_all(dir);
}
