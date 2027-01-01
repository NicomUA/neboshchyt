use std::path::PathBuf;

// Unique per test and process, so a run never reads or writes the player's
// real settings/stats.
fn temp_paths(name: &str) -> (PathBuf, PathBuf, PathBuf) {
  let dir = std::env::temp_dir().join(format!("skyshield-game-{name}-{}", std::process::id()));
  let _ = std::fs::remove_dir_all(&dir);
  (dir.join("settings.json"), dir.join("stats.json"), dir)
}

fn test_state(settings: PathBuf, stats: PathBuf) -> skyshield_core::app::AppState {
  skyshield_core::app::AppState::with_paths(
    super::Screen::Menu { selected: 0 },
    Some(settings),
    Some(stats),
  )
}

#[test]
fn safe_size_accounts_for_all_insets_and_clamps_to_zero() {
  assert_eq!(
    super::safe_size((800.0, 500.0), (20.0, 10.0, 50.0, 30.0)),
    (720.0, 470.0)
  );
  assert_eq!(
    super::safe_size((10.0, 10.0), (8.0, 8.0, 8.0, 8.0)),
    (0.0, 0.0)
  );
}

#[test]
fn resolve_bottom_inset_uses_larger_non_negative_inset() {
  assert_eq!(super::resolve_bottom_inset(0.0, 48.0), 48.0);
  assert_eq!(super::resolve_bottom_inset(24.0, 48.0), 48.0);
  assert_eq!(super::resolve_bottom_inset(56.0, 48.0), 56.0);
  assert_eq!(super::resolve_bottom_inset(-12.0, -4.0), 0.0);
  assert_eq!(super::resolve_bottom_inset(0.0, 0.0), 0.0);
}

#[gpui::test]
fn feedback_badge_keeps_unsaved_draft_until_discarded(cx: &mut gpui::TestAppContext) {
  use super::{MobileSkyShield, Screen};
  use gpui::{AppContext, Modifiers, px, size};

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
  let (settings, stats, dir) = temp_paths("mobile-feedback-interaction");
  let mut host = None;
  let (_, visual) = cx.add_window_view(|window, cx| {
    let mut app = test_state(settings, stats);
    app.screen = Screen::Stats;
    let view = cx.new(|cx| MobileSkyShield::with_app(app, window, cx));
    host = Some(view.clone());
    gpui_kit::component::Root::new(view, window, cx)
  });
  let host = host.unwrap();
  visual.simulate_resize(size(px(430.0), px(900.0)));
  visual.update(|window, cx| window.draw(cx).clear(cx));
  let badge = visual
    .debug_bounds("home-bug-link")
    .expect("feedback badge");
  visual.simulate_click(badge.center(), Modifiers::default());
  visual.update(|window, cx| window.draw(cx).clear(cx));
  let message = visual
    .debug_bounds("feedback-message")
    .expect("feedback screen");
  visual.simulate_click(message.center(), Modifiers::default());
  visual.simulate_input("unsaved draft");
  visual.update(|window, cx| {
    host.update(cx, |game, cx| assert!(game.system_back(window, cx)));
    window.draw(cx).clear(cx);
    assert!(host.read(cx).feedback.is_some());
  });
  assert!(visual.debug_bounds("feedback-discard-confirm").is_some());
  visual.update(|window, cx| {
    host.update(cx, |game, cx| assert!(game.system_back(window, cx)));
    window.draw(cx).clear(cx);
    assert!(host.read(cx).feedback.is_some());
  });
  assert!(visual.debug_bounds("feedback-discard-confirm").is_none());
  visual.update(|window, cx| {
    host.update(cx, |game, cx| assert!(game.system_back(window, cx)));
    window.draw(cx).clear(cx);
  });
  let discard = visual
    .debug_bounds("feedback-discard-confirm")
    .expect("discard confirmation");
  visual.simulate_click(discard.center(), Modifiers::default());
  visual.update(|_, cx| {
    assert!(host.read(cx).feedback.is_none());
    assert!(matches!(host.read(cx).app.screen, Screen::Stats));
  });
  let _ = std::fs::remove_dir_all(dir);
}

