use crate::gui_theme::{GuiPalette, MissionIcon, border_strong, border_subtle, mission_icon};
use gpui::{
  App, Div, ElementId, FontWeight, Hsla, InteractiveElement, IntoElement, ParentElement, Stateful,
  StatefulInteractiveElement, Styled, div, px, rgb, rgba,
};
use gpui_kit::Img;
use gpui_kit::component::button::Button;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BackButtonVariant {
  Icon,
}

pub fn back_button(
  id: &'static str,
  label: String,
  palette: GuiPalette,
  variant: BackButtonVariant,
  _cx: &App,
) -> Button {
  match variant {
    BackButtonVariant::Icon => Button::new(id)
      .cursor_pointer()
      .outline()
      .size(px(44.0))
      .flex_none()
      .p(px(0.0))
      .rounded(px(12.0))
      .bg(rgb(palette.background))
      .border_color(rgba(border_strong(palette.muted)))
      .text_color(rgb(palette.foreground))
      .accessibility_label(label)
      .child(mission_icon(MissionIcon::Back, 20.0, palette).map_or_else(
        || div().child("←").into_any_element(),
        IntoElement::into_any_element,
      )),
  }
}

pub const PROFILE_ICON: &[u8] = include_bytes!("../../assets/neboshchyt/icons/profile.svg");
const REFRESH_ICON: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 12a9 9 0 1 1-2.64-6.36L21 8"/><path d="M21 3v5h-5"/></svg>"#;
const RESET_ICON: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 12a9 9 0 1 0 2.64-6.36L3 8"/><path d="M3 3v5h5"/></svg>"#;

fn icon_action_button(
  id: &'static str,
  label: String,
  icon: &'static [u8],
  color: u32,
  palette: GuiPalette,
) -> Button {
  Button::new(id)
    .outline()
    .size(px(44.0))
    .flex_none()
    .p(px(0.0))
    .rounded(px(12.0))
    .bg(rgb(palette.surface))
    .border_1()
    .border_color(rgba(border_strong(color)))
    .text_color(rgb(color))
    .cursor_pointer()
    .accessibility_label(label.clone())
    .tooltip(label)
    .child(
      gpui::svg()
        .data(icon)
        .size(px(20.0))
        .flex_none()
        .text_color(rgb(color)),
    )
}

pub fn refresh_button(id: &'static str, label: String, palette: GuiPalette) -> Button {
  icon_action_button(id, label, REFRESH_ICON, palette.accent, palette)
}

pub fn reset_button(id: &'static str, label: String, palette: GuiPalette) -> Button {
  icon_action_button(id, label, RESET_ICON, palette.hot, palette)
}

pub fn tutorial_button(id: &'static str, label: String, palette: GuiPalette) -> Button {
  Button::new(id)
    .cursor_pointer()
    .outline()
    .size(px(44.0))
    .flex_none()
    .p(px(0.0))
    .rounded(px(12.0))
    .bg(rgb(palette.background))
    .border_color(rgba(border_strong(palette.muted)))
    .accessibility_label(label)
    .children(mission_icon(MissionIcon::Tutorial, 24.0, palette))
}

pub fn profile_button(
  id: &'static str,
  label: String,
  has_profile: bool,
  palette: GuiPalette,
) -> Stateful<Div> {
  let icon_color = if has_profile {
    palette.accent
  } else {
    palette.muted
  };
  let border_color = if has_profile {
    border_strong(palette.accent)
  } else {
    border_subtle(palette.muted)
  };
  div()
    .id(id)
    .relative()
    .size(px(44.0))
    .flex_none()
    .flex()
    .items_center()
    .justify_center()
    .rounded(px(12.0))
    .border_1()
    .border_color(rgba(border_color))
    .bg(rgb(palette.surface))
    .cursor_pointer()
    .hover(|s| s.border_color(rgb(palette.accent)))
    .aria_label(label)
    .child(
      gpui::svg()
        .data(PROFILE_ICON)
        .size(px(20.0))
        .flex_shrink_0()
        .text_color(rgb(icon_color)),
    )
    .children(has_profile.then(|| {
      div()
        .debug_selector(|| "profile-dot".into())
        .absolute()
        .top(px(6.0))
        .right(px(6.0))
        .size(px(7.0))
        .rounded_full()
        .bg(rgb(palette.win))
    }))
}

pub struct ActionButtonStyle {
  min_height: Option<f32>,
  height: Option<f32>,
  px: f32,
  py: f32,
  rounded: f32,
  text_size: f32,
  border: bool,
  border_color: Option<Hsla>,
  bg: Option<u32>,
  text_color: Option<u32>,
  hover_border: Option<u32>,
  full_width: bool,
  grow: bool,
  text_center: bool,
  nowrap: bool,
  gap: Option<f32>,
  icon: Option<Img>,
}

