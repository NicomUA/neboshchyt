use crate::gui_theme::{GuiPalette, border_strong};
use gpui::{FontWeight, InteractiveElement, ParentElement, Styled, div, px, rgb, rgba};
use gpui_kit::{
  Image, ImageFormat, ImageSource, ObjectFit, RenderImage, StyledImage, SvgRenderer, img,
};
use rust_i18n::t;
use skyshield_core::achievements::{AchievementId, Achievements};
use std::sync::{Arc, OnceLock};

pub(crate) fn label(id: AchievementId, field: &str) -> String {
  let key = format!("achievements.{}.{}", id.id(), field);
  t!(&key).to_string()
}

pub fn grid(achievements: &Achievements, palette: GuiPalette) -> gpui::Div {
  let mut grid = div().grid().grid_cols(2).flex_shrink_0().gap(px(10.0));
  for id in AchievementId::ALL {
    let unlocked = achievements.is_unlocked(id);
    let secret = id.is_secret() && !unlocked;
    let title = if secret {
      t!("achievements.secret.name").to_string()
    } else {
      label(id, "name")
    };
    let description = if secret {
      t!("achievements.secret.description").to_string()
    } else {
      label(id, "description")
    };
    let border = if unlocked {
      palette.accent
    } else {
      palette.muted
    };
    let title_color = if unlocked {
      palette.foreground
    } else {
      palette.muted
    };
    grid = grid.child(
      div()
        .debug_selector(move || format!("achievement-cell-{}", id.id()))
        .min_w(px(0.0))
        .h(px(128.0))
        .p(px(8.0))
        .rounded(px(14.0))
        .border_1()
        .border_color(rgba(border_strong(border)))
        .bg(rgb(palette.surface))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(4.0))
        .text_color(rgb(palette.foreground))
        .child(
          div()
            .debug_selector(move || format!("achievement-icon-{}", id.id()))
            .size(px(36.0))
            .flex_shrink_0()
            .children(
              icon(if secret { None } else { Some(id) }, !unlocked).map(|image| image.size_full()),
            ),
        )
        .child(
          div()
            .debug_selector(move || format!("achievement-text-{}", id.id()))
            .w_full()
            .min_w(px(0.0))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(2.0))
            .text_center()
            .child(
              div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(title_color))
                .child(title),
            )
            .child(
              div()
                .text_xs()
                .text_color(rgb(palette.muted))
                .child(description),
            ),
        ),
    );
  }
  grid
}

pub fn toast(id: AchievementId, palette: GuiPalette) -> gpui::Div {
  let name = label(id, "name");
  div()
    .flex()
    .items_center()
    .gap(px(10.0))
    .p(px(12.0))
    .rounded(px(14.0))
    .border_1()
    .border_color(rgb(palette.accent))
    .bg(rgb(palette.surface_elevated))
    .text_color(rgb(palette.foreground))
    .children(icon(Some(id), false).map(|image| image.size(px(32.0))))
    .child(
      div()
        .min_w(px(0.0))
        .text_sm()
        .child(t!("achievements.toast", name = name).to_string()),
    )
}

pub fn locked_toast(id: AchievementId, palette: GuiPalette) -> gpui::Div {
  let name = label(id, "name");
  let description = label(id, "description");
  div()
    .flex()
    .items_center()
    .gap(px(10.0))
    .p(px(12.0))
    .rounded(px(14.0))
    .border_1()
    .border_color(rgb(palette.muted))
    .bg(rgb(palette.surface_elevated))
    .text_color(rgb(palette.foreground))
    .children(icon(Some(id), true).map(|image| image.size(px(32.0))))
    .child(
      div()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(div().text_sm().child(name))
        .child(
          div()
            .text_xs()
            .text_color(rgb(palette.muted))
            .child(description),
        ),
    )
}

pub fn prewarm() {
  for mono in [false, true] {
    for id in AchievementId::ALL {
      let _ = icon(Some(id), mono);
    }
    let _ = icon(None, mono);
  }
}

pub(crate) fn icon(id: Option<AchievementId>, mono: bool) -> Option<gpui::Img> {
  static ICONS: [[OnceLock<Option<Arc<RenderImage>>>; 12]; 2] =
    [const { [const { OnceLock::new() }; 12] }; 2];
  let index = id
    .and_then(|id| AchievementId::ALL.iter().position(|&item| item == id))
    .unwrap_or(11);
  let image = ICONS[usize::from(mono)][index].get_or_init(|| {
    macro_rules! asset {
      ($name:literal) => {{
        if mono {
          include_bytes!(concat!(
            "../assets/neboshchyt/achievements/",
            $name,
            "_mono.png"
          ))
          .as_slice()
        } else {
          include_bytes!(concat!("../assets/neboshchyt/achievements/", $name, ".png")).as_slice()
        }
      }};
    }
    let bytes = match id {
      Some(AchievementId::FirstContact) => asset!("first_contact"),
      Some(AchievementId::MissionsCompleted5) => asset!("missions_completed_5"),
      Some(AchievementId::FirstVictory) => asset!("first_victory"),
      Some(AchievementId::TargetsDestroyed10) => asset!("targets_destroyed_10"),
      Some(AchievementId::TargetsDestroyed100) => asset!("targets_destroyed_100"),
      Some(AchievementId::FlawlessVictory) => asset!("flawless_victory"),
      Some(AchievementId::VictoryStreak10) => asset!("victory_streak_10"),
      Some(AchievementId::Victories100) => asset!("victories_100"),
      Some(AchievementId::LastAttemptVictory) => asset!("last_attempt_victory"),
      Some(AchievementId::FirstAttemptTarget) => asset!("first_attempt_target"),
      Some(AchievementId::GameLaunched100) => asset!("game_launched_100"),
      None => asset!("secret"),
    };
    Image::from_bytes(ImageFormat::Png, bytes.to_vec())
      .to_image_data(SvgRenderer::new(Arc::new(())))
      .ok()
  });
  image.as_ref().map(|image| {
    img(ImageSource::Render(image.clone()))
      .object_fit(ObjectFit::Contain)
      .flex_shrink_0()
  })
}

