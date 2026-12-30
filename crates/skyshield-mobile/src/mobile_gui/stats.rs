use super::settings::{panel_heading, panel_scroll};
use super::*;
use skyshield_components::controls::button::{BackButtonVariant, back_button, reset_button};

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
    let reset = reset_button("mobile-stats-reset", t!("stats.reset").to_string(), palette)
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
        panel_heading(palette, t!("stats.title").to_string(), back),
        reset,
      ))
      .into_any_element()
  }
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
