use super::settings::{panel_heading, panel_scroll};
use super::*;
use skyshield_components::controls::button::{BackButtonVariant, back_button};

impl MobileSkyShield {
  pub(super) fn render_stats(
    &self,
    available: (f32, f32),
    palette: GuiPalette,
    cx: &mut Context<Self>,
  ) -> gpui::AnyElement {
    let back = back_button(
      "mobile-stats-back",
      t!("common.back").to_string(),
      palette,
      BackButtonVariant::Icon,
      cx,
    )
    .on_click(cx.listener(|this, _, _, cx| this.show_menu(cx)));
    let reset = div()
      .id("mobile-stats-reset")
      .size(px(44.0))
      .flex_none()
      .flex()
      .items_center()
      .justify_center()
      .rounded(px(12.0))
      .bg(rgb(palette.surface))
      .border_1()
      .border_color(rgb(palette.hot))
      .text_lg()
      .text_color(rgb(palette.hot))
      .font(mission_assets::icon_font())
      .cursor_pointer()
      .child("↺")
      .tooltip(|window, cx| {
        gpui_kit::component::tooltip::Tooltip::new(t!("stats.reset").to_string()).build(window, cx)
      })
      .on_click(cx.listener(|this, _, _, cx| {
        this.confirm_stats_reset = true;
        cx.notify();
      }));

    panel_scroll("stats-scroll")
      .pb(px(60.0))
      .child(skyshield_components::screens::stats::content(
        &self.app,
        palette,
        available,
        panel_heading(palette, t!("achievements.title").to_string(), back),
        reset,
      ))
      .into_any_element()
  }
}

#[cfg(all(test, feature = "test-support"))]
#[gpui::test]
fn stats_and_achievements_adapt_to_the_viewport(cx: &mut gpui::TestAppContext) {
  use gpui::{VisualTestContext, size};

  cx.update(gpui_kit::init);
  for (width, height, wide) in [(800.0, 1200.0, true), (430.0, 1200.0, false)] {
    let window = cx.open_window(size(px(width), px(height)), |window, cx| {
      let app = AppState::with_paths(Screen::Stats, None, None);
      MobileSkyShield::with_app(app, window, cx)
    });
    let mut visual = VisualTestContext::from_window(*window, cx);
    visual.update(|window, cx| {
      let _ = window.draw(cx);
    });
    let stats = visual.debug_bounds("stats-left-column").expect("stats");
    let achievements = visual
      .debug_bounds("stats-right-column")
      .expect("achievements");
    if wide {
      assert!(stats.right() <= achievements.left());
      assert_eq!(stats.top(), achievements.top());
    } else {
      assert!(stats.bottom() <= achievements.top());
      assert_eq!(stats.left(), achievements.left());
    }
  }
}

#[cfg(all(test, feature = "test-support"))]
#[test]
fn last_achievement_clears_version_badge_at_scroll_bottom() {
  skyshield_locales::run_isolated_test!(
    last_achievement_clears_version_badge_at_scroll_bottom_isolated
  );
}

#[cfg(all(test, feature = "test-support"))]
#[gpui::test]
#[ignore = "run in its own process by the wrapper above"]
fn last_achievement_clears_version_badge_at_scroll_bottom_isolated(cx: &mut gpui::TestAppContext) {
  use gpui::{TouchEvent, TouchId, TouchPhase, VisualTestContext, point, size};

  cx.update(gpui_kit::init);
  let original_locale = rust_i18n::locale();
  for locale in ["en", "uk", "fr", "es", "pl"] {
    rust_i18n::set_locale(locale);
    for touch in [false, true] {
      let window = cx.open_window(size(px(393.0), px(500.0)), |window, cx| {
        MobileSkyShield::with_app(AppState::with_paths(Screen::Stats, None, None), window, cx)
      });
      let mut visual = VisualTestContext::from_window(*window, cx);
      visual.update(|window, cx| {
        let _ = window.draw(cx);
      });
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
      let swipe = |visual: &mut VisualTestContext| {
        for (phase, y) in [
          (TouchPhase::Started, 340.0),
          (TouchPhase::Moved, 100.0),
          (TouchPhase::Ended, 100.0),
        ] {
          visual.simulate_event(TouchEvent {
            id: TouchId(1),
            phase,
            position: point(px(180.0), px(y)),
            predicted_position: None,
            force: None,
          });
        }
        visual.update(|window, cx| {
          let _ = window.draw(cx);
        });
      };
      if touch {
        for _ in 0..20 {
          swipe(&mut visual);
        }
      } else {
        visual.simulate_event(scroll.clone());
        visual.update(|window, cx| {
          let _ = window.draw(cx);
        });
      }
      let last = visual
        .debug_bounds("achievement-cell-game_launched_100")
        .unwrap();
      assert!(
        last.top() < initial.top(),
        "{locale} touch={touch}: did not scroll (initial={initial:?}, last={last:?})"
      );
      if touch {
        swipe(&mut visual);
      } else {
        visual.simulate_event(scroll);
        visual.update(|window, cx| {
          let _ = window.draw(cx);
        });
      }
      assert_eq!(
        visual.debug_bounds("achievement-cell-game_launched_100"),
        Some(last)
      );
      let badge = visual.debug_bounds("home-bug-link").unwrap();
      assert!(
        last.top() >= px(0.0) && last.bottom() <= badge.top(),
        "{locale}, touch={touch}: {last:?} vs {badge:?}"
      );
    }
  }
  rust_i18n::set_locale(&original_locale);
}

#[cfg(all(test, feature = "test-support"))]
#[gpui::test]
fn stats_keep_two_summary_columns_at_narrow_width(cx: &mut gpui::TestAppContext) {
  use gpui::{VisualTestContext, size};
  use gpui_kit::component::theme::{Theme, ThemeMode};

  cx.update(|cx| {
    gpui_kit::init(cx);
    Theme::change(ThemeMode::Light, None, cx);
  });
  let window = cx.open_window(size(px(320.0), px(600.0)), |window, cx| {
    let app = AppState::with_paths(Screen::Stats, None, None);
    MobileSkyShield::with_app(app, window, cx)
  });
  VisualTestContext::from_window(*window, cx).update(|window, cx| {
    let _ = window.draw(cx);
    let scale = window.scale_factor();
    let mut cards: Vec<_> = window
      .painted_quads()
      .into_iter()
      .filter(|quad| {
        quad.border_widths.top.0 > 0.0
          && quad.bounds.size.height.0 >= 84.0 * scale
          && quad.bounds.size.width.0 < 160.0 * scale
      })
      .map(|quad| quad.bounds)
      .collect();
    cards.sort_by(|a, b| {
      a.top()
        .0
        .total_cmp(&b.top().0)
        .then(a.left().0.total_cmp(&b.left().0))
    });
    cards.dedup();
    let [first, second, third, fourth] = cards.as_slice() else {
      panic!("expected four summary cards: {cards:?}");
    };
    assert_eq!(first.top(), second.top());
    assert_eq!(third.top(), fourth.top());
    assert!(first.bottom() < third.top());
    assert_eq!(first.left(), third.left());
    assert_eq!(second.left(), fourth.left());
    assert!(fourth.right().0 <= 320.0 * scale);
  });
}
