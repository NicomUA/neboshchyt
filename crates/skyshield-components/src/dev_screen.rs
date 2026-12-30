use crate::controls::bottom_nav::{NavTab, bottom_nav};
use crate::controls::button::{
  ActionButtonStyle, BackButtonVariant, action_button, back_button, profile_button, tutorial_button,
};
use crate::controls::checkbox::checkbox_row;
use crate::controls::choice_card::radio_card;
use crate::controls::confirmation::confirmation_modal;
use crate::controls::guess_button::{GuessButtonStyle, guess_button};
use crate::controls::segmented::SegmentedControl;
use crate::controls::slider::slider;
use crate::controls::stepper::{NumberStepper, number_stepper};
use crate::controls::switch::Switch;
use crate::gui_theme::{GuiPalette, border_strong};
use crate::toast::{ToastQueue, ToastTone};
use gpui::{
  AnyElement, AppContext as _, Context, Entity, FontWeight, InteractiveElement, IntoElement,
  ParentElement, StatefulInteractiveElement, Styled, Window, div, px, rgb, rgba,
};
use gpui_kit::base::input::{Input, InputState};
use gpui_kit::base::slider::SliderState;
use gpui_kit::component::button::Button;
use skyshield_core::achievements::AchievementId;
use skyshield_core::settings::ThemePref;
use std::time::Instant;

pub const DEV_UNLOCK_TAPS: u8 = 5;

pub struct DevScreenState {
  pub open: bool,
  taps: u8,
  pub popup_open: bool,
  pub input: Option<Entity<InputState>>,
  pub slider: Option<Entity<SliderState>>,
  pub switch_on: bool,
  pub checked: bool,
  pub segmented: usize,
  pub stepper_value: i32,
  pub selected_theme: ThemePref,
  pub nav_tab: NavTab,
}

impl Default for DevScreenState {
  fn default() -> Self {
    Self {
      open: false,
      taps: 0,
      popup_open: false,
      input: None,
      slider: None,
      switch_on: true,
      checked: true,
      segmented: 0,
      stepper_value: 5,
      selected_theme: ThemePref::AbyssArctic,
      nav_tab: NavTab::Play,
    }
  }
}

impl DevScreenState {
  pub fn register_tap(&mut self) -> bool {
    self.taps = self.taps.saturating_add(1);
    if self.taps >= DEV_UNLOCK_TAPS {
      self.taps = 0;
      self.open = true;
      true
    } else {
      false
    }
  }

  pub fn ensure_input<V: 'static>(&mut self, window: &mut Window, cx: &mut Context<V>) {
    if self.input.is_none() {
      self.input = Some(cx.new(|cx| InputState::new(window, cx).placeholder("Type test text...")));
    }
    if self.slider.is_none() {
      self.slider = Some(cx.new(|_| SliderState::new().min(0.0).max(100.0).default_value(60.0)));
    }
  }

  pub fn close(&mut self) {
    self.open = false;
    self.popup_open = false;
  }
}

