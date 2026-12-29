use std::time::{Duration, Instant};

use crate::gui_theme::GuiPalette;
use gpui::{ParentElement, Styled, div, px, rgb};

pub const DEFAULT_TOAST_DURATION: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastTone {
  Accent,
  Success,
  Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Toast {
  pub message: String,
  pub tone: ToastTone,
  pub started: Instant,
  pub duration: Duration,
}

impl Toast {
  pub fn new(message: impl Into<String>, tone: ToastTone, started: Instant) -> Self {
    Self {
      message: message.into(),
      tone,
      started,
      duration: DEFAULT_TOAST_DURATION,
    }
  }

  pub fn is_active(&self, now: Instant) -> bool {
    now.saturating_duration_since(self.started) < self.duration
  }
}

pub fn message_toast(toast: &Toast, palette: GuiPalette) -> gpui::Div {
  let color = match toast.tone {
    ToastTone::Accent => palette.accent,
    ToastTone::Success => palette.win,
    ToastTone::Error => palette.hot,
  };
  div()
    .flex()
    .items_center()
    .gap(px(10.0))
    .p(px(12.0))
    .rounded(px(14.0))
    .border_1()
    .border_color(rgb(color))
    .bg(rgb(palette.surface_elevated))
    .text_color(rgb(palette.foreground))
    .child(
      div()
        .min_w(px(0.0))
        .text_sm()
        .text_color(rgb(color))
        .child(toast.message.clone()),
    )
}
