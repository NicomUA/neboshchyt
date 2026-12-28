use crate::controls::button::{ActionButtonStyle, action_button};
use crate::gui_theme::{GuiPalette, accent_soft, border_strong};
use gpui::{AssetSource, FocusHandle, FontWeight, prelude::*, px, rgb, rgba, svg};
use gpui_kit::assets::{IconName, icon_assets};
use gpui_kit::component::{
  Disableable, FocusableExt as _,
  button::{Button, ButtonCustomVariant, ButtonVariants as _},
};
use rust_i18n::t;
use skyshield_core::game::mission::{Hint, MissionState};

icon_assets!(HelpIcons, [Zap, Radar, Clock, Crosshair]);

const TRIGGER_GROUP: &str = "hint-trigger";
const TRIGGER_ICON: f32 = 24.0;
const HINT_ICON: f32 = 64.0;
const HINT_TILE_HEIGHT: f32 = 126.0;
const HINT_TILE_MIN_WIDTH: f32 = 92.0;
const ZAP_FILLED: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="currentColor" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M15.914 4a1.5 1.5 0 00-2.474-1.561l-9 9A1.5 1.5 0 005.5 14h4.002a.5.5 0 01.471.666L8.086 20a1.5 1.5 0 002.475 1.56l9-9A1.5 1.5 0 0018.5 10h-3.997a.5.5 0 01-.472-.667z" /></svg>"#;

fn icon(name: IconName, size: f32) -> gpui::Svg {
  let data = HelpIcons
    .load(&name.path())
    .expect("embedded help icon loads")
    .expect("embedded help icon exists");
  svg().data(&data).w(px(size)).h(px(size))
}

fn transparent() -> gpui::Hsla {
  rgba(0x00000000).into()
}

pub fn trigger(palette: GuiPalette, enabled: bool, focus: &FocusHandle, cx: &gpui::App) -> Button {
  let label = t!("play.hint_button").to_string();
  let color = if enabled {
    palette.accent
  } else {
    palette.muted
  };
  Button::new("hint-open")
    .custom(
      ButtonCustomVariant::new(cx)
        .color(transparent())
        .hover(transparent())
        .active(transparent()),
    )
    .group(TRIGGER_GROUP)
    .size(px(44.0))
    .flex_none()
    .p(px(0.0))
    .rounded(px(12.0))
    .focus_ring(false)
    .when(enabled, |button| button.cursor_pointer())
    .accessibility_label(label.clone())
    .tooltip(label)
    .track_focus(focus)
    .disabled(!enabled)
    .child(
      gpui::div()
        .relative()
        .size(px(TRIGGER_ICON))
        .child(icon(IconName::Zap, TRIGGER_ICON).text_color(rgb(color)))
        .child(
          gpui::div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .opacity(0.0)
            .when(enabled, |slot| {
              slot.group_hover(TRIGGER_GROUP, |style| style.opacity(1.0))
            })
            .child(
              svg()
                .data(ZAP_FILLED)
                .w(px(TRIGGER_ICON))
                .h(px(TRIGGER_ICON))
                .text_color(rgb(color)),
            ),
        ),
    )
}

pub fn panel(
  mission: &MissionState,
  palette: GuiPalette,
  focus: &FocusHandle,
  cx: &gpui::App,
  mut on_choose: impl FnMut(Hint, Button) -> Button,
  on_cancel: impl FnOnce(gpui::Stateful<gpui::Div>) -> gpui::Stateful<gpui::Div>,
) -> gpui::AnyElement {
  let mut focused = false;
  let mut choices = gpui::div().flex().items_stretch().gap(px(8.0));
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
    let highlighted = mission.is_tutorial() && hint == Hint::Scan && enabled;
    let border: gpui::Hsla = if highlighted {
      rgb(palette.accent).into()
    } else {
      rgba(border_strong(palette.muted)).into()
    };
    let fill: gpui::Hsla = if enabled {
      rgba(accent_soft(palette.accent)).into()
    } else {
      rgb(palette.surface).into()
    };
    let icon = match hint {
      Hint::Scan => gpui::div()
        .relative()
        .size(px(HINT_ICON))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .border_2()
        .border_color(rgb(color))
        .when(enabled, |ring| {
          ring.group_hover(id, |style| style.border_color(rgb(palette.foreground)))
        })
        .child(
          gpui::div()
            .size(px(40.0))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .border_1()
            .border_color(rgb(color))
            .border_dashed()
            .when(enabled, |ring| {
              ring.group_hover(id, |style| style.border_color(rgb(palette.foreground)))
            })
            .child(
              gpui::div()
                .size(px(20.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .border_1()
                .border_color(rgb(color))
                .when(enabled, |ring| {
                  ring.group_hover(id, |style| style.border_color(rgb(palette.foreground)))
                })
                .child(
                  gpui::div()
                    .size(px(5.0))
                    .rounded_full()
                    .bg(rgb(color))
                    .when(enabled, |dot| {
                      dot.group_hover(id, |style| style.bg(rgb(palette.foreground)))
                    }),
                ),
            ),
        )
        .into_any_element(),
      _ => icon(symbol, HINT_ICON)
        .text_color(rgb(color))
        .when(enabled, |glyph| {
          glyph.group_hover(id, |style| style.text_color(rgb(palette.foreground)))
        })
        .into_any_element(),
    };
    let icon = gpui::div()
      .relative()
      .size(px(HINT_ICON))
      .child(icon)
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
            .px(px(3.0))
            .py(px(1.0))
            .rounded(px(5.0))
            .bg(rgb(palette.surface))
            .text_size(px(11.0))
            .font_weight(FontWeight::BOLD)
            .text_color(rgb(if enabled {
              palette.foreground
            } else {
              palette.muted
            }))
            .child(value)
        }),
      );
    let mut button = Button::new(id)
      .custom(
        ButtonCustomVariant::new(cx)
          .color(transparent())
          .hover(transparent())
          .active(transparent()),
      )
      .group(id)
      .flex_1()
      .min_w(px(HINT_TILE_MIN_WIDTH))
      .h(px(HINT_TILE_HEIGHT))
      .p(px(8.0))
      .rounded(px(14.0))
      .focus_ring(false)
      .when(enabled, |button| button.cursor_pointer())
      .accessibility_label(name.clone())
      .tooltip(name)
      .disabled(!enabled)
      .child(
        gpui::div()
          .relative()
          .size_full()
          .flex()
          .flex_col()
          .items_center()
          .justify_center()
          .gap(px(6.0))
          .rounded(px(14.0))
          .bg(fill)
          .border_1()
          .border_color(border)
          .when(enabled, |tile| {
            tile.group_hover(id, |style| {
              style
                .bg(rgb(palette.surface_elevated))
                .border_color(rgb(palette.accent))
            })
          })
          .child(icon)
          .child(
            gpui::div()
              .max_w_full()
              .text_size(px(12.0))
              .font_weight(FontWeight::SEMIBOLD)
              .text_align(gpui::TextAlign::Center)
              .when(enabled, |caption| {
                caption.group_hover(id, |style| style.text_color(rgb(palette.foreground)))
              })
              .child(label),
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
        .child(on_cancel(
          action_button(
            "hint-cancel",
            t!("common.cancel").to_string(),
            ActionButtonStyle::dialog(palette).hover_border(palette.accent),
          )
          .min_h(px(44.0))
          .when(!focused, |cancel| cancel.track_focus(focus)),
        )),
    )
    .into_any_element()
}
