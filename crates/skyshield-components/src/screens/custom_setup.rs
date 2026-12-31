use crate::gui_theme::{GuiPalette, border_strong};
use gpui::{
  AnyElement, FontWeight, ParentElement, Styled, div, prelude::FluentBuilder, px, rgb, rgba,
};
use rust_i18n::t;
use skyshield_core::game::mission::MissionConfig;

pub fn custom_mission_code(config: MissionConfig) -> String {
  skyshield_core::game::daily::encode_mission_code(config, 0)
}

pub fn code_section(
  generate_button: AnyElement,
  input_field: AnyElement,
  launch_button: AnyElement,
  has_error: bool,
  palette: GuiPalette,
) -> gpui::Div {
  div()
    .w_full()
    .pt(px(12.0))
    .mt(px(4.0))
    .border_t_1()
    .border_color(rgba(border_strong(palette.muted)))
    .flex()
    .flex_col()
    .gap(px(8.0))
    .child(
      div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .child(
          div()
            .text_xs()
            .font_weight(FontWeight::BOLD)
            .text_color(rgb(palette.muted))
            .child(t!("code.label").to_string()),
        )
        .child(generate_button),
    )
    .child(
      div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(div().flex_1().min_w(px(0.0)).child(input_field))
        .child(launch_button),
    )
    .when(has_error, |el| {
      el.child(
        div()
          .text_xs()
          .text_color(rgb(palette.hot))
          .child(t!("code.invalid").to_string()),
      )
    })
}

#[cfg(test)]
mod tests;
