use std::collections::VecDeque;
use std::time::{Duration, Instant};

use crate::achievements;
use crate::gui_theme::{GuiPalette, accent_soft, border_strong, with_alpha};
use gpui::{
  BoxShadow, FontWeight, InteractiveElement, ParentElement, StatefulInteractiveElement, Styled,
  div, point, px, rgb, rgba, svg,
};
use rust_i18n::t;
use skyshield_core::achievements::{AchievementId, NOTIFICATION_DURATION};

pub const DEFAULT_TOAST_DURATION: Duration = Duration::from_secs(3);
pub const TOAST_ANIMATION_DURATION: Duration = Duration::from_millis(190);
pub const MAX_VISIBLE_TOASTS: usize = 2;

const TOAST_SLIDE_PX: f32 = 10.0;

const ICON_CHECK: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"><path d="M20 6 9 17l-5-5"/></svg>"#;
const ICON_INFO: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><path d="M12 16v-4"/><path d="M12 8h.01"/></svg>"#;
const ICON_ERROR: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><path d="m15 9-6 6"/><path d="m9 9 6 6"/></svg>"#;
const ICON_CLOSE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M18 6 6 18"/><path d="m6 6 12 12"/></svg>"#;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastTone {
  Accent,
  Success,
  Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ToastKind {
  Message { message: String, tone: ToastTone },
  Achievement(AchievementId),
  LockedHint(AchievementId),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Toast {
  pub id: u64,
  pub kind: ToastKind,
  pub started: Instant,
  pub duration: Duration,
  pub dismissed_at: Option<Instant>,
}

impl Toast {
  fn animation_progress(&self, now: Instant, reduced_motion: bool) -> f32 {
    if reduced_motion {
      return if self.dismissed_at.is_some() {
        0.0
      } else {
        1.0
      };
    }
    let anim = TOAST_ANIMATION_DURATION.as_secs_f32();
    let enter = (now.saturating_duration_since(self.started).as_secs_f32() / anim).clamp(0.0, 1.0);
    let enter_eased = 1.0 - (1.0 - enter).powi(3);

    if let Some(dismissed) = self.dismissed_at {
      let exit = (now.saturating_duration_since(dismissed).as_secs_f32() / anim).clamp(0.0, 1.0);
      let exit_eased = 1.0 - exit * exit;
      enter_eased * exit_eased
    } else {
      enter_eased
    }
  }

  fn is_animating(&self, now: Instant, reduced_motion: bool) -> bool {
    if reduced_motion {
      return false;
    }
    if now.saturating_duration_since(self.started) < TOAST_ANIMATION_DURATION {
      return true;
    }
    if let Some(dismissed) = self.dismissed_at {
      return now.saturating_duration_since(dismissed) < TOAST_ANIMATION_DURATION;
    }
    false
  }

  fn is_expired(&self, now: Instant, reduced_motion: bool) -> bool {
    if let Some(dismissed) = self.dismissed_at {
      if reduced_motion {
        return true;
      }
      return now.saturating_duration_since(dismissed) >= TOAST_ANIMATION_DURATION;
    }
    false
  }
}

#[derive(Default, Clone, Debug)]
pub struct ToastQueue {
  next_id: u64,
  active: Vec<Toast>,
  pending: VecDeque<(u64, ToastKind, Duration)>,
  wakeup_at: Option<Instant>,
}

impl ToastQueue {
  pub fn new() -> Self {
    Self::default()
  }

  pub fn push_message(&mut self, message: impl Into<String>, tone: ToastTone, now: Instant) -> u64 {
    self.push(
      ToastKind::Message {
        message: message.into(),
        tone,
      },
      DEFAULT_TOAST_DURATION,
      now,
    )
  }

  pub fn push_achievement(&mut self, achievement_id: AchievementId, now: Instant) -> u64 {
    self.push(
      ToastKind::Achievement(achievement_id),
      NOTIFICATION_DURATION,
      now,
    )
  }

  pub fn push_locked_hint(&mut self, achievement_id: AchievementId, now: Instant) -> u64 {
    self.push(
      ToastKind::LockedHint(achievement_id),
      NOTIFICATION_DURATION,
      now,
    )
  }

  pub fn push(&mut self, kind: ToastKind, duration: Duration, now: Instant) -> u64 {
    let id = self.next_id;
    self.next_id += 1;
    if self.active.len() < MAX_VISIBLE_TOASTS {
      self.active.push(Toast {
        id,
        kind,
        started: now,
        duration,
        dismissed_at: None,
      });
    } else {
      self.pending.push_back((id, kind, duration));
    }
    id
  }

  pub fn dismiss(&mut self, id: u64, now: Instant, reduced_motion: bool) {
    if let Some(toast) = self.active.iter_mut().find(|toast| toast.id == id) {
      if toast.dismissed_at.is_none() {
        toast.dismissed_at = Some(now);
      }
      if reduced_motion {
        self.tick(now, true);
      }
    }
  }

  pub fn tick(&mut self, now: Instant, reduced_motion: bool) {
    for toast in &mut self.active {
      if toast.dismissed_at.is_none()
        && now.saturating_duration_since(toast.started) >= toast.duration
      {
        toast.dismissed_at = Some(now);
      }
    }
    self
      .active
      .retain(|toast| !toast.is_expired(now, reduced_motion));
    while self.active.len() < MAX_VISIBLE_TOASTS {
      let Some((id, kind, duration)) = self.pending.pop_front() else {
        break;
      };
      self.active.push(Toast {
        id,
        kind,
        started: now,
        duration,
        dismissed_at: None,
      });
    }
    if self.active.is_empty() {
      self.wakeup_at = None;
    }
  }

  pub fn visible(&self) -> &[Toast] {
    &self.active
  }

  pub fn needs_frame(&self, now: Instant, reduced_motion: bool) -> bool {
    self
      .active
      .iter()
      .any(|toast| toast.is_animating(now, reduced_motion))
  }

  pub fn next_wakeup(&mut self, now: Instant, reduced_motion: bool) -> Option<Duration> {
    let mut soonest: Option<Duration> = None;
    for toast in &self.active {
      let remaining = if let Some(dismissed) = toast.dismissed_at {
        if reduced_motion {
          Duration::ZERO
        } else {
          TOAST_ANIMATION_DURATION.saturating_sub(now.saturating_duration_since(dismissed))
        }
      } else {
        toast
          .duration
          .saturating_sub(now.saturating_duration_since(toast.started))
      };
      soonest = Some(match soonest {
        Some(current) => current.min(remaining),
        None => remaining,
      });
    }
    let delay = soonest?;
    let target = now + delay;
    if self
      .wakeup_at
      .is_none_or(|prev| target < prev || prev <= now)
    {
      self.wakeup_at = Some(target);
      Some(delay)
    } else {
      None
    }
  }
}

pub fn toast_card(
  toast: &Toast,
  palette: GuiPalette,
  now: Instant,
  reduced_motion: bool,
  on_dismiss: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> gpui::Stateful<gpui::Div> {
  let progress = toast.animation_progress(now, reduced_motion);
  let accent = match &toast.kind {
    ToastKind::Message { tone, .. } => match tone {
      ToastTone::Accent => palette.accent,
      ToastTone::Success => palette.win,
      ToastTone::Error => palette.hot,
    },
    ToastKind::Achievement(_) => palette.accent,
    ToastKind::LockedHint(_) => palette.muted,
  };

  let leading = match &toast.kind {
    ToastKind::Message { tone, .. } => {
      let icon_bytes = match tone {
        ToastTone::Accent => ICON_INFO,
        ToastTone::Success => ICON_CHECK,
        ToastTone::Error => ICON_ERROR,
      };
      div()
        .flex_shrink_0()
        .w(px(30.0))
        .h(px(30.0))
        .rounded(px(10.0))
        .flex()
        .items_center()
        .justify_center()
        .bg(rgba(accent_soft(accent)))
        .border_1()
        .border_color(rgba(with_alpha(accent, 0x44)))
        .text_color(rgb(accent))
        .child(
          svg()
            .data(icon_bytes)
            .w(px(16.0))
            .h(px(16.0))
            .flex_shrink_0()
            .text_color(rgb(accent)),
        )
    }
    ToastKind::Achievement(id) => div()
      .flex_shrink_0()
      .w(px(32.0))
      .h(px(32.0))
      .flex()
      .items_center()
      .justify_center()
      .children(achievements::icon(Some(*id), false).map(|img| img.size(px(32.0)))),
    ToastKind::LockedHint(id) => div()
      .flex_shrink_0()
      .w(px(32.0))
      .h(px(32.0))
      .flex()
      .items_center()
      .justify_center()
      .children(achievements::icon(Some(*id), true).map(|img| img.size(px(32.0)))),
  };

  let body = match &toast.kind {
    ToastKind::Message { message, .. } => div()
      .flex_1()
      .min_w(px(0.0))
      .text_sm()
      .font_weight(FontWeight::MEDIUM)
      .text_color(rgb(palette.foreground))
      .child(message.clone()),
    ToastKind::Achievement(id) => {
      let name = achievements::label(*id, "name");
      div()
        .flex_1()
        .min_w(px(0.0))
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(palette.foreground))
        .child(t!("achievements.toast", name = name).to_string())
    }
    ToastKind::LockedHint(id) => {
      let name = achievements::label(*id, "name");
      let description = achievements::label(*id, "description");
      div()
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(
          div()
            .text_sm()
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(palette.foreground))
            .child(name),
        )
        .child(
          div()
            .text_xs()
            .text_color(rgb(palette.muted))
            .child(description),
        )
    }
  };

  div()
    .id(("toast-card", toast.id))
    .w_full()
    .flex()
    .items_center()
    .gap(px(10.0))
    .pl(px(12.0))
    .pr(px(10.0))
    .py(px(10.0))
    .rounded(px(14.0))
    .border_1()
    .border_color(rgba(border_strong(accent)))
    .bg(rgb(palette.surface_elevated))
    .shadow(vec![BoxShadow {
      color: rgba(with_alpha(0x000000, 0x38)).into(),
      offset: point(px(0.0), px(6.0)),
      blur_radius: px(16.0),
      spread_radius: px(0.0),
      inset: false,
    }])
    .opacity(progress)
    .mt(px(-TOAST_SLIDE_PX * (1.0 - progress)))
    .cursor_pointer()
    .on_click(on_dismiss)
    .child(leading)
    .child(body)
    .child(
      div()
        .flex_shrink_0()
        .w(px(24.0))
        .h(px(24.0))
        .rounded(px(8.0))
        .flex()
        .items_center()
        .justify_center()
        .text_color(rgb(palette.muted))
        .child(
          svg()
            .data(ICON_CLOSE)
            .w(px(14.0))
            .h(px(14.0))
            .flex_shrink_0()
            .text_color(rgb(palette.muted)),
        ),
    )
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn queue_stacks_two_and_defers_overflow_fifo() {
    let start = Instant::now();
    let mut queue = ToastQueue::new();
    let a = queue.push_message("first", ToastTone::Accent, start);
    let b = queue.push_message("second", ToastTone::Success, start);
    let c = queue.push_message("third", ToastTone::Error, start);

    assert_eq!(queue.visible().len(), 2);
    assert_eq!(queue.visible()[0].id, a);
    assert_eq!(queue.visible()[1].id, b);

    queue.dismiss(a, start, true);
    assert_eq!(queue.visible().len(), 2);
    assert_eq!(queue.visible()[0].id, b);
    assert_eq!(queue.visible()[1].id, c);
  }

  #[test]
  fn expired_toast_exits_after_animation_then_promotes_pending() {
    let start = Instant::now();
    let mut queue = ToastQueue::new();
    let a = queue.push_message("first", ToastTone::Accent, start);
    let _b = queue.push_message("second", ToastTone::Accent, start);
    let c = queue.push_message("third", ToastTone::Accent, start);

    let expire = start + DEFAULT_TOAST_DURATION;
    queue.tick(expire, false);
    assert_eq!(queue.visible()[0].dismissed_at, Some(expire));
    assert!(queue.needs_frame(expire, false));

    let after_exit = expire + TOAST_ANIMATION_DURATION;
    queue.tick(after_exit, false);
    assert_eq!(queue.visible().len(), 1);
    assert!(queue.visible().iter().all(|toast| toast.id != a));
    assert_eq!(queue.visible()[0].id, c);
  }

  #[test]
  fn next_wakeup_dedupes_preempts_reschedules_and_respects_reduced_motion() {
    let start = Instant::now();
    let mut queue = ToastQueue::new();
    let long = queue.push(
      ToastKind::Message {
        message: "long".into(),
        tone: ToastTone::Accent,
      },
      Duration::from_secs(5),
      start,
    );
    assert_eq!(
      queue.next_wakeup(start, false),
      Some(Duration::from_secs(5))
    );
    assert_eq!(
      queue.next_wakeup(start + Duration::from_secs(1), false),
      None
    );

    queue.push(
      ToastKind::Message {
        message: "short".into(),
        tone: ToastTone::Success,
      },
      Duration::from_secs(2),
      start + Duration::from_secs(1),
    );
    assert_eq!(
      queue.next_wakeup(start + Duration::from_secs(1), false),
      Some(Duration::from_secs(2))
    );

    assert_eq!(
      queue.next_wakeup(start + Duration::from_secs(3), false),
      Some(Duration::ZERO)
    );

    queue.dismiss(long, start + Duration::from_secs(3), false);
    assert_eq!(
      queue.next_wakeup(start + Duration::from_secs(3), true),
      Some(Duration::ZERO)
    );
  }
}