#[allow(clippy::too_many_arguments)]
pub fn render_dev_screen<V: 'static>(
  state: &DevScreenState,
  palette: GuiPalette,
  top_pad: f32,
  bottom_pad: f32,
  left_pad: f32,
  right_pad: f32,
  cx: &mut Context<V>,
  on_close: impl Fn(&mut V, &mut Window, &mut Context<V>) + 'static,
  toasts_mut: impl Fn(&mut V) -> &mut ToastQueue + Copy + 'static,
  state_mut: impl Fn(&mut V) -> &mut DevScreenState + Copy + 'static,
) -> AnyElement {
  let input_value = state
    .input
    .as_ref()
    .map(|input| input.read(cx).value().to_string())
    .unwrap_or_default();

  let neutral = || ActionButtonStyle::dialog(palette);
  let success = || {
    ActionButtonStyle::dialog(palette)
      .border_color(rgba(border_strong(palette.win)))
      .text_color(palette.win)
  };
  let danger = || {
    ActionButtonStyle::dialog(palette)
      .border_color(rgba(border_strong(palette.hot)))
      .text_color(palette.hot)
  };

  let seg_buttons = ["One", "Two", "Three"]
    .into_iter()
    .enumerate()
    .map(|(i, label)| {
      Button::new(("dev-seg", i))
        .flex_1()
        .h(px(44.0))
        .text_sm()
        .text_color(rgb(if state.segmented == i {
          palette.accent
        } else {
          palette.muted
        }))
        .child(label)
        .on_click(cx.listener(move |this, _, _, cx| {
          state_mut(this).segmented = i;
          cx.notify();
        }))
        .into_any_element()
    });

  let stepper = number_stepper(
    NumberStepper {
      down_id: "dev-step-down",
      up_id: "dev-step-up",
      index: 0,
      label: div()
        .text_sm()
        .text_color(rgb(palette.foreground))
        .child("Stepper")
        .into_any_element(),
      value: div()
        .text_sm()
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(palette.accent))
        .child(state.stepper_value.to_string())
        .into_any_element(),
      accessibility_base: "Stepper".into(),
      wide: true,
      palette,
    },
    {
      let view = cx.entity();
      move |_, _, cx| {
        view.update(cx, |this, cx| {
          let s = state_mut(this);
          s.stepper_value = s.stepper_value.saturating_sub(1);
          cx.notify();
        });
      }
    },
    {
      let view = cx.entity();
      move |_, _, cx| {
        view.update(cx, |this, cx| {
          let s = state_mut(this);
          s.stepper_value = s.stepper_value.saturating_add(1);
          cx.notify();
        });
      }
    },
    cx,
  );

  let nav_view = cx.entity();
  let nav_preview = bottom_nav(
    Some(state.nav_tab),
    true,
    palette,
    false,
    move |tab, _, cx| {
      nav_view.update(cx, |this, cx| {
        state_mut(this).nav_tab = tab;
        cx.notify();
      });
    },
  );

  let body =
    div()
      .id("dev-screen-scroll")
      .flex_1()
      .min_h(px(0.0))
      .overflow_y_scroll()
      .flex()
      .flex_col()
      .gap(px(14.0))
      .pb(px(16.0))
      .child(
        section("Toasts", palette).child(
          div()
            .flex()
            .flex_wrap()
            .gap(px(8.0))
            .child(
              action_button("dev-toast-accent", "Accent".into(), neutral()).on_click(cx.listener(
                move |this, _, _, cx| {
                  toasts_mut(this).push_message(
                    "Accent notification test",
                    ToastTone::Accent,
                    Instant::now(),
                  );
                  cx.notify();
                },
              )),
            )
            .child(
              action_button("dev-toast-success", "Success".into(), success()).on_click(
                cx.listener(move |this, _, _, cx| {
                  toasts_mut(this).push_message(
                    "Saved successfully",
                    ToastTone::Success,
                    Instant::now(),
                  );
                  cx.notify();
                }),
              ),
            )
            .child(
              action_button("dev-toast-error", "Error".into(), danger()).on_click(cx.listener(
                move |this, _, _, cx| {
                  toasts_mut(this).push_message(
                    "Network request failed",
                    ToastTone::Error,
                    Instant::now(),
                  );
                  cx.notify();
                },
              )),
            )
            .child(
              action_button("dev-toast-achievement", "Achievement".into(), neutral()).on_click(
                cx.listener(move |this, _, _, cx| {
                  toasts_mut(this).push_achievement(AchievementId::FirstVictory, Instant::now());
                  cx.notify();
                }),
              ),
            )
            .child(
              action_button("dev-toast-locked", "Locked hint".into(), neutral()).on_click(
                cx.listener(move |this, _, _, cx| {
                  toasts_mut(this).push_locked_hint(AchievementId::FirstVictory, Instant::now());
                  cx.notify();
                }),
              ),
            )
            .child(
              action_button("dev-toast-burst", "Burst ×4".into(), neutral()).on_click(cx.listener(
                move |this, _, _, cx| {
                  let now = Instant::now();
                  let queue = toasts_mut(this);
                  queue.push_message("Burst #1 (Accent)", ToastTone::Accent, now);
                  queue.push_message("Burst #2 (Success)", ToastTone::Success, now);
                  queue.push_message("Burst #3 (Queued FIFO)", ToastTone::Error, now);
                  queue.push_achievement(AchievementId::FirstVictory, now);
                  cx.notify();
                },
              )),
            ),
        ),
      )
      .child(
        section("Buttons", palette)
          .child(
            div()
              .flex()
              .flex_wrap()
              .items_center()
              .gap(px(8.0))
              .child(action_button("dev-btn-dialog", "Dialog".into(), neutral()))
              .child(action_button(
                "dev-btn-compact",
                "Compact".into(),
                ActionButtonStyle::compact(palette),
              ))
              .child(action_button(
                "dev-btn-menu",
                "Menu".into(),
                ActionButtonStyle::menu(palette),
              )),
          )
          .child(
            div()
              .flex()
              .flex_wrap()
              .items_center()
              .gap(px(8.0))
              .child(back_button(
                "dev-back-icon",
                "Back".into(),
                palette,
                BackButtonVariant::Icon,
                cx,
              ))
              .child(back_button(
                "dev-back-text",
                "Back".into(),
                palette,
                BackButtonVariant::Text,
                cx,
              ))
              .child(tutorial_button(
                "dev-tutorial-btn",
                "Tutorial".into(),
                palette,
              ))
              .child(profile_button(
                "dev-profile-empty",
                "Profile".into(),
                false,
                palette,
              ))
              .child(profile_button(
                "dev-profile-active",
                "Profile".into(),
                true,
                palette,
              )),
          ),
      )
      .child(
        section("Guess Buttons", palette).child(
          div()
            .grid()
            .grid_cols(5)
            .gap(px(8.0))
            .child(guess_button(
              "dev-guess-1",
              12,
              GuessButtonStyle::new(palette, 48.0),
            ))
            .child(guess_button(
              "dev-guess-2",
              27,
              GuessButtonStyle::new(palette, 48.0).selected(true),
            ))
            .child(guess_button(
              "dev-guess-3",
              44,
              GuessButtonStyle::new(palette, 48.0).revealed(true),
            ))
            .child(guess_button(
              "dev-guess-4",
              73,
              GuessButtonStyle::new(palette, 48.0).winner(true),
            ))
            .child(guess_button(
              "dev-guess-5",
              99,
              GuessButtonStyle::new(palette, 48.0).disabled(true),
            )),
        ),
      )
      .child(
        section("Inputs", palette)
          .children(state.input.as_ref().map(|input| {
            div()
              .w_full()
              .h(px(40.0))
              .flex_none()
              .child(Input::new(input))
          }))
          .child(
            div()
              .text_xs()
              .text_color(rgb(palette.muted))
              .child(format!("Value: {input_value}")),
          ),
      )
      .child(
        section("Toggles & Choice", palette)
          .child(
            div()
              .flex()
              .items_center()
              .gap(px(12.0))
              .child(
                div()
                  .id("dev-switch-wrap")
                  .cursor_pointer()
                  .on_click(cx.listener(move |this, _, _, cx| {
                    let s = state_mut(this);
                    s.switch_on = !s.switch_on;
                    cx.notify();
                  }))
                  .child(Switch::new("dev-switch", state.switch_on, false, palette)),
              )
              .child(div().text_sm().text_color(rgb(palette.foreground)).child(
                if state.switch_on {
                  "Switch: ON"
                } else {
                  "Switch: OFF"
                },
              )),
          )
          .child(
            checkbox_row(
              "dev-checkbox",
              "Checkbox row".into(),
              state.checked,
              palette,
              cx,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
              let s = state_mut(this);
              s.checked = !s.checked;
              cx.notify();
            })),
          )
          .child(
            SegmentedControl::new("dev-segmented", state.segmented, palette, false)
              .buttons(seg_buttons),
          )
          .child(
            div()
              .flex()
              .gap(px(8.0))
              .child(
                radio_card(
                  "dev-theme-abyss",
                  ThemePref::AbyssArctic,
                  "Abyss / Arctic".into(),
                  state.selected_theme == ThemePref::AbyssArctic,
                  palette,
                  true,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                  state_mut(this).selected_theme = ThemePref::AbyssArctic;
                  cx.notify();
                })),
              )
              .child(
                radio_card(
                  "dev-theme-magma",
                  ThemePref::MagmaSolstice,
                  "Magma / Solstice".into(),
                  state.selected_theme == ThemePref::MagmaSolstice,
                  palette,
                  true,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                  state_mut(this).selected_theme = ThemePref::MagmaSolstice;
                  cx.notify();
                })),
              )
              .child(
                radio_card(
                  "dev-theme-voltaic",
                  ThemePref::VoltaicBlossom,
                  "Voltaic / Blossom".into(),
                  state.selected_theme == ThemePref::VoltaicBlossom,
                  palette,
                  true,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                  state_mut(this).selected_theme = ThemePref::VoltaicBlossom;
                  cx.notify();
                })),
              ),
          ),
      )
      .child(
        section("Stepper & Slider", palette)
          .child(stepper)
          .children(state.slider.as_ref().map(|s| {
            div()
              .w_full()
              .py(px(4.0))
              .child(slider(s, "Dev slider", false, palette))
          })),
      )
      .child(section("Bottom Nav", palette).child(nav_preview))
      .child(section("Popups", palette).child(
        action_button("dev-open-popup", "Open modal popup".into(), neutral()).on_click(
          cx.listener(move |this, _, _, cx| {
            state_mut(this).popup_open = true;
            cx.notify();
          }),
        ),
      ));

  let mut overlay = div()
    .id("dev-screen-overlay")
    .occlude()
    .absolute()
    .top_0()
    .right_0()
    .bottom_0()
    .left_0()
    .bg(rgb(palette.background))
    .pt(px(top_pad))
    .pb(px(bottom_pad))
    .pl(px(16.0 + left_pad))
    .pr(px(16.0 + right_pad))
    .flex()
    .flex_col()
    .gap(px(12.0))
    .child(
      div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(10.0))
        .child(
          back_button(
            "dev-screen-back",
            "Back".into(),
            palette,
            BackButtonVariant::Icon,
            cx,
          )
          .on_click(cx.listener(move |this, _, window, cx| {
            on_close(this, window, cx);
          })),
        )
        .child(
          div()
            .text_lg()
            .font_weight(FontWeight::BOLD)
            .text_color(rgb(palette.foreground))
            .child("Dev Sandbox"),
        ),
    )
    .child(body);

  if state.popup_open {
    let actions = div()
      .flex()
      .gap(px(8.0))
      .justify_end()
      .child(
        action_button("dev-popup-cancel", "Cancel".into(), neutral()).on_click(cx.listener(
          move |this, _, _, cx| {
            state_mut(this).popup_open = false;
            cx.notify();
          },
        )),
      )
      .child(
        action_button("dev-popup-ok", "Confirm".into(), success()).on_click(cx.listener(
          move |this, _, _, cx| {
            state_mut(this).popup_open = false;
            toasts_mut(this).push_message("Popup confirmed", ToastTone::Success, Instant::now());
            cx.notify();
          },
        )),
      )
      .into_any_element();

    overlay = overlay.child(confirmation_modal(
      "dev-sample-popup",
      palette,
      "Sample confirmation modal".into(),
      actions,
    ));
  }

  overlay.into_any_element()
}

fn section(title: &'static str, palette: GuiPalette) -> gpui::Div {
  div()
    .w_full()
    .flex_none()
    .rounded(px(14.0))
    .bg(rgb(palette.surface))
    .border_1()
    .border_color(rgba(border_strong(palette.muted)))
    .p(px(12.0))
    .flex()
    .flex_col()
    .gap(px(10.0))
    .child(
      div()
        .text_sm()
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(palette.foreground))
        .child(title),
    )
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn opens_only_on_fifth_tap_and_resets() {
    let mut state = DevScreenState::default();
    for _ in 0..(DEV_UNLOCK_TAPS - 1) {
      assert!(!state.register_tap());
      assert!(!state.open);
    }
    assert!(state.register_tap());
    assert!(state.open);

    state.close();
    assert!(!state.open);
    assert!(!state.register_tap());
  }
}
