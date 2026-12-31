use crate::gui_theme::{GuiPalette, border_strong};
use gpui::{
  AnyElement, FontWeight, ParentElement, Styled, div, prelude::FluentBuilder, px, rgb, rgba,
};
use rust_i18n::t;
use skyshield_core::game::mission::MissionConfig;

pub fn custom_mission_code(config: MissionConfig) -> String {
  skyshield_core::game::daily::encode_mission_code(config, 0)
}

pub fn copy_code_button(id: &'static str, palette: GuiPalette) -> gpui::Stateful<gpui::Div> {
  use crate::gui_theme::accent_soft;
  use gpui::{InteractiveElement, svg};
  const COPY_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="9" y="9" width="13" height="13" rx="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/></svg>"#;
  div()
    .id(id)
    .size(px(44.0))
    .flex_none()
    .flex()
    .items_center()
    .justify_center()
    .rounded(px(8.0))
    .border_1()
    .border_color(rgba(border_strong(palette.accent)))
    .cursor_pointer()
    .hover(|s| {
      s.border_color(rgb(palette.accent))
        .bg(rgba(accent_soft(palette.accent)))
    })
    .child(
      svg()
        .data(COPY_SVG)
        .size(px(18.0))
        .text_color(rgb(palette.foreground)),
    )
}

pub fn code_section(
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
        .text_xs()
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(palette.muted))
        .child(t!("code.label").to_string()),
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
