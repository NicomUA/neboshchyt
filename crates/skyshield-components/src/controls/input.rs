use gpui::{Entity, Styled, px, rgb};
use gpui_kit::component::input::{Input, InputState, Textarea, TextareaState};

pub fn text_input(state: &Entity<InputState>, border_color: u32) -> Input {
  Input::new(state)
    .rounded(px(12.0))
    .border_color(rgb(border_color))
}

pub fn textarea(state: &Entity<TextareaState>, border_color: u32) -> Textarea {
  Textarea::new(state)
    .rounded(px(12.0))
    .border_color(rgb(border_color))
}