#[cfg(test)]
mod tests {
  use super::*;
  use gpui::{Context, IntoElement, Render, TestAppContext, VisualTestContext, Window, size};
  use skyshield_core::game::Level;
  use skyshield_core::game::mission::{MissionConfig, MissionLimits, MissionState, MissionStats};
  use std::time::Instant;

  struct Fixture(Achievements);

  impl Render for Fixture {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
      div()
        .flex()
        .flex_col()
        .child(grid(&self.0, GuiPalette::new(false)))
    }
  }

  #[test]
  fn achievements_stack_and_keep_localized_text_within_each_row() {
    skyshield_locales::run_isolated_test!(
      achievements_stack_and_keep_localized_text_within_each_row_isolated
    );
  }

  #[gpui::test]
  #[ignore = "run in its own process by the wrapper above"]
  fn achievements_stack_and_keep_localized_text_within_each_row_isolated(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let original_locale = rust_i18n::locale();
    for locale in ["en", "uk", "fr", "es", "pl"] {
      rust_i18n::set_locale(locale);
      for width in [398.0, 430.0] {
        for unlock_secret in [false, true] {
          let window = cx.open_window(size(px(width), px(1000.0)), |_, _| {
            let mut achievements = Achievements::new(None, &MissionStats::default());
            if unlock_secret {
              let config = MissionConfig {
                attempt_budget: Some(1),
                ..MissionConfig::preset(Level::Easy)
              };
              let mut mission =
                MissionState::seeded(config, MissionLimits::bundled(), 1, 42).unwrap();
              let now = Instant::now();
              mission.start(now);
              mission.guess(mission.round().secret, now);
              mission.complete_hit(now);
              achievements.observe_mission(&mission);
            }
            for id in AchievementId::ALL.into_iter().filter(|id| id.is_secret()) {
              assert_eq!(achievements.is_unlocked(id), unlock_secret, "{id:?}");
            }
            Fixture(achievements)
          });
          let mut visual = VisualTestContext::from_window(*window, cx);
          visual.update(|window, cx| {
            let _ = window.draw(cx);
          });
          let first = visual
            .debug_bounds("achievement-cell-first_contact")
            .unwrap();
          let second = visual
            .debug_bounds("achievement-cell-missions_completed_5")
            .unwrap();
          let icon = visual
            .debug_bounds("achievement-icon-first_contact")
            .unwrap();
          let text = visual
            .debug_bounds("achievement-text-first_contact")
            .unwrap();
          assert!(first.size.width - second.size.width < px(0.1));
          assert!(second.size.width - first.size.width < px(0.1));
          assert!(second.right() <= px(width + 0.1));
          assert_eq!(first.top(), second.top());
          assert!(first.right() <= second.left());
          assert!(text.size.width <= first.size.width);
          for (cell_selector, text_selector) in [
            (
              "achievement-cell-first_contact",
              "achievement-text-first_contact",
            ),
            (
              "achievement-cell-missions_completed_5",
              "achievement-text-missions_completed_5",
            ),
            (
              "achievement-cell-first_victory",
              "achievement-text-first_victory",
            ),
            (
              "achievement-cell-targets_destroyed_10",
              "achievement-text-targets_destroyed_10",
            ),
            (
              "achievement-cell-targets_destroyed_100",
              "achievement-text-targets_destroyed_100",
            ),
            (
              "achievement-cell-flawless_victory",
              "achievement-text-flawless_victory",
            ),
            (
              "achievement-cell-victory_streak_10",
              "achievement-text-victory_streak_10",
            ),
            (
              "achievement-cell-victories_100",
              "achievement-text-victories_100",
            ),
            (
              "achievement-cell-last_attempt_victory",
              "achievement-text-last_attempt_victory",
            ),
            (
              "achievement-cell-first_attempt_target",
              "achievement-text-first_attempt_target",
            ),
            (
              "achievement-cell-game_launched_100",
              "achievement-text-game_launched_100",
            ),
          ] {
            let cell = visual.debug_bounds(cell_selector).unwrap();
            let text = visual.debug_bounds(text_selector).unwrap();
            assert!((cell.size.width - first.size.width).abs() <= px(1.0));
            assert!((cell.size.height - first.size.height).abs() <= px(0.5));
            assert!(
              text.top() >= cell.top() && text.bottom() <= cell.bottom(),
              "{cell_selector}: {text:?} vs {cell:?}"
            );
          }
          assert!(
            icon.size.width - icon.size.height <= px(1.0),
            "icon: {icon:?}"
          );
          assert!(icon.size.height - icon.size.width <= px(1.0));
          assert!(icon.size.width >= px(36.0) && icon.size.width <= px(44.0));
          assert!(icon.bottom() <= text.top() && text.right() <= first.right());
        }
      }
    }
    rust_i18n::set_locale(&original_locale);
  }

  #[test]
  fn every_achievement_has_a_colored_and_locked_icon() {
    for id in super::AchievementId::ALL {
      assert!(super::icon(Some(id), false).is_some());
      assert!(super::icon(Some(id), true).is_some());
    }
    assert!(super::icon(None, true).is_some());
  }
}