impl ActionButtonStyle {
  pub fn modal(_palette: GuiPalette) -> Self {
    Self {
      min_height: Some(46.0),
      height: None,
      px: 8.0,
      py: 6.0,
      rounded: 12.0,
      text_size: 15.0,
      border: true,
      border_color: None,
      bg: None,
      text_color: None,
      hover_border: None,
      full_width: false,
      grow: false,
      text_center: true,
      nowrap: false,
      gap: None,
      icon: None,
    }
  }

  pub fn compact(palette: GuiPalette) -> Self {
    Self {
      min_height: Some(44.0),
      height: None,
      px: 12.0,
      py: 0.0,
      rounded: 8.0,
      text_size: 14.0,
      border: true,
      border_color: Some(rgba(border_strong(palette.accent)).into()),
      bg: None,
      text_color: Some(palette.foreground),
      hover_border: None,
      full_width: false,
      grow: false,
      text_center: false,
      nowrap: false,
      gap: None,
      icon: None,
    }
  }

  pub fn dialog(palette: GuiPalette) -> Self {
    Self {
      min_height: None,
      height: Some(40.0),
      px: 14.0,
      py: 0.0,
      rounded: 12.0,
      text_size: 14.0,
      border: true,
      border_color: Some(rgba(border_strong(palette.accent)).into()),
      bg: None,
      text_color: Some(palette.foreground),
      hover_border: None,
      full_width: false,
      grow: false,
      text_center: false,
      nowrap: true,
      gap: None,
      icon: None,
    }
  }

  pub fn menu(palette: GuiPalette) -> Self {
    Self {
      min_height: Some(48.0),
      height: None,
      px: 8.0,
      py: 0.0,
      rounded: 12.0,
      text_size: 15.0,
      border: true,
      border_color: Some(rgba(border_strong(palette.accent)).into()),
      bg: Some(palette.surface),
      text_color: Some(palette.foreground),
      hover_border: Some(palette.accent),
      full_width: false,
      grow: false,
      text_center: true,
      nowrap: false,
      gap: Some(6.0),
      icon: None,
    }
  }

  pub fn border(mut self, border: bool) -> Self {
    self.border = border;
    self
  }

  pub fn border_color(mut self, color: impl Into<Hsla>) -> Self {
    self.border_color = Some(color.into());
    self
  }

  pub fn bg(mut self, color: u32) -> Self {
    self.bg = Some(color);
    self
  }

  pub fn text_color(mut self, color: u32) -> Self {
    self.text_color = Some(color);
    self
  }

  pub fn hover_border(mut self, color: u32) -> Self {
    self.hover_border = Some(color);
    self
  }

  pub fn full_width(mut self, full_width: bool) -> Self {
    self.full_width = full_width;
    self
  }

  pub fn grow(mut self, grow: bool) -> Self {
    self.grow = grow;
    self
  }

  pub fn icon(mut self, icon: Option<Img>) -> Self {
    self.icon = icon;
    self
  }
}

pub fn action_button(
  id: impl Into<ElementId>,
  label: String,
  style: ActionButtonStyle,
) -> Stateful<Div> {
  let mut button = div()
    .id(id)
    .flex()
    .items_center()
    .justify_center()
    .cursor_pointer()
    .rounded(px(style.rounded))
    .px(px(style.px))
    .text_size(px(style.text_size))
    .font_weight(FontWeight::BOLD);
  if style.py > 0.0 {
    button = button.py(px(style.py));
  }
  if let Some(min_height) = style.min_height {
    button = button.min_h(px(min_height));
  }
  if let Some(height) = style.height {
    button = button.h(px(height));
  }
  if style.border {
    button = button.border_1();
  }
  if let Some(color) = style.border_color {
    button = button.border_color(color);
  }
  if let Some(color) = style.bg {
    button = button.bg(rgb(color));
  }
  if let Some(color) = style.text_color {
    button = button.text_color(rgb(color));
  }
  if let Some(color) = style.hover_border {
    button = button.hover(|s| s.border_color(rgb(color)));
  }
  if style.full_width {
    button = button.w_full();
  }
  if style.grow {
    button = button.flex_grow_1().flex_basis(px(140.0));
  }
  if style.text_center {
    button = button.text_center();
  }
  if style.nowrap {
    button = button.whitespace_nowrap();
  }
  if let Some(gap) = style.gap {
    button = button.gap(px(gap));
  }
  button = button.children(style.icon.map(|icon| icon.size(px(24.0)).flex_none()));
  button.child(div().min_w(px(0.0)).child(label))
}
