use crate::gui_theme::{GuiPalette, border_strong};
use gpui::{AssetSource, FocusHandle, prelude::*, px, rgb, rgba};
use gpui_kit::assets::{IconName, icon_assets};
use gpui_kit::component::{
  Disableable, Icon,
  button::{Button, ButtonVariants as _},
};
use rust_i18n::t;
use skyshield_core::game::mission::{Hint, MissionState};

icon_assets!(HelpIcons, [Zap, Scan, Clock, Crosshair]);

fn icon(name: IconName) -> Icon {
  let svg = HelpIcons
    .load(&name.path())
    .expect("embedded help icon loads")
    .expect("embedded help icon exists");
  Icon::default().data(&svg)
}

pub fn trigger(palette: GuiPalette, enabled: bool, focus: &FocusHandle) -> Button {
  let label = t!("play.hint_button").to_string();
  let color = if enabled {
    palette.accent
  } else {
    palette.muted
  };
  Button::new("hint-open")
    .outline()
    .size(px(44.0))
    .flex_none()
    .p(px(0.0))
    .rounded(px(12.0))
    .bg(rgb(palette.surface))
    .border_color(rgba(border_strong(color)))
    .accessibility_label(label.clone())
    .tooltip(label)
    .track_focus(focus)
    .disabled(!enabled)
    .child(icon(IconName::Zap).size(px(22.0)).text_color(rgb(color)))
}

pub fn panel(
  mission: &MissionState,
  palette: GuiPalette,
  focus: &FocusHandle,
  cancel: Button,
  mut on_choose: impl FnMut(Hint, Button) -> Button,
) -> gpui::AnyElement {
  let mut focused = false;
  let mut choices = gpui::div().flex().flex_col().gap(px(8.0));
  for (hint, id, symbol, label, reason) in [
    (
      Hint::Scan,
      "hint-scan",
      IconName::Scan,
      t!("play.hint_scan"),
      t!("play.hint_scan_unavailable"),
    ),
    (
      Hint::Time,
      "hint-time",
      IconName::Clock,
      t!("play.hint_time"),
      t!("play.hint_time_unavailable"),
    ),
    (
      Hint::Shots,
      "hint-shots",
      IconName::Crosshair,
      t!("play.hint_shots"),
      t!("play.hint_shots_unavailable"),
    ),
  ] {
    if mission.is_tutorial() && hint != Hint::Scan {
      continue;
    }
    let enabled = mission.hint_available(hint);
    let detail = if !enabled {
      Some(reason)
    } else if hint == Hint::Scan {
      Some(t!("play.hint_scan_effect"))
    } else {
      None
    };
    let name = detail
      .as_ref()
      .map_or_else(|| label.to_string(), |detail| format!("{label}. {detail}"));
    let mut button = Button::new(id)
      .outline()
      .w_full()
      .min_h(px(44.0))
      .h_auto()
      .py(px(9.0))
      .rounded(px(12.0))
      .bg(rgb(palette.surface_elevated))
      .border_color(rgba(border_strong(palette.muted)))
      .accessibility_label(name)
      .disabled(!enabled)
      .child(
        gpui::div()
          .w_full()
          .min_w_0()
          .flex()
          .items_center()
          .gap(px(12.0))
          .child(icon(symbol).size(px(20.0)).text_color(rgb(if enabled {
            palette.accent
          } else {
            palette.muted
          })))
          .child(
            gpui::div()
              .min_w_0()
              .whitespace_normal()
              .text_size(px(15.0))
              .text_color(rgb(if enabled {
                palette.foreground
              } else {
                palette.muted
              }))
              .child(label.to_string())
              .children(detail.map(|detail| {
                gpui::div()
                  .text_size(px(12.0))
                  .text_color(rgb(palette.muted))
                  .child(detail.to_string())
              })),
          ),
      );
    if enabled && !focused {
      button = button.track_focus(focus);
      focused = true;
    }
    choices = choices.child(on_choose(hint, button));
  }

  gpui::div()
    .id("hint-menu-scroll")
    .flex_1()
    .w_full()
    .min_h_0()
    .overflow_y_scroll()
    .bg(rgb(palette.background))
    .p(px(16.0))
    .flex()
    .flex_col()
    .items_center()
    .child(
      gpui::div()
        .my_auto()
        .w_full()
        .max_w(px(396.0))
        .debug_selector(|| "mission-help-panel".into())
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .p(px(16.0))
        .rounded(px(18.0))
        .border_1()
        .border_color(rgba(border_strong(palette.accent)))
        .bg(rgb(palette.surface))
        .child(
          gpui::div()
            .font_family("Neboshchyt Pixel")
            .text_size(px(23.0))
            .text_color(rgb(palette.accent))
            .child(t!("play.hint_title").to_string()),
        )
        .child(
          gpui::div()
            .text_size(px(15.0))
            .text_color(rgb(palette.muted))
            .child(t!("play.hint_description").to_string()),
        )
        .child(choices)
        .child(
          cancel
            .ghost()
            .min_h(px(44.0))
            .label(t!("common.cancel").to_string())
            .text_color(rgb(palette.foreground))
            .when(!focused, |cancel| cancel.track_focus(focus)),
        ),
    )
    .into_any_element()
}