#[gpui::test]
fn feedback_system_back_restores_the_previous_screen(cx: &mut gpui::TestAppContext) {
  use super::{MobileSkyShield, Screen};
  use gpui::{px, size};

  cx.update(gpui_kit::init);
  let (settings, stats, dir) = temp_paths("mobile-feedback-route");
  let window = cx.open_window(size(px(320.0), px(600.0)), |window, cx| {
    let mut app = test_state(settings, stats);
    app.screen = Screen::Stats;
    MobileSkyShield::with_app(app, window, cx)
  });
  window
    .update(cx, |game, window, cx| {
      game.app.set_window_active(true);
      game.app.start_game(super::Level::Medium, false);
      game.app.mark_playing_frame(std::time::Instant::now());
      assert!(game.app.mission().unwrap().is_running());
      game.open_feedback(window, cx);
      if skyshield_core::feedback::configured_endpoint(Some(
        skyshield_core::feedback::FEEDBACK_ENDPOINT,
      ))
      .is_some()
      {
        assert!(game.feedback.is_some());
        assert!(!game.app.mission().unwrap().is_running());
        assert!(game.system_back(window, cx));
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
fn starting_a_game_resets_gameplay_scroll(cx: &mut gpui::TestAppContext) {
  use gpui::{point, px, size};

  cx.update(gpui_kit::init);
  let (settings, stats, dir) = temp_paths("start-scroll-reset");
  let window = cx.open_window(size(px(320.0), px(600.0)), |window, cx| {
    super::MobileSkyShield::with_app(test_state(settings, stats), window, cx)
  });
  window
    .update(cx, |game, _, cx| {
      game.playing_scroll.set_offset(point(px(0.0), px(-72.0)));
      game.start_game(super::Level::Easy, cx);
      assert_eq!(game.playing_scroll.offset().y, px(0.0));
    })
    .unwrap();
  let _ = std::fs::remove_dir_all(dir);
}

#[gpui::test]
fn radar_morph_uses_home_and_gameplay_scroll_offsets(cx: &mut gpui::TestAppContext) {
  use gpui::{point, px, size};

  cx.update(gpui_kit::init);
  let (settings, stats, dir) = temp_paths("morph-scroll");
  let window = cx.open_window(size(px(320.0), px(600.0)), |window, cx| {
    super::MobileSkyShield::with_app(test_state(settings, stats), window, cx)
  });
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
fn system_back_returns_through_screens_and_dismisses_overlays(cx: &mut gpui::TestAppContext) {
  use super::{Level, MobileSkyShield, Screen};
  use gpui::{px, size};

  cx.update(gpui_kit::init);
  let (settings, stats, dir) = temp_paths("system-back");
  let window = cx.open_window(size(px(320.0), px(600.0)), |window, cx| {
    MobileSkyShield::with_app(test_state(settings, stats), window, cx)
  });
  window
    .update(cx, |game, window, cx| {
      cx.set_reduce_motion(true);
      game.app.screen = Screen::Splash;
      assert!(!game.system_back(window, cx));
      game.app.screen = Screen::Menu { selected: 0 };
      assert!(!game.system_back(window, cx));
      game.app.screen = Screen::Stats;
      game.confirm_stats_reset = true;
      assert!(game.system_back(window, cx));
      assert!(!game.confirm_stats_reset);
      assert!(matches!(game.app.screen, Screen::Stats));
      game.open_settings(cx);
      assert!(game.system_back(window, cx));
      assert!(matches!(game.app.screen, Screen::Stats));
      assert!(game.system_back(window, cx));
      assert!(matches!(game.app.screen, Screen::Menu { .. }));
      game.app.screen = game.app.custom_setup_target().unwrap();
      assert!(game.system_back(window, cx));
      assert!(matches!(game.app.screen, Screen::Menu { .. }));
      game.start_game(Level::Easy, cx);
      assert!(game.app.tutorial_offer_pending());
      assert!(game.system_back(window, cx));
      assert!(!game.app.tutorial_offer_pending());
      assert!(matches!(game.app.screen, Screen::Menu { .. }));
      game.app.start_game(Level::Easy, false);
      assert!(game.system_back(window, cx));
      assert!(matches!(game.app.screen, Screen::Menu { .. }));
      game.app.start_game(Level::Medium, false);
      game.app.mark_playing_frame(std::time::Instant::now());
      assert!(game.app.open_hint_menu(std::time::Instant::now()));
      assert!(game.app.hint_menu_open());
      assert!(game.system_back(window, cx));
      assert!(!game.app.hint_menu_open());
      assert_eq!(game.app.mission().unwrap().hint(), None);
      game.open_settings(cx);
      assert!(game.system_back(window, cx));
      assert!(matches!(game.app.screen, Screen::Playing));
      game.app.mark_playing_frame(std::time::Instant::now());
      let round = game.app.mission().unwrap().round();
      let wrong = *round
        .current_buttons()
        .iter()
        .find(|&&number| number != round.secret)
        .expect("medium mission offers a wrong choice");
      assert!(game.app.guess(wrong).is_some());
      assert!(game.system_back(window, cx));
      assert!(game.confirm_exit_mission);
      assert!(matches!(game.app.screen, Screen::Playing));
      assert!(game.system_back(window, cx));
      assert!(!game.confirm_exit_mission);
      assert!(matches!(game.app.screen, Screen::Playing));
      cx.set_reduce_motion(false);
      game.begin_transition(Screen::Stats, cx);
      assert!(game.app.transition.is_some());
      assert!(game.system_back(window, cx));
      game.finish_transition(cx);
      assert!(matches!(game.app.screen, Screen::Menu { .. }));
    })
    .unwrap();
  let _ = std::fs::remove_dir_all(dir);
}

#[gpui::test]
fn tutorial_back_allows_touch_exit_without_completing(cx: &mut gpui::TestAppContext) {
  use super::{MobileSkyShield, Screen, TutorialStep};
  use gpui::{AppContext, Modifiers, px, size};
  use std::time::Instant;

  cx.update(|cx| {
    gpui_kit::init(cx);
    cx.set_reduce_motion(true);
  });
  for step in [TutorialStep::Objective, TutorialStep::Destroy] {
    let (settings, stats, dir) = temp_paths("mobile-tutorial-exit");
    let mut host = None;
    let (_, visual) = cx.add_window_view(|window, cx| {
      let mut app = test_state(settings, stats);
      app.set_window_active(true);
      assert!(app.start_tutorial(false));
      let now = Instant::now();
      app.mark_playing_frame(now);
      if step == TutorialStep::Destroy {
        for _ in 0..7 {
          app.tutorial_next(now);
        }
      }
      assert_eq!(app.tutorial_step(), Some(step));
      let view = cx.new(|cx| MobileSkyShield::with_app(app, window, cx));
      host = Some(view.clone());
      gpui_kit::component::Root::new(view, window, cx)
    });
    let host = host.unwrap();
    visual.simulate_resize(size(px(320.0), px(600.0)));
    visual.update(|window, cx| window.draw(cx).clear(cx));
    let exit = visual
      .debug_bounds("game-back-target")
      .expect("tutorial exit");
    visual.simulate_click(exit.center(), Modifiers::default());
    visual.update(|window, cx| {
      window.draw(cx).clear(cx);
      let app = &host.read(cx).app;
      assert!(matches!(app.screen, Screen::Menu { .. }));
      assert!(!app.settings.tutorial_completed);
    });
    let _ = std::fs::remove_dir_all(dir);
  }
}

#[gpui::test]
fn help_button_opens_paused_menu_and_system_back_restores_focus(cx: &mut gpui::TestAppContext) {
  use super::{Level, MobileSkyShield, Screen};
  use gpui::{AppContext, Modifiers, px, size};

  cx.update(|cx| {
    gpui_kit::init(cx);
    cx.set_reduce_motion(true);
  });
  let (settings, stats, dir) = temp_paths("mobile-help-ui");
  let mut host = None;
  let (_, visual) = cx.add_window_view(|window, cx| {
    let mut app = test_state(settings, stats);
    app.set_window_active(true);
    app.start_game(Level::Medium, false);
    app.mark_playing_frame(std::time::Instant::now());
    let view = cx.new(|cx| MobileSkyShield::with_app(app, window, cx));
    host = Some(view.clone());
    gpui_kit::component::Root::new(view, window, cx)
  });
  let host = host.unwrap();
  visual.simulate_resize(size(px(320.0), px(600.0)));
  visual.update(|window, cx| window.draw(cx).clear(cx));
  let trigger = visual.update(|_, cx| (*host.read(cx).hint_bounds.borrow()).expect("help button"));
  visual.simulate_click(trigger.center(), Modifiers::default());
  visual.update(|window, cx| {
    window.draw(cx).clear(cx);
    let game = host.read(cx);
    assert!(game.app.hint_menu_open());
    assert!(!game.app.mission().unwrap().is_running());
    assert!(game.hint_menu_focus.is_focused(window));
  });
  let panel = visual
    .debug_bounds("mission-help-panel")
    .expect("help panel");
  assert!(panel.left() >= px(12.0) && panel.right() <= px(308.0));
  assert!(panel.top() >= px(8.0) && panel.bottom() <= px(600.0));

  visual.update(|window, cx| {
    host.update(cx, |game, cx| assert!(game.system_back(window, cx)));
    window.draw(cx).clear(cx);
    let game = host.read(cx);
    assert!(!game.app.hint_menu_open());
    assert!(matches!(game.app.screen, Screen::Playing));
    assert!(game.app.mission().unwrap().is_running());
    assert!(game.hint_trigger_focus.is_focused(window));
  });
  visual.simulate_click(trigger.center(), Modifiers::default());
  visual.update(|window, cx| window.draw(cx).clear(cx));
  let enter = gpui::Keystroke::parse("enter").unwrap();
  visual.simulate_event(gpui::KeyDownEvent {
    keystroke: enter.clone(),
    is_held: false,
    prefer_character_input: false,
  });
  visual.simulate_event(gpui::KeyUpEvent { keystroke: enter });
  visual.update(|window, cx| {
    window.draw(cx).clear(cx);
    assert_eq!(
      host.read(cx).app.mission().unwrap().hint(),
      Some(skyshield_core::game::mission::Hint::Scan)
    );
    assert!(host.read(cx).hint_trigger_focus.is_focused(window));
    assert_eq!(host.read(cx).app.mission().unwrap().history().len(), 0);
  });
  let enter = gpui::Keystroke::parse("enter").unwrap();
  visual.simulate_event(gpui::KeyDownEvent {
    keystroke: enter.clone(),
    is_held: false,
    prefer_character_input: false,
  });
  visual.simulate_event(gpui::KeyUpEvent { keystroke: enter });
  visual.update(|_, cx| {
    assert_eq!(host.read(cx).app.mission().unwrap().history().len(), 0);
  });
  let _ = std::fs::remove_dir_all(dir);
}

#[gpui::test]
fn system_back_from_settings_returns_to_custom_setup(cx: &mut gpui::TestAppContext) {
  use super::{MobileSkyShield, Screen};
  use gpui::{px, size};

  cx.update(gpui_kit::init);
  let (settings, stats, dir) = temp_paths("system-back-custom-settings");
  let window = cx.open_window(size(px(320.0), px(600.0)), |window, cx| {
    let mut app = test_state(settings, stats);
    app.screen = app.custom_setup_target().unwrap();
    MobileSkyShield::with_app(app, window, cx)
  });
  window
    .update(cx, |game, window, cx| {
      cx.set_reduce_motion(true);
      game.open_settings(cx);
      assert!(matches!(game.app.screen, Screen::Settings));
      assert!(game.system_back(window, cx));
      assert!(matches!(game.app.screen, Screen::CustomSetup(_)));
    })
    .unwrap();
  let _ = std::fs::remove_dir_all(dir);
}

#[gpui::test]
fn achievement_notification_is_shown_during_splash_and_transition(cx: &mut gpui::TestAppContext) {
  use gpui::{VisualTestContext, px, size};
  use skyshield_core::achievements::AchievementId;
  cx.update(gpui_kit::init);
  let (settings, stats, dir) = temp_paths("mobile-achievement-splash");
  let window = cx.open_window(size(px(320.0), px(600.0)), |window, cx| {
    let mut app = test_state(settings, stats);
    app.screen = super::Screen::Splash;
    for _ in 0..100 {
      app.achievements.record_launch();
    }
    let mut view = super::MobileSkyShield::with_app(app, window, cx);
    view.loading = true;
    view
  });
  let mut visual = VisualTestContext::from_window(*window, cx);
  visual.update(|window, cx| {
    let _ = window.draw(cx);
  });
  window
    .update(&mut visual, |game, _, cx| {
      assert_eq!(game.toast_scheduled, Some(AchievementId::GameLaunched100));
      assert!(matches!(game.app.screen, super::Screen::Splash));
      game
        .app
        .begin_transition(super::Screen::Menu { selected: 0 }, true);
      cx.notify();
    })
    .unwrap();
  visual.update(|window, cx| {
    let _ = window.draw(cx);
  });
  window
    .update(&mut visual, |game, _, _| {
      assert_eq!(game.toast_scheduled, Some(AchievementId::GameLaunched100));
    })
    .unwrap();
  let _ = std::fs::remove_dir_all(dir);
}

#[gpui::test]
fn difficulty_screen_lays_out_its_controls(cx: &mut gpui::TestAppContext) {
  use gpui::AppContext as _;

  cx.update(|cx| {
    gpui_kit::init(cx);
    gpui_kit::component::Theme::change(gpui_kit::component::ThemeMode::Light, None, cx);
  });

  let (settings, stats, dir) = temp_paths("difficulty-layout");
  let (_root, cx) = cx.add_window_view(|window, cx| {
    let app = test_state(settings, stats);
    let content = cx.new(|cx| super::MobileSkyShield::with_app(app, window, cx));
    gpui_kit::component::Root::new(content, window, cx)
  });

  cx.update(|window, cx| {
    let _ = window.draw(cx);
    let quads = window.painted_quads();
    let card_color: gpui::Hsla =
      gpui::rgb(skyshield_components::gui_theme::GuiPalette::new(false).surface_elevated).into();
    let mode_quads: Vec<_> = quads
      .iter()
      .filter(|quad| quad.background.as_solid() == Some(card_color))
      .collect();
    assert!(
      mode_quads
        .iter()
        .any(|quad| quad.bounds.size.width.0 > 0.0 && quad.bounds.size.height.0 > 0.0),
      "difficulty mode cards were not laid out: {mode_quads:?}"
    );
  });
  let _ = std::fs::remove_dir_all(dir);
}

#[gpui::test]
fn all_twenty_candidates_fit_in_a_short_viewport(cx: &mut gpui::TestAppContext) {
  use super::{Level, MobileSkyShield};
  use gpui::{VisualTestContext, px, size};

  cx.update(gpui_kit::init);
  let (settings, stats, dir) = temp_paths("short-gameplay");
  let viewport = size(px(320.0), px(600.0));
  let window = cx.open_window(viewport, |window, cx| {
    let mut app = test_state(settings, stats);
    app.start_game(Level::Medium, false);
    MobileSkyShield::with_app(app, window, cx)
  });
  VisualTestContext::from_window(*window, cx).update(|window, cx| {
    let _ = window.draw(cx);
  });
  window
    .update(cx, |game, _, _| {
      let buttons = game.candidate_bounds.borrow();
      assert_eq!(buttons.len(), 20);
      assert!(
        buttons
          .iter()
          .all(|bounds| { bounds.size.height >= px(44.0) && bounds.bottom() <= viewport.height }),
        "candidate bounds: {buttons:?}"
      );
    })
    .unwrap();
  let _ = std::fs::remove_dir_all(dir);
}

#[gpui::test]
fn unlimited_tries_still_show_a_segmented_meter(cx: &mut gpui::TestAppContext) {
  use super::{AppState, Level, MobileSkyShield, Screen};
  use gpui::{VisualTestContext, px, rgb, size};
  use skyshield_components::gui_theme::GuiPalette;

  cx.update(|cx| {
    gpui_kit::init(cx);
    gpui_kit::component::Theme::change(gpui_kit::component::ThemeMode::Light, None, cx);
  });
  let window = cx.open_window(size(px(320.0), px(600.0)), |window, cx| {
    let mut app = AppState::with_paths(Screen::Menu { selected: 0 }, None, None);
    app.start_game(Level::Easy, false);
    MobileSkyShield::with_app(app, window, cx)
  });
  VisualTestContext::from_window(*window, cx).update(|window, cx| {
    let _ = window.draw(cx);
    let accent = rgb(GuiPalette::new(false).accent).into();
    let segment_height = 8.0 * window.scale_factor();
    let mut segments = Vec::new();
    for quad in window.painted_quads() {
      if quad.background.as_solid() == Some(accent)
        && quad.bounds.size.height.0 == segment_height
        && quad.bounds.size.width.0 > 0.0
        && !segments.contains(&quad.bounds)
      {
        segments.push(quad.bounds);
      }
    }
    assert_eq!(segments.len(), 20);
  });
}

#[gpui::test]
fn volume_sliders_keep_independent_values_and_persist_them(cx: &mut gpui::TestAppContext) {
  use super::{AppState, MobileSkyShield, Screen};
  use gpui::{VisualTestContext, px, size};
  use skyshield_core::settings::Settings;

  cx.update(gpui_kit::init);
  let (settings, stats, dir) = temp_paths("volume-sliders");
  let window = cx.open_window(size(px(320.0), px(900.0)), |window, cx| {
    let app = AppState::with_paths(Screen::Settings, Some(settings.clone()), Some(stats));
    MobileSkyShield::with_app(app, window, cx)
  });
  VisualTestContext::from_window(*window, cx).update(|window, cx| {
    let _ = window.draw(cx);
  });
  window
    .update(cx, |game, window, cx| {
      let [music, effects] = game
        .volume_sliders
        .each_ref()
        .map(|slider| slider.read(cx).bounds());
      assert_eq!(music.left(), effects.left());
      assert_eq!(music.right(), effects.right());
      assert!(music.size.width > px(110.0));
      assert!(music.right() <= px(320.0));
      assert!(music.size.height >= px(44.0));
      for (slider, value) in game.volume_sliders.iter().zip([0.0, 100.0]) {
        let bounds = slider.read(cx).bounds();
        assert!(bounds.size.width > px(0.0));
        assert!(bounds.size.height >= px(44.0));
        assert!(bounds.right() <= px(320.0));
        slider.update(cx, |slider, cx| slider.set_value(value, window, cx));
      }
    })
    .unwrap();
  let saved = Settings::load(&settings);
  assert_eq!((saved.music_volume, saved.effects_volume), (0, 100));
  let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn volume_slider_wraps_only_below_its_inline_width() {
  skyshield_locales::run_isolated_test!(volume_slider_wraps_only_below_its_inline_width_isolated);
}

#[gpui::test]
#[ignore = "run in its own process by the wrapper above"]
fn volume_slider_wraps_only_below_its_inline_width_isolated(cx: &mut gpui::TestAppContext) {
  use super::{AppState, MobileSkyShield, Screen};
  use gpui::{VisualTestContext, px, size};

  cx.update(gpui_kit::init);
  for (width, wraps) in [(320.0, true), (430.0, false)] {
    let (settings, stats, dir) = temp_paths("volume-wrap");
    let window = cx.open_window(size(px(width), px(900.0)), |window, cx| {
      MobileSkyShield::with_app(
        {
          let mut app = AppState::with_paths(Screen::Settings, Some(settings), Some(stats));
          app.set_language(Some(skyshield_locales::Lang::Uk));
          app
        },
        window,
        cx,
      )
    });
    VisualTestContext::from_window(*window, cx).update(|window, cx| {
      let _ = window.draw(cx);
    });
    window
      .update(cx, |game, _, cx| {
        let bounds = game.volume_sliders[0].read(cx).bounds();
        assert_eq!(bounds.left() <= px(24.0), wraps);
        assert!(bounds.left() >= px(12.0));
        assert!(bounds.right() <= px(width - 12.0));
        if wraps {
          assert!(bounds.size.width > px(110.0));
        }
      })
      .unwrap();
    let _ = std::fs::remove_dir_all(dir);
  }
}

#[test]
fn custom_time_slider_wraps_only_below_its_inline_width() {
  skyshield_locales::run_isolated_test!(
    custom_time_slider_wraps_only_below_its_inline_width_isolated
  );
}

#[gpui::test]
#[ignore = "run in its own process by the wrapper above"]
fn custom_time_slider_wraps_only_below_its_inline_width_isolated(cx: &mut gpui::TestAppContext) {
  use super::{AppState, MobileSkyShield, Screen};
  use gpui::{VisualTestContext, px, size};

  cx.update(gpui_kit::init);
  for (width, wraps) in [(320.0, true), (430.0, false)] {
    let (settings, stats, dir) = temp_paths("custom-time-wrap");
    let window = cx.open_window(size(px(width), px(900.0)), |window, cx| {
      let mut app = AppState::with_paths(Screen::Menu { selected: 0 }, Some(settings), Some(stats));
      app.screen = app.custom_setup_target().unwrap();
      app.set_language(Some(skyshield_locales::Lang::Uk));
      app.set_custom_time_limit(Some(600));
      MobileSkyShield::with_app(app, window, cx)
    });
    VisualTestContext::from_window(*window, cx).update(|window, cx| {
      let _ = window.draw(cx);
    });
    window
      .update(cx, |game, _, cx| {
        let bounds = game.time_slider.read(cx).bounds();
        assert_eq!(bounds.left() <= px(24.0), wraps);
        assert!(bounds.left() >= px(12.0));
        assert!(bounds.right() <= px(width - 12.0));
        if wraps {
          assert!(bounds.size.width > px(110.0));
          assert!(bounds.size.height >= px(44.0));
        }
      })
      .unwrap();
    let _ = std::fs::remove_dir_all(dir);
  }
}

#[gpui::test]
fn settings_columns_adapt_to_the_viewport(cx: &mut gpui::TestAppContext) {
  use gpui::{VisualTestContext, px, size};

  cx.update(gpui_kit::init);
  for (width, wide) in [(800.0, true), (430.0, false)] {
    let (settings, stats, dir) = temp_paths(if wide {
      "settings-wide"
    } else {
      "settings-narrow"
    });
    let window = cx.open_window(size(px(width), px(1200.0)), |window, cx| {
      let mut app = test_state(settings, stats);
      app.screen = super::Screen::Settings;
      super::MobileSkyShield::with_app(app, window, cx)
    });
    let mut visual = VisualTestContext::from_window(*window, cx);
    visual.update(|window, cx| {
      let _ = window.draw(cx);
    });
    let left = visual
      .debug_bounds("settings-left-column")
      .expect("left column");
    let right = visual
      .debug_bounds("settings-right-column")
      .expect("right column");
    assert!(left.size.width > px(0.0) && right.size.width > px(0.0));
    if wide {
      assert!(
        left.right() <= right.left(),
        "left={left:?}, right={right:?}"
      );
      assert_eq!(left.top(), right.top());
    } else {
      assert!(
        left.bottom() <= right.top(),
        "left={left:?}, right={right:?}"
      );
      assert_eq!(left.left(), right.left());
    }
    let _ = std::fs::remove_dir_all(dir);
  }
}

#[gpui::test]
fn settings_and_stats_scroll_with_touch_swipes(cx: &mut gpui::TestAppContext) {
  use super::{AppState, MobileSkyShield, Screen};
  use gpui::{TouchEvent, TouchId, TouchPhase, VisualTestContext, point, px, size};

  cx.update(gpui_kit::init);
  for screen in [Screen::Stats, Screen::Settings] {
    let is_stats = matches!(screen, Screen::Stats);
    let window = cx.open_window(size(px(320.0), px(600.0)), |window, cx| {
      let app = AppState::with_paths(screen, None, None);
      MobileSkyShield::with_app(app, window, cx)
    });
    let mut visual = VisualTestContext::from_window(*window, cx);
    let before = visual.update(|window, cx| {
      let _ = window.draw(cx);
      let scale = window.scale_factor();
      window
        .painted_quads()
        .into_iter()
        .find(|quad| {
          let bounds = quad.bounds;
          bounds.left().0 > 200.0 * scale
            && (bounds.size.width.0 - 44.0 * scale).abs() < 2.0
            && (bounds.size.height.0 - 44.0 * scale).abs() < 2.0
        })
        .expect("header action button bounds")
    });

    for (phase, y) in [
      (TouchPhase::Started, 450.0),
      (TouchPhase::Moved, 434.0),
      (TouchPhase::Ended, 434.0),
    ] {
      visual.simulate_event(TouchEvent {
        id: TouchId(1),
        phase,
        position: point(px(160.0), px(y)),
        predicted_position: None,
        force: None,
      });
    }
    visual.update(|window, cx| {
      let _ = window.draw(cx);
      let after = window
        .painted_quads()
        .into_iter()
        .find(|quad| {
          quad.bounds.left() == before.bounds.left()
            && quad.bounds.size == before.bounds.size
            && quad.background.as_solid() == before.background.as_solid()
            && quad.border_color == before.border_color
        })
        .expect("header action button remains visible after swipe");
      assert!(
        after.bounds.top() < before.bounds.top(),
        "content did not move upward: before={:?}, after={:?}",
        before.bounds,
        after.bounds
      );
    });
    window
      .update(&mut visual, |game, _, _| {
        assert!(matches!(game.app.screen, Screen::Stats) == is_stats);
        assert!(matches!(game.app.screen, Screen::Stats | Screen::Settings));
        assert!(game.app.transition.is_none());
      })
      .unwrap();
  }
}

#[gpui::test]
fn tapping_ambient_track_select_does_not_change_volume(cx: &mut gpui::TestAppContext) {
  use super::{AppState, MobileSkyShield, Screen};
  use gpui::{TouchEvent, TouchId, TouchPhase, VisualTestContext, point, px, size};

  cx.update(gpui_kit::init);
  let window = cx.open_window(size(px(320.0), px(900.0)), |window, cx| {
    let app = AppState::with_paths(Screen::Settings, None, None);
    MobileSkyShield::with_app(app, window, cx)
  });
  let mut visual = VisualTestContext::from_window(*window, cx);
  visual.update(|window, cx| {
    let _ = window.draw(cx);
  });
  let scale = visual.update(|window, _| window.scale_factor());
  let select = visual
    .update(|window, _| {
      window.painted_quads().into_iter().find_map(|quad| {
        ((quad.bounds.size.width.0 - 170.0 * scale).abs() <= 2.0
          && (quad.bounds.size.height.0 - 44.0 * scale).abs() <= 2.0)
          .then_some(quad.bounds)
      })
    })
    .expect("ambient track select bounds");
  let slider = window
    .update(&mut visual, |game, _, cx| {
      game.volume_sliders[0].read(cx).bounds()
    })
    .unwrap();
  let tap = |visual: &mut VisualTestContext, position| {
    for phase in [TouchPhase::Started, TouchPhase::Ended] {
      visual.simulate_event(TouchEvent {
        id: TouchId(1),
        phase,
        position,
        predicted_position: None,
        force: None,
      });
    }
  };
  tap(&mut visual, slider.center());
  let volume = window
    .update(&mut visual, |game, _, _| game.app.settings.music_volume)
    .unwrap();
  assert_eq!(volume, 50);
  tap(
    &mut visual,
    point(
      px(select.left().0 / scale + 2.0),
      px(select.center().y.0 / scale),
    ),
  );
  visual.update(|window, cx| {
    let _ = window.draw(cx);
    assert!(gpui_kit::base::GlobalState::is_in_deferred_context(cx));
  });
  window
    .update(&mut visual, |game, window, cx| {
      assert!(game.system_back(window, cx));
      assert!(matches!(game.app.screen, Screen::Settings));
    })
    .unwrap();
  visual.update(|_, cx| {
    assert!(!gpui_kit::base::GlobalState::is_in_deferred_context(cx));
  });
  let after = window
    .update(&mut visual, |game, _, _| {
      (
        game.app.settings.music_volume,
        game.app.settings.effects_volume,
        game.app.settings.ambient_track,
      )
    })
    .unwrap();
  assert_eq!(
    after,
    (50, 70, skyshield_core::settings::AmbientTrack::Original)
  );
}

#[gpui::test]
fn volume_bar_accepts_clicks(cx: &mut gpui::TestAppContext) {
  use super::{AppState, GuiPalette, Screen, volume};
  use gpui::{
    AppContext as _, Context, Entity, IntoElement, Modifiers, ParentElement, Render, Styled,
    VisualTestContext, Window, div, point, px, size,
  };
  use gpui_kit::base::slider::SliderState;

  struct Fixture {
    app: AppState,
    sliders: [Entity<SliderState>; 2],
  }
  impl Render for Fixture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
      div()
        .w(px(300.0))
        .flex()
        .items_center()
        .children(volume::volume_control(
          &self.sliders[0],
          "Music".into(),
          true,
          true,
          GuiPalette::new(false),
          cx,
        ))
    }
  }

  cx.update(gpui_kit::init);
  let window = cx.open_window(size(px(320.0), px(100.0)), |_, cx| {
    let app = AppState::with_paths(Screen::Settings, None, None);
    let sliders = [true, false].map(|music| {
      let state = cx.new(|_| SliderState::new().step(10.0).default_value(0.0));
      cx.observe(&state, move |this: &mut Fixture, state, cx| {
        let volume = state.read(cx).value().end() as u8;
        this.app.set_audio_volume(music, volume);
        cx.notify();
      })
      .detach();
      state
    });
    Fixture { app, sliders }
  });
  let mut visual = VisualTestContext::from_window(*window, cx);
  visual.update(|window, cx| {
    let _ = window.draw(cx);
  });
  let bounds = window
    .update(&mut visual, |game, _, cx| game.sliders[0].read(cx).bounds())
    .unwrap();
  let left = point(bounds.left() + px(1.0), bounds.center().y);
  let right = point(bounds.right() - px(1.0), bounds.center().y);
  visual.simulate_click(left, Modifiers::default());
  assert_eq!(
    window
      .update(&mut visual, |game, _, _| game.app.settings.music_volume)
      .unwrap(),
    0
  );
  visual.simulate_click(right, Modifiers::default());
  assert_eq!(
    window
      .update(&mut visual, |game, _, _| game.app.settings.music_volume)
      .unwrap(),
    100
  );
}

#[gpui::test]
fn language_picker_persists_an_override_and_follow_system(cx: &mut gpui::TestAppContext) {
  use super::{AppState, Lang, MobileSkyShield, Screen};
  use gpui::{Focusable, VisualTestContext, px, size};
  use skyshield_core::settings::Settings;

  cx.update(gpui_kit::init);
  let (settings, stats, dir) = temp_paths("language-picker");
  let window = cx.open_window(size(px(320.0), px(600.0)), |window, cx| {
    let app = AppState::with_paths(Screen::Settings, Some(settings.clone()), Some(stats));
    MobileSkyShield::with_app(app, window, cx)
  });
  window
    .update(cx, |game, window, cx| {
      game
        .language_picker
        .read(cx)
        .focus_handle(cx)
        .focus(window, cx);
    })
    .unwrap();
  let mut cx = VisualTestContext::from_window(*window, cx);
  cx.simulate_keystrokes("enter down enter");
  assert_eq!(Settings::load(&settings).language, Some(Lang::En));
  cx.simulate_keystrokes("enter up enter");
  assert_eq!(Settings::load(&settings).language, None);
  let _ = std::fs::remove_dir_all(dir);
}

#[gpui::test]
fn four_theme_cards_fit_in_two_rows_and_save_the_selection(cx: &mut gpui::TestAppContext) {
  use super::{AppState, MobileSkyShield, Screen, ThemePref};

  use gpui::{Modifiers, VisualTestContext, point, px, size};
  use skyshield_core::settings::Settings;

  cx.update(gpui_kit::init);
  let (settings, _, dir) = temp_paths("theme-grid");
  let window = cx.open_window(size(px(320.0), px(600.0)), |window, cx| {
    let app = AppState::with_paths(Screen::Settings, Some(settings.clone()), None);
    MobileSkyShield::with_app(app, window, cx)
  });
  let mut cx = VisualTestContext::from_window(*window, cx);
  let click = cx.update(|window, cx| {
    let _ = window.draw(cx);
    let scale = window.scale_factor();
    let mut previews: Vec<_> = window
      .painted_quads()
      .into_iter()
      .filter(|quad| {
        quad.border_widths.top.0 > 0.0
          && quad.bounds.size.width.0 > 100.0 * scale
          && quad.bounds.size.width.0 < 160.0 * scale
          && quad.bounds.size.height.0 >= 82.0 * scale
          && quad.bounds.size.height.0 < 150.0 * scale
      })
      .map(|quad| quad.bounds)
      .collect();
    previews.sort_by_key(|bounds| (bounds.top(), bounds.left()));
    previews.dedup();
    let [first, second, third, fourth] = previews.as_slice() else {
      panic!("expected four theme cards: {previews:?}");
    };
    assert!(first.top() < third.top());
    assert_eq!(first.left(), third.left());
    assert_eq!(second.left(), fourth.left());
    for [left, right] in [[first, second], [third, fourth]] {
      assert_eq!(left.top(), right.top());
      assert!(left.right() < right.left());
      assert!((left.size.width.0 - right.size.width.0).abs() <= scale);
      assert!(right.right().0 <= 320.0 * scale);
    }
    let center = second.center();
    point(px(center.x.0 / scale), px(center.y.0 / scale))
  });
  cx.simulate_click(click, Modifiers::default());
  assert_eq!(
    Settings::load(&settings).theme,
    Some(ThemePref::MagmaSolstice)
  );
  let _ = std::fs::remove_dir_all(dir);
}

#[gpui::test]
fn theme_artwork_fits_inside_the_card_at_mobile_and_desktop_widths(cx: &mut gpui::TestAppContext) {
  use gpui::{IntoElement, ParentElement, Styled, div, point, px, size};
  use skyshield_components::gui_theme::{
    THEME_PREVIEW_MAX_WIDTH, THEME_PREVIEW_RATIO, theme_preview,
  };

  let window = cx.add_empty_window();
  for width in [140.0, 216.0, 360.0] {
    window.draw(point(px(0.), px(0.)), size(px(width), px(120.0)), |_, _| {
      div()
        .w(px(width))
        .max_w(px(THEME_PREVIEW_MAX_WIDTH))
        .aspect_ratio(THEME_PREVIEW_RATIO)
        .border_1()
        .overflow_hidden()
        .on_children_prepainted(move |children, _, _| {
          let capped = width.min(THEME_PREVIEW_MAX_WIDTH);
          let artwork = children[0].size;
          assert!((f32::from(artwork.width) - (capped - 2.0)).abs() <= 1.0);
          assert!((f32::from(artwork.height) - (capped / THEME_PREVIEW_RATIO - 2.0)).abs() <= 1.0);
        })
        .child(theme_preview(skyshield_core::settings::ThemePref::default()))
        .into_any_element()
    });
  }
}

#[gpui::test]
fn custom_steppers_have_full_size_touch_targets(cx: &mut gpui::TestAppContext) {
  use super::{AppState, CustomField, MobileSkyShield, Screen};
  const MIN_TOUCH_SIZE: f32 = 44.0;
  use gpui::{VisualTestContext, px, rgb, size};
  use skyshield_components::gui_theme::GuiPalette;

  cx.update(|cx| {
    gpui_kit::init(cx);
    gpui_kit::component::Theme::change(gpui_kit::component::ThemeMode::Light, None, cx);
  });
  let window = cx.open_window(size(px(320.0), px(600.0)), |window, cx| {
    let mut app = AppState::with_paths(Screen::Menu { selected: 0 }, None, None);
    let target = app.custom_setup_target().unwrap();
    app.begin_transition(target, false);
    MobileSkyShield::with_app(app, window, cx)
  });
  VisualTestContext::from_window(*window, cx).update(|window, cx| {
    let _ = window.draw(cx);
    let edge = window.scale_factor() * MIN_TOUCH_SIZE;
    let background: gpui::Hsla = rgb(GuiPalette::new(false).surface).into();

    // gpui 0.3 splits rounded quads into interior + edge strips with identical bounds.
    let mut targets = Vec::new();
    for quad in window.painted_quads() {
      if quad.background.as_solid() == Some(background)
        && quad.bounds.size.width.0 == edge
        && quad.bounds.size.height.0 == edge
        && !targets.contains(&quad.bounds)
      {
        targets.push(quad.bounds);
      }
    }
    assert_eq!(targets.len(), 2 * (CustomField::ALL.len() - 2));
  });
}

#[gpui::test]
fn saved_reduce_motion_setting_skips_splash_wait_and_reveal(cx: &mut gpui::TestAppContext) {
  use super::{AppState, MobileSkyShield, Screen};
  use gpui_kit::component::theme::{Theme, ThemeMode};

  cx.update(|cx| {
    gpui_kit::init(cx);
    Theme::change(ThemeMode::Light, None, cx);
  });
  let (game, cx) = cx.add_window_view(|window, cx| {
    let mut app = AppState::with_paths(Screen::Splash, None, None);
    app.settings.reduced_motion = true;
    MobileSkyShield::with_app(app, window, cx)
  });
  cx.update(|window, cx| {
    let _ = window.draw(cx);
    assert!(matches!(game.read(cx).app.screen, Screen::Splash));
    assert!(window.simulate_next_frame(cx) > 0);
    let _ = window.draw(cx);
    let game = game.read(cx);
    assert!(matches!(game.app.screen, Screen::Menu { .. }));
    assert!(game.app.transition.is_none());
  });
}

#[gpui::test]
fn actions_complete_active_transitions_before_running(cx: &mut gpui::TestAppContext) {
  use super::{AppState, Level, MobileSkyShield, Screen};

  cx.update(gpui_kit::init);
  let (game, cx) = cx.add_window_view(|window, cx| {
    let mut app = AppState::with_paths(Screen::Menu { selected: 0 }, None, None);
    app.settings.tutorial_completed = true;
    MobileSkyShield::with_app(app, window, cx)
  });
  cx.update(|_, cx| {
    game.update(cx, |game, cx| {
      game.begin_transition(Screen::Stats, cx);
      game.show_menu(cx);
      assert!(matches!(game.app.screen, Screen::Stats));
      assert!(matches!(
        game.app.transition.as_ref().unwrap().target,
        Screen::Menu { .. }
      ));

      game.start_game(Level::Medium, cx);
      assert!(matches!(
        game.app.mission().unwrap().config().level,
        Some(Level::Medium)
      ));
      assert!(matches!(
        game.app.transition.as_ref().unwrap().target,
        Screen::Playing
      ));
      game.finish_transition(cx);
      game.app.mark_playing_frame(std::time::Instant::now());
      let secret = game.app.mission().unwrap().round().secret;

      game.open_settings(cx);
      game.close_settings(cx);
      assert!(matches!(
        game.app.transition.as_ref().unwrap().target,
        Screen::Playing
      ));
      assert!(game.guess(secret, cx));
      assert_eq!(game.app.mission().unwrap().round().attempts, 1);

      game.begin_transition(Screen::Playing, cx);
      game.replay(cx);
      assert_eq!(game.app.mission().unwrap().round().attempts, 0);
    });
  });
}

#[gpui::test]
fn enabling_reduce_motion_setting_finishes_an_active_panel_transition(
  cx: &mut gpui::TestAppContext,
) {
  use super::{AppState, MobileSkyShield, Screen};
  use gpui_kit::component::theme::{Theme, ThemeMode};

  cx.update(|cx| {
    gpui_kit::init(cx);
    Theme::change(ThemeMode::Light, None, cx);
  });
  let (game, cx) = cx.add_window_view(|window, cx| {
    let app = AppState::with_paths(Screen::Menu { selected: 0 }, None, None);
    MobileSkyShield::with_app(app, window, cx)
  });
  cx.update(|window, cx| {
    game.update(cx, |game, cx| {
      game.begin_transition(Screen::Stats, cx);
      assert!(game.app.transition.is_some());
      game.app.settings.reduced_motion = true;
    });
    let _ = window.draw(cx);
    let game = game.read(cx);
    assert!(game.app.transition.is_none());
    assert!(matches!(game.app.screen, Screen::Stats));
  });
}

#[gpui::test]
fn enabling_reduce_motion_finishes_an_active_panel_transition(cx: &mut gpui::TestAppContext) {
  use super::{AppState, MobileSkyShield, Screen};
  use gpui_kit::component::theme::{Theme, ThemeMode};

  cx.update(|cx| {
    gpui_kit::init(cx);
    Theme::change(ThemeMode::Light, None, cx);
  });
  let (game, cx) = cx.add_window_view(|window, cx| {
    let app = AppState::with_paths(Screen::Menu { selected: 0 }, None, None);
    MobileSkyShield::with_app(app, window, cx)
  });
  cx.update(|window, cx| {
    game.update(cx, |game, cx| {
      game.begin_transition(Screen::Stats, cx);
      assert!(game.app.transition.is_some());
    });
    cx.set_reduce_motion(true);
    let _ = window.draw(cx);
    let game = game.read(cx);
    assert!(game.app.transition.is_none());
    assert!(matches!(game.app.screen, Screen::Stats));
  });
}

#[gpui::test]
fn reduced_motion_advances_mobile_mission_hits_and_result(cx: &mut gpui::TestAppContext) {
  use super::{AppState, Level, MobileSkyShield, Outcome, Phase, Screen};
  use gpui_kit::component::theme::{Theme, ThemeMode};

  cx.update(|cx| {
    gpui_kit::init(cx);
    Theme::change(ThemeMode::Light, None, cx);
    cx.set_reduce_motion(true);
  });
  let (game, cx) = cx.add_window_view(|window, cx| {
    let mut app = AppState::with_paths(Screen::Menu { selected: 0 }, None, None);
    app.settings.tutorial_completed = true;
    MobileSkyShield::with_app(app, window, cx)
  });
  cx.update(|window, cx| {
    game.update(cx, |game, cx| game.start_game(Level::Medium, cx));
    let _ = window.draw(cx);
    assert!(window.simulate_next_frame(cx) > 0);
    let _ = window.draw(cx);
    for hit in 1..=3 {
      game.update(cx, |game, cx| {
        let mission = game.app.mission().unwrap();
        assert_eq!(mission.phase(), Phase::Playing);
        assert_eq!(mission.target_index(), hit - 1);
        assert!(game.guess(mission.round().secret, cx));
        assert_eq!(game.app.mission().unwrap().phase(), Phase::HitFeedback);
      });
      let _ = window.draw(cx);
    }
    let app = &game.read(cx).app;
    assert_eq!(app.outcome(), Some(Outcome::Won));
    assert_eq!(app.stats.totals(None).hits, 3);
  });
}

#[gpui::test]
fn palette_changes_retarget_from_the_visible_color_and_respect_reduced_motion(
  cx: &mut gpui::TestAppContext,
) {
  use super::{AppState, MobileSkyShield, PALETTE_DURATION, Screen, ThemePref};
  use gpui_kit::component::theme::{Theme, ThemeMode};
  use std::time::Instant;

  cx.update(|cx| {
    gpui_kit::init(cx);
    Theme::change(ThemeMode::Light, None, cx);
  });
  let (game, cx) = cx.add_window_view(|window, cx| {
    MobileSkyShield::with_app(
      AppState::with_paths(Screen::Settings, None, None),
      window,
      cx,
    )
  });
  cx.update(|window, cx| {
    game.update(cx, |game, cx| {
      game.set_theme(ThemePref::MagmaSolstice, cx);
      let transition = game.palette_transition.as_mut().unwrap();
      transition.started = Instant::now() - PALETTE_DURATION / 2;
      let previous = super::PaletteTransition {
        from: transition.from,
        to: transition.to,
        started: transition.started,
      };
      game.set_theme(ThemePref::CypressGlacier, cx);
      let retargeted = game.palette_transition.as_ref().unwrap();
      assert_eq!(
        retargeted.from.background,
        previous.palette_at(retargeted.started).background
      );
      cx.set_reduce_motion(true);
    });
    let _ = window.draw(cx);
    assert!(game.read(cx).palette_transition.is_none());
    game.update(cx, |game, cx| {
      game.set_theme(ThemePref::AbyssArctic, cx);
      assert!(game.palette_transition.is_none());
    });
  });
}

#[gpui::test]
fn appearance_palette_retargets_and_respects_app_reduced_motion(cx: &mut gpui::TestAppContext) {
  use super::{AppState, AppearancePref, MobileSkyShield, PALETTE_DURATION, Screen};
  use gpui_kit::component::theme::{Theme, ThemeMode};
  use std::time::Instant;

  cx.update(|cx| {
    gpui_kit::init(cx);
    Theme::change(ThemeMode::Light, None, cx);
  });
  let (game, cx) = cx.add_window_view(|window, cx| {
    MobileSkyShield::with_app(
      AppState::with_paths(Screen::Settings, None, None),
      window,
      cx,
    )
  });
  cx.update(|window, cx| {
    game.update(cx, |game, cx| {
      game.set_appearance(AppearancePref::Dark, window, cx);
      let transition = game.palette_transition.as_mut().unwrap();
      transition.started = Instant::now() - PALETTE_DURATION / 2;
      let previous = super::PaletteTransition {
        from: transition.from,
        to: transition.to,
        started: transition.started,
      };
      game.set_appearance(AppearancePref::Light, window, cx);
      let retargeted = game.palette_transition.as_ref().unwrap();
      assert_eq!(
        retargeted.from.background,
        previous.palette_at(retargeted.started).background
      );
      game.app.settings.reduced_motion = true;
      game.set_appearance(AppearancePref::Dark, window, cx);
      assert!(game.palette_transition.is_none());
    });
  });
}

#[gpui::test]
fn appearance_override_keeps_the_theme_pair_and_auto_restores_ios_appearance(
  cx: &mut gpui::TestAppContext,
) {
  use super::{AppearancePref, ThemePref};
  use gpui_kit::component::theme::{Theme, ThemeMode};
  use skyshield_core::settings::Settings;

  cx.update(|cx| {
    gpui_kit::init(cx);
    Theme::change(ThemeMode::Light, None, cx);
  });
  let (settings, stats, dir) = temp_paths("ios-preferences");
  let (game, cx) = cx.add_window_view(|window, cx| {
    let app = test_state(settings.clone(), stats);
    super::MobileSkyShield::with_app(app, window, cx)
  });
  cx.update(|_, cx| {
    crate::IosPreferences {
      dark: true,
      reduce_motion: true,
    }
    .apply(cx);
  });
  cx.update(|_, cx| {
    assert!(Theme::global(cx).is_dark());
    assert!(cx.reduce_motion());
  });
  cx.update(|_, cx| {
    game.update(cx, |game, cx| game.set_theme(ThemePref::MagmaSolstice, cx));
    assert!(
      Theme::global(cx).is_dark(),
      "selecting a theme must not change appearance"
    );
  });
  cx.update(|window, cx| {
    game.update(cx, |game, cx| {
      game.set_appearance(AppearancePref::Light, window, cx)
    });
    assert!(!Theme::global(cx).is_dark());
  });
  cx.update(|_, cx| {
    crate::IosPreferences {
      dark: true,
      reduce_motion: false,
    }
    .apply(cx);
  });
  cx.update(|window, cx| {
    assert!(
      !Theme::global(cx).is_dark(),
      "the OS must not replace a manual override"
    );
    assert!(!cx.reduce_motion());
    game.update(cx, |game, cx| {
      game.set_appearance(AppearancePref::Auto, window, cx)
    });
    assert!(Theme::global(cx).is_dark());
  });
  cx.update(|window, cx| {
    game.update(cx, |game, cx| {
      game.set_appearance(AppearancePref::Dark, window, cx)
    });
  });
  cx.update(|_, cx| {
    crate::IosPreferences {
      dark: false,
      reduce_motion: false,
    }
    .apply(cx);
  });
  cx.update(|_, cx| assert!(Theme::global(cx).is_dark()));
  let saved = Settings::load(&settings);
  assert_eq!(saved.theme, Some(ThemePref::MagmaSolstice));
  assert_eq!(saved.appearance, AppearancePref::Dark);
  let _ = std::fs::remove_dir_all(dir);
}

#[gpui::test]
fn orientation_selection_is_persisted(cx: &mut gpui::TestAppContext) {
  use skyshield_core::settings::{OrientationPref, Settings};

  cx.update(gpui_kit::init);
  let (settings, stats, dir) = temp_paths("orientation");
  let (game, cx) = cx.add_window_view(|window, cx| {
    let app = test_state(settings.clone(), stats);
    super::MobileSkyShield::with_app(app, window, cx)
  });
  cx.update(|_, cx| {
    game.update(cx, |game, cx| {
      game.set_orientation(OrientationPref::Landscape, cx)
    });
  });
  assert_eq!(
    Settings::load(&settings).orientation,
    OrientationPref::Landscape
  );
  let _ = std::fs::remove_dir_all(dir);
}

#[gpui::test]
fn home_uses_a_grid_only_in_wide_viewports(cx: &mut gpui::TestAppContext) {
  use gpui::{VisualTestContext, px, size};

  cx.update(gpui_kit::init);
  for (name, width, height, wide) in [
    ("wide-home", 800.0, 480.0, true),
    ("narrow-home", 393.0, 763.0, false),
  ] {
    let (settings, stats, dir) = temp_paths(name);
    let window = cx.open_window(size(px(width), px(height)), |window, cx| {
      super::MobileSkyShield::with_app(test_state(settings, stats), window, cx)
    });
    let mut visual = VisualTestContext::from_window(*window, cx);
    visual.update(|window, cx| {
      let _ = window.draw(cx);
    });
    let brand = visual.debug_bounds("home-brand").unwrap();
    let daily = visual.debug_bounds("home-daily").unwrap();
    let first = visual.debug_bounds("home-card-0").unwrap();
    let second = visual.debug_bounds("home-card-1").unwrap();
    let third = visual.debug_bounds("home-card-2").unwrap();
    let custom = visual.debug_bounds("home-card-4").unwrap();
    let footer = visual.debug_bounds("home-links-footer").unwrap();
    assert!(brand.bottom() <= daily.top());
    assert_eq!(daily.top(), custom.top());
    assert!(daily.right() <= custom.left());
    assert!(custom.bottom() <= first.top());
    if wide {
      assert_eq!(first.top(), second.top());
      assert!(first.right() <= second.left());
      assert!(first.bottom() <= third.top());
      assert_eq!(daily.left(), first.left());
      assert_eq!(custom.right(), second.right());
      assert!((f32::from(brand.left() + brand.size.width / 2.0) - width / 2.0).abs() < 1.0);
    } else {
      assert_eq!(daily.left(), first.left());
      assert_eq!(custom.right(), first.right());
      assert!(first.bottom() <= second.top());
      assert!(second.bottom() <= third.top());
    }
    let nav = visual.debug_bounds("bottom-nav").unwrap();
    assert!(footer.bottom() <= nav.top());
    let _ = std::fs::remove_dir_all(dir);
  }
}

#[gpui::test]
fn home_footer_links_and_version_fit_above_the_safe_area(cx: &mut gpui::TestAppContext) {
  use super::MobileSkyShield;
  use gpui::{VisualTestContext, px, size};

  cx.update(gpui_kit::init);
  let (settings, stats, dir) = temp_paths("home-footer-fit");
  let viewport = size(px(393.0), px(763.0));
  let window = cx.open_window(viewport, |window, cx| {
    let app = test_state(settings, stats);
    MobileSkyShield::with_app(app, window, cx)
  });
  let mut visual = VisualTestContext::from_window(*window, cx);
  visual.update(|window, cx| {
    let _ = window.draw(cx);
  });
  let scroll = visual.debug_bounds("home-scroll").expect("scroll area");
  let footer = visual
    .debug_bounds("home-links-footer")
    .expect("links footer");
  let site = visual
    .debug_bounds("home-site-link")
    .expect("home site link must be laid out");
  let version = visual
    .debug_bounds("home-version")
    .expect("home version must be laid out");
  assert!(
    scroll.bottom() <= footer.top(),
    "scroll: {scroll:?}, footer: {footer:?}"
  );
  assert!(site.bottom() <= viewport.height, "site: {site:?}");
  assert!(version.bottom() <= viewport.height, "version: {version:?}");
  assert!(
    site.right() < version.left(),
    "site: {site:?}, version: {version:?}"
  );
  window
    .update(cx, |game, _, cx| {
      game
        .menu_scroll
        .set_offset(gpui::point(px(0.0), px(-150.0)));
      cx.notify();
    })
    .unwrap();
  visual.update(|window, cx| {
    let _ = window.draw(cx);
  });
  assert_eq!(visual.debug_bounds("home-links-footer"), Some(footer));
  assert!(visual.debug_bounds("home-brand").unwrap().top() < scroll.top());
  window
    .update(cx, |game, _, _| {
      assert_eq!(game.menu_scroll.max_offset().x, px(0.0));
    })
    .unwrap();
  let _ = std::fs::remove_dir_all(dir);
}

#[gpui::test]
fn home_profile_and_bottom_nav_tabs_are_accessible(cx: &mut gpui::TestAppContext) {
  use super::MobileSkyShield;
  use gpui::{VisualTestContext, px, size};

  cx.update(gpui_kit::init);
  let (settings, stats, dir) = temp_paths("home-profile-nav");
  let viewport = size(px(393.0), px(763.0));
  let window = cx.open_window(viewport, |window, cx| {
    let app = test_state(settings, stats);
    MobileSkyShield::with_app(app, window, cx)
  });
  let mut visual = VisualTestContext::from_window(*window, cx);
  visual.update(|window, cx| {
    let _ = window.draw(cx);
  });
  let brand = visual.debug_bounds("home-brand").expect("home brand");
  let profile = visual.debug_bounds("home-profile").expect("profile button");
  assert!(profile.top() >= brand.top() && profile.right() <= brand.right());
  assert!(visual.debug_bounds("profile-dot").is_none());

  let nav = visual.debug_bounds("bottom-nav").expect("bottom nav");
  let play = visual.debug_bounds("nav-tab-play").expect("play tab");
  let progress = visual
    .debug_bounds("nav-tab-progress")
    .expect("progress tab");
  let leaderboard = visual
    .debug_bounds("nav-tab-leaderboard")
    .expect("leaderboard tab");
  let settings_tab = visual
    .debug_bounds("nav-tab-settings")
    .expect("settings tab");
  assert!(play.right() <= progress.left());
  assert!(progress.right() <= leaderboard.left());
  assert!(leaderboard.right() <= settings_tab.left());
  assert!(nav.bottom() <= viewport.height);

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
  visual.update(|window, cx| {
    let _ = window.draw(cx);
  });
  assert!(visual.debug_bounds("profile-dot").is_some());
  let _ = std::fs::remove_dir_all(dir);
}

#[gpui::test]
fn bottom_nav_visibility_matches_screen_contract(cx: &mut gpui::TestAppContext) {
  use super::{AppState, Level, MobileSkyShield, Screen};
  use gpui::{VisualTestContext, px, size};
  use skyshield_core::game::mission::MissionConfig;

  cx.update(gpui_kit::init);
  let visible_screens = [
    Screen::Menu { selected: 0 },
    Screen::Stats,
    Screen::Leaderboard,
    Screen::Settings,
    Screen::Profile,
    Screen::CustomSetup(MissionConfig::preset(Level::Easy)),
  ];
  for screen in visible_screens {
    let window = cx.open_window(size(px(393.0), px(763.0)), |window, cx| {
      MobileSkyShield::with_app(AppState::with_paths(screen, None, None), window, cx)
    });
    let mut visual = VisualTestContext::from_window(*window, cx);
    visual.update(|window, cx| {
      let _ = window.draw(cx);
    });
    assert!(
      visual.debug_bounds("bottom-nav").is_some(),
      "bottom-nav must be visible on this screen"
    );
  }

  let hidden_window = cx.open_window(size(px(393.0), px(763.0)), |window, cx| {
    let mut app = AppState::with_paths(Screen::Menu { selected: 0 }, None, None);
    app.start_game(Level::Easy, false);
    MobileSkyShield::with_app(app, window, cx)
  });
  let mut visual = VisualTestContext::from_window(*hidden_window, cx);
  visual.update(|window, cx| {
    let _ = window.draw(cx);
  });
  assert!(visual.debug_bounds("bottom-nav").is_none());

  let splash_window = cx.open_window(size(px(393.0), px(763.0)), |window, cx| {
    MobileSkyShield::with_app(AppState::with_paths(Screen::Splash, None, None), window, cx)
  });
  let mut visual = VisualTestContext::from_window(*splash_window, cx);
  visual.update(|window, cx| {
    let _ = window.draw(cx);
  });
  assert!(visual.debug_bounds("bottom-nav").is_none());
}

#[gpui::test]
fn tutorial_flow_renders_offer_spotlight_and_completion(cx: &mut gpui::TestAppContext) {
  use super::{AppState, Level, MobileSkyShield, Screen};
  use gpui_kit::component::theme::{Theme, ThemeMode};
  use skyshield_core::tutorial::TutorialStep;

  cx.update(|cx| {
    gpui_kit::init(cx);
    Theme::change(ThemeMode::Light, None, cx);
  });
  let (game, cx) = cx.add_window_view(|window, cx| {
    let app = AppState::with_paths(Screen::Menu { selected: 0 }, None, None);
    MobileSkyShield::with_app(app, window, cx)
  });
  cx.update(|window, cx| {
    let _ = window.draw(cx);
    game.update(cx, |game, cx| game.start_game(Level::Easy, cx));
    let _ = window.draw(cx);
    assert!(game.read(cx).app.tutorial_offer_pending());

    game.update(cx, |game, cx| {
      game.accept_tutorial(cx);
      game.finish_transition(cx);
    });
    let _ = window.draw(cx);
    assert_eq!(
      game.read(cx).app.tutorial_step(),
      Some(TutorialStep::Objective)
    );
    for expected in [
      TutorialStep::Radar,
      TutorialStep::Help,
      TutorialStep::Attempts,
      TutorialStep::Countdown,
      TutorialStep::Range,
      TutorialStep::Options,
    ] {
      game.update(cx, |game, cx| {
        game.app.tutorial_next(std::time::Instant::now());
        cx.notify();
      });
      let _ = window.draw(cx);
      assert_eq!(game.read(cx).app.tutorial_step(), Some(expected));
    }
    game.update(cx, |game, cx| {
      game.app.tutorial_next(std::time::Instant::now());
      cx.notify();
    });
    let _ = window.draw(cx);
    game.update(cx, |game, cx| {
      assert_eq!(game.app.tutorial_step(), Some(TutorialStep::Destroy));
      assert!(game.hint_bounds.borrow().is_some());
      let mission = game.app.mission().unwrap();
      assert_eq!(mission.config().min, 1);
      assert_eq!(mission.config().max, 30);
      assert_eq!(mission.config().target_count, 2);
      assert_eq!(mission.round().current_buttons().len(), 20);
      game.app.mark_playing_frame(std::time::Instant::now());
      cx.notify();
    });
    let _ = window.draw(cx);

    game.update(cx, |game, cx| {
      assert_eq!(game.app.tutorial_step(), Some(TutorialStep::Destroy));
      let secret = game.app.mission().unwrap().round().secret;
      assert!(game.guess(secret, cx));
      game.app.advance_mission(std::time::Instant::now(), true);
      assert_eq!(game.app.tutorial_step(), Some(TutorialStep::SecondTarget));
      game.app.tutorial_next(std::time::Instant::now());
      let round = game.app.mission().unwrap().round();
      let next_secret = round.secret;
      let wrong = *round
        .current_buttons()
        .iter()
        .find(|&&number| number != next_secret)
        .expect("tutorial offers a wrong choice");
      assert!(game.guess(wrong, cx));
      assert_eq!(game.app.tutorial_step(), Some(TutorialStep::Independent));
      assert!(game.guess(next_secret, cx));
      game.app.advance_mission(std::time::Instant::now(), true);
      cx.notify();
    });
    let _ = window.draw(cx);
    assert_eq!(
      game.read(cx).app.tutorial_step(),
      Some(TutorialStep::Completed)
    );
    assert!(game.read(cx).app.settings.tutorial_completed);
    game.update(cx, |game, cx| {
      assert!(!game.system_back(window, cx));
      assert!(matches!(game.app.screen, Screen::Playing));
      assert_eq!(game.app.tutorial_step(), Some(TutorialStep::Completed));
      assert!(game.app.transition.is_none());
      game.finish_tutorial(cx);
      game.finish_transition(cx);
    });
    let _ = window.draw(cx);
    assert!(matches!(game.read(cx).app.screen, Screen::Menu { .. }));
    assert!(game.read(cx).app.tutorial_step().is_none());
  });
}

#[gpui::test]
fn tutorial_continue_and_hint_cancel_respond_to_clicks(cx: &mut gpui::TestAppContext) {
  use super::{MobileSkyShield, TutorialStep};
  use gpui::{AppContext, Modifiers, px, size};
  use std::time::Instant;

  cx.update(|cx| {
    gpui_kit::init(cx);
    cx.set_reduce_motion(true);
  });
  let (settings, stats, dir) = temp_paths("mobile-tutorial-interactions");
  let mut host = None;
  let (_, visual) = cx.add_window_view(|window, cx| {
    let mut app = test_state(settings, stats);
    app.set_window_active(true);
    assert!(app.start_tutorial(false));
    let now = Instant::now();
    app.mark_playing_frame(now);
    for _ in 0..7 {
      app.tutorial_next(now);
    }
    let view = cx.new(|cx| MobileSkyShield::with_app(app, window, cx));
    host = Some(view.clone());
    gpui_kit::component::Root::new(view, window, cx)
  });
  let host = host.unwrap();
  visual.simulate_resize(size(px(320.0), px(600.0)));
  visual.update(|window, cx| window.draw(cx).clear(cx));
  let hint = visual.update(|_, cx| (*host.read(cx).hint_bounds.borrow()).expect("hint button"));
  visual.simulate_click(hint.center(), Modifiers::default());
  visual.update(|window, cx| {
    window.draw(cx).clear(cx);
    assert!(host.read(cx).app.hint_menu_open());
  });
  let panel = visual
    .debug_bounds("mission-help-panel")
    .expect("hint panel");
  visual.simulate_click(
    gpui::point(panel.center().x, panel.bottom() - px(38.0)),
    Modifiers::default(),
  );
  visual.update(|window, cx| {
    window.draw(cx).clear(cx);
    let app = &host.read(cx).app;
    assert!(!app.hint_menu_open());
    assert_eq!(app.mission().unwrap().hint(), None);
    assert_eq!(app.tutorial_step(), Some(TutorialStep::Destroy));
  });
  visual.update(|window, cx| {
    host.update(cx, |game, cx| {
      let secret = game.app.mission().unwrap().round().secret;
      assert!(game.guess(secret, cx));
      game.app.advance_mission(Instant::now(), true);
      assert_eq!(game.app.tutorial_step(), Some(TutorialStep::SecondTarget));
      cx.notify();
    });
    window.draw(cx).clear(cx);
  });
  let tooltip = visual
    .debug_bounds("tutorial-tooltip")
    .expect("tutorial tooltip");
  visual.simulate_click(
    gpui::point(tooltip.center().x, tooltip.bottom() - px(25.0)),
    Modifiers::default(),
  );
  visual.update(|window, cx| {
    window.draw(cx).clear(cx);
    let app = &host.read(cx).app;
    assert_eq!(app.tutorial_step(), Some(TutorialStep::Independent));
    assert!(app.accepts_guesses());
  });
  let _ = std::fs::remove_dir_all(dir);
}

#[gpui::test]
fn tutorial_spotlight_tracks_radar_after_resize(cx: &mut gpui::TestAppContext) {
  use super::{AppState, Level, MobileSkyShield, Screen};
  use gpui::{VisualTestContext, px, size};
  use skyshield_core::tutorial::TutorialStep;

  cx.update(gpui_kit::init);
  let window = cx.open_window(size(px(320.0), px(900.0)), |window, cx| {
    let app = AppState::with_paths(Screen::Menu { selected: 0 }, None, None);
    MobileSkyShield::with_app(app, window, cx)
  });
  let mut visual = VisualTestContext::from_window(*window, cx);
  visual.update(|window, cx| {
    let _ = window.draw(cx);
  });
  window
    .update(&mut visual, |game, _, cx| {
      game.start_game(Level::Easy, cx);
      game.accept_tutorial(cx);
      game.finish_transition(cx);
      game.app.tutorial_next(std::time::Instant::now());
      cx.notify();
    })
    .unwrap();
  visual.update(|window, cx| {
    let _ = window.draw(cx);
  });
  let before = window
    .update(&mut visual, |game, _, _| {
      assert_eq!(game.app.tutorial_step(), Some(TutorialStep::Radar));
      game.tutorial_target_bounds().expect("radar bounds")
    })
    .unwrap();
  cx.simulate_window_resize(window.into(), size(px(360.0), px(900.0)));
  visual.update(|window, cx| {
    let _ = window.draw(cx);
  });
  let after = window
    .update(&mut visual, |game, _, _| {
      game.tutorial_target_bounds().expect("resized radar bounds")
    })
    .unwrap();
  assert!(before.origin.x >= px(0.0) && before.origin.x + before.size.width <= px(320.0));
  assert!(after.origin.x >= px(0.0) && after.origin.x + after.size.width <= px(360.0));
  assert!(after.origin.y >= px(0.0) && after.origin.y + after.size.height <= px(900.0));
  assert!((f32::from(before.center().x) - 160.0).abs() < 1.0);
  assert!((f32::from(after.center().x) - 180.0).abs() < 1.0);
}

#[gpui::test]
fn home_profile_matches_panel_heading_button_top(cx: &mut gpui::TestAppContext) {
  use super::{MobileSkyShield, Screen};
  use gpui::{VisualTestContext, px, size};
  use skyshield_core::game::mission::MissionConfig;

  cx.update(gpui_kit::init);
  let (settings, stats, dir) = temp_paths("home-profile-align");
  let viewport = size(px(369.0), px(821.0));
  let window = cx.open_window(viewport, |window, cx| {
    let app = test_state(settings, stats);
    MobileSkyShield::with_app(app, window, cx)
  });
  let mut visual = VisualTestContext::from_window(*window, cx);
  visual.update(|window, cx| {
    let _ = window.draw(cx);
  });
  let home_profile = visual.debug_bounds("home-profile").expect("home profile");

  window
    .update(&mut visual, |game, window, cx| {
      let config = MissionConfig::preset(skyshield_core::game::Level::Easy);
      game.movement_picker = MobileSkyShield::movement_picker(config, window, cx);
      game.time_slider = MobileSkyShield::time_slider(0, cx);
      game.app.screen = Screen::CustomSetup(config);
      game.app.transition = None;
      cx.notify();
    })
    .unwrap();
  visual.update(|window, cx| {
    let _ = window.draw(cx);
  });
  let custom_copy = visual
    .debug_bounds("custom-copy-code")
    .expect("custom copy button");

  assert!(
    (f32::from(home_profile.top()) - f32::from(custom_copy.top())).abs() < 1.0,
    "home profile top {:?} should match panel heading button top {:?}",
    home_profile.top(),
    custom_copy.top(),
  );
  assert!(
    (f32::from(home_profile.right()) - f32::from(custom_copy.right())).abs() < 1.0,
    "home profile right {:?} should match panel heading button right {:?}",
    home_profile.right(),
    custom_copy.right(),
  );
  let _ = std::fs::remove_dir_all(dir);
}

#[gpui::test]
fn home_scroll_does_not_overflow_when_cards_fit(cx: &mut gpui::TestAppContext) {
  use super::MobileSkyShield;
  use gpui::{VisualTestContext, px, size};

  cx.update(gpui_kit::init);
  let (settings, stats, dir) = temp_paths("home-scroll-no-overflow");
  // Viewport height leaves ~6px below the last card after header + bottom chrome.
  let viewport = size(px(393.0), px(804.0));
  let window = cx.open_window(viewport, |window, cx| {
    let app = test_state(settings, stats);
    MobileSkyShield::with_app(app, window, cx)
  });
  let mut visual = VisualTestContext::from_window(*window, cx);
  visual.update(|window, cx| {
    let _ = window.draw(cx);
  });
  window
    .update(cx, |game, _, _| {
      let max_offset = game.menu_scroll.max_offset().y;
      assert_eq!(
        max_offset,
        px(0.0),
        "home scroll should not overflow when all cards fit; max_offset.y = {max_offset:?}"
      );
    })
    .unwrap();
  let _ = std::fs::remove_dir_all(dir);
}
