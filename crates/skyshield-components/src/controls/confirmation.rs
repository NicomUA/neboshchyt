use crate::gui_theme::{GuiPalette, border_strong, with_alpha};
use gpui::{
  AnyElement, Div, ElementId, FontWeight, InteractiveElement, ParentElement, Stateful, Styled, div,
  px, rgb, rgba,
};

pub fn confirmation_modal(
  id: impl Into<ElementId>,
  palette: GuiPalette,
  title: String,
  actions: AnyElement,
) -> Stateful<Div> {
  confirmation_modal_with_body(id, palette, title, None, actions)
}

pub fn confirmation_modal_with_body(
  id: impl Into<ElementId>,
  palette: GuiPalette,
  title: String,
  body: Option<String>,
  actions: AnyElement,
) -> Stateful<Div> {
  div()
    .id(id)
    .occlude()
    .absolute()
    .top_0()
    .right_0()
    .bottom_0()
    .left_0()
    .bg(rgba(with_alpha(palette.background, 0xCC)))
    .flex()
    .items_center()
    .justify_center()
    .px(px(16.0))
    .child(
      div()
        .w_full()
        .max_w(px(340.0))
        .rounded(px(16.0))
        .bg(rgb(palette.surface))
        .border_1()
        .border_color(rgba(border_strong(palette.accent)))
        .p(px(16.0))
        .flex()
        .flex_col()
        .gap(px(10.0))
        .text_color(rgb(palette.foreground))
        .child(div().font_weight(FontWeight::BOLD).child(title))
        .children(
          body.map(|text| div().text_sm().text_color(rgb(palette.muted)).child(text)),
        )
        .child(actions),
    )
}
