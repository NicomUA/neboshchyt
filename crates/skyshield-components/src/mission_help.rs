use crate::gui_theme::{GuiPalette, border_strong};
use gpui::{AssetSource, FocusHandle, prelude::*, px, rgb, rgba};
use gpui_kit::assets::{IconName, icon_assets};
use gpui_kit::component::{
  Disableable, Icon,
  button::{Button, ButtonVariants as _},
};
use rust_i18n::t;
use skyshield_core::game::mission::{Hint, MissionState};

icon_assets!(HelpIcons, [Zap, Radar, Clock, Crosshair]);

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
    .ghost()
    .size(px(44.0))
    .flex_none()
    .p(px(0.0))
    .rounded(px(12.0))
    .when(enabled, |button| button.cursor_pointer())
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
  let mut choices = gpui::div().flex().gap(px(8.0));
  for (hint, id, symbol, label, reason) in [
    (
      Hint::Scan,
      "hint-scan",
      IconName::Radar,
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
    let enabled = mission.hint_available(hint);
    let detail = if !enabled && mission.is_tutorial() && hint != Hint::Scan {
      Some(t!("tutorial.hint_unavailable"))
    } else if !enabled {
      Some(reason)
    } else if hint == Hint::Scan {
      Some(t!("play.hint_scan_effect"))
    } else {
      None
    };
    let name = detail
      .as_ref()
      .map_or_else(|| label.to_string(), |detail| format!("{label}. {detail}"));
    let color = if enabled {
      palette.accent
    } else {
      palette.muted
    };
    let mut button = Button::new(id)
      .outline()
      .flex_1()
      .min_w(px(44.0))
      .h(px(88.0))
      .p(px(0.0))
      .rounded(px(12.0))
      .bg(rgb(palette.surface_elevated))
      .border_color(rgba(border_strong(
        if mission.is_tutorial() && hint == Hint::Scan && enabled {
          palette.accent
        } else {
          palette.muted
        },
      )))
      .accessibility_label(name.clone())
      .tooltip(name)
      .disabled(!enabled)
      .child(
        gpui::div()
          .relative()
          .size(px(44.0))
          .child(if hint == Hint::Scan {
            gpui::div()
              .size(px(44.0))
              .flex()
              .items_center()
              .justify_center()
              .rounded_full()
              .border_2()
              .border_color(rgb(color))
              .child(
                gpui::div()
                  .size(px(29.0))
                  .flex()
                  .items_center()
                  .justify_center()
                  .rounded_full()
                  .border_1()
                  .border_color(rgb(color))
                  .border_dashed()
                  .child(
                    gpui::div()
                      .size(px(14.0))
                      .flex()
                      .items_center()
                      .justify_center()
                      .rounded_full()
                      .border_1()
                      .border_color(rgb(color))
                      .child(gpui::div().size(px(4.0)).rounded_full().bg(rgb(color))),
                  ),
              )
              .into_any_element()
          } else {
            icon(symbol)
              .size(px(40.0))
              .text_color(rgb(color))
              .into_any_element()
          })
          .children(
            match hint {
              Hint::Scan => None,
              Hint::Time => Some("+30"),
              Hint::Shots => Some("+5"),
            }
            .map(|value| {
              gpui::div()
                .absolute()
                .right_0()
                .bottom_0()
                .px(px(2.0))
                .rounded(px(4.0))
                .bg(rgb(palette.surface_elevated))
                .text_size(px(12.0))
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(rgb(if enabled {
                  palette.foreground
                } else {
                  palette.muted
                }))
                .child(value)
            }),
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
            .id("hint-choices-scroll")
            .w_full()
            .overflow_x_scroll()
            .child(choices),
        )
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
