use crate::gui_theme::GuiPalette;
use gpui::{
  InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div, px, rgb,
  svg,
};
use rust_i18n::t;
use skyshield_core::{app::VERSION_LABEL, feedback::FEEDBACK_ENDPOINT};

// Parked beside the version text, so the bug-report action shrinks to badge scale.
const MINI_ICON_SIZE: f32 = 16.0;
const HIT_SIZE: f32 = 44.0;
const ICON_PADDING: f32 = 4.0;
const ICON_DIM: f32 = 0.55;
const BUG_ICON: &[u8] = include_bytes!("../assets/neboshchyt/icons/bug.svg");

/// Version label with the dimmed bug-report link beside it; shown bottom-right on every screen.
pub fn version_badge(palette: GuiPalette) -> impl IntoElement {
  version_badge_with_endpoint(palette, FEEDBACK_ENDPOINT)
}

fn version_badge_with_endpoint(
  palette: GuiPalette,
  endpoint: Option<&'static str>,
) -> impl IntoElement {
  div()
    .flex()
    .items_center()
    .gap(px(2.0))
    .text_xs()
    .text_color(rgb(palette.muted))
    .child(
      div()
        .debug_selector(|| "home-version".into())
        .child(VERSION_LABEL),
    )
    .child(
      div()
        .id("home-bug-link")
        .debug_selector(|| "home-bug-link".into())
        .group("home-bug-link")
        .h(px(HIT_SIZE))
        .min_h(px(HIT_SIZE))
        .px(px(ICON_PADDING))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .aria_label(t!("menu.bug_report_label").to_string())
        .on_click(move |_, window, cx| {
          crate::feedback::open_with_endpoint(endpoint, palette, window, cx);
        })
        .child(
          svg()
            .data(BUG_ICON)
            .w(px(MINI_ICON_SIZE))
            .h(px(MINI_ICON_SIZE))
            .flex_shrink_0()
            .text_color(rgb(palette.muted))
            .opacity(ICON_DIM)
            .group_hover("home-bug-link", |style| {
              style.text_color(rgb(palette.hot)).opacity(1.0)
            }),
        ),
    )
}

#[cfg(test)]
mod tests {
  use super::*;
  use gpui::{
    AppContext, Context, Modifiers, Render, TestAppContext, VisualTestContext, Window, size,
  };

  struct Fixture(Option<&'static str>);

  impl Render for Fixture {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
      div()
        .id("version-badge-fixture")
        .tab_group()
        .relative()
        .size_full()
        .child(version_badge_with_endpoint(GuiPalette::new(false), self.0))
    }
  }

  #[gpui::test]
  fn configured_version_badge_opens_feedback_dialog(cx: &mut TestAppContext) {
    cx.update(|cx| {
      gpui_kit::init(cx);
      cx.set_reduce_motion(true);
    });
    let (_, visual) = cx.add_window_view(|window, cx| {
      let view = cx.new(|_| Fixture(Some("https://example.com/feedback")));
      gpui_kit::component::Root::new(view, window, cx)
    });
    visual.simulate_resize(size(px(800.), px(900.)));
    visual.update(|window, cx| window.draw(cx).clear(cx));
    let bounds = visual
      .debug_bounds("home-bug-link")
      .expect("bug report button");
    visual.simulate_click(bounds.center(), Modifiers::default());
    visual.run_until_parked();
    visual.update(|window, cx| window.draw(cx).clear(cx));
    visual.update(|window, cx| window.draw(cx).clear(cx));
    assert!(visual.debug_bounds("feedback-send").is_some());
    assert_eq!(visual.opened_url(), None);
  }

  #[gpui::test]
  fn unconfigured_version_badge_opens_the_bug_report_form(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let window = cx.open_window(size(px(430.0), px(880.0)), |_, _| Fixture(None));
    let mut visual = VisualTestContext::from_window(*window, cx);
    visual.update(|window, cx| {
      let _ = window.draw(cx);
    });
    let bounds = visual
      .debug_bounds("home-bug-link")
      .expect("bug report link must be laid out");
    visual.simulate_click(bounds.center(), Modifiers::default());
    assert_eq!(
      visual.opened_url().as_deref(),
      Some(skyshield_core::app::BUG_REPORT_URL)
    );
    let version = visual.debug_bounds("home-version").expect("version badge");
    let bug = visual.debug_bounds("home-bug-link").expect("bug link");
    assert_eq!(
      bug.size,
      size(px(MINI_ICON_SIZE + 2.0 * ICON_PADDING), px(HIT_SIZE))
    );
    assert!(
      version.right() <= bug.left(),
      "version: {version:?}, bug: {bug:?}"
    );
  }
}
