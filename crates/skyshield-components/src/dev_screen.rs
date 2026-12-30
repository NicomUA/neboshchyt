use crate::controls::bottom_nav::{NavTab, bottom_nav};
use crate::controls::button::{
  ActionButtonStyle, BackButtonVariant, action_button, back_button, profile_button, tutorial_button,
};
use crate::controls::choice_card::radio_card;
use crate::controls::confirmation::confirmation_modal_with_body;
use crate::controls::guess_button::{GuessButtonStyle, guess_button};
use crate::controls::layout::section_label;
use crate::controls::segmented::{SegmentedControl, segment_button};
use crate::controls::select::{
  LanguageIconStyle, LanguageOption, SelectStyle, language_options, select,
};
use crate::controls::slider::slider_control_layout;
use crate::controls::stepper::{NumberStepper, number_stepper};
use crate::controls::switch::{Switch, switch_row};
use crate::volume::volume_control;
use crate::gui_theme::{GuiPalette, border_strong, on_fill_color};
use crate::screens::custom_setup::code_section;
use crate::toast::{ToastQueue, ToastTone};
use gpui::{
  AnyElement, AppContext as _, Context, Entity, FontWeight, InteractiveElement, IntoElement,
  ParentElement, StatefulInteractiveElement, Styled, Window, div, px, rgb, rgba,
};
use gpui_kit::base::slider::SliderState;
use gpui_kit::component::input::{Input, InputState, Textarea, TextareaState};
use gpui_kit::component::select::SelectState;
use skyshield_core::achievements::AchievementId;
use skyshield_core::settings::ThemePref;
use std::time::Instant;

pub const DEV_UNLOCK_TAPS: u8 = 5;

pub struct DevScreenState {
  pub open: bool,
  taps: u8,
  pub popup_open: bool,
  popup_kind: u8,
  pub input: Option<Entity<InputState>>,
  code_input: Option<Entity<InputState>>,
  message_input: Option<Entity<TextareaState>>,
  language_select: Option<Entity<SelectState<Vec<LanguageOption>>>>,
  pub slider: Option<Entity<SliderState>>,
  pub switch_on: bool,
  volume_enabled: bool,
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
      popup_kind: 0,
      input: None,
      code_input: None,
      message_input: None,
      language_select: None,
      slider: None,
      switch_on: true,
      volume_enabled: true,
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
      self.input = Some(cx.new(|cx| InputState::new(window, cx).placeholder("Enter callsign...")));
    }
    if self.code_input.is_none() {
      self.code_input =
        Some(cx.new(|cx| InputState::new(window, cx).placeholder("XXXX-XXXX-XXXX")));
    }
    if self.message_input.is_none() {
      self.message_input = Some(cx.new(|cx| TextareaState::new(window, cx).rows(3)));
    }
    if self.language_select.is_none() {
      let options = language_options(LanguageIconStyle::Native);
      self.language_select = Some(cx.new(|cx| SelectState::new(options, None, window, cx)));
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
      segment_button(("dev-seg", i), label, state.segmented == i, palette)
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
  let nav_preview_wide = bottom_nav(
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
  )
  .id_scope("dev-nav-wide");
  let nav_view_compact = cx.entity();
  let nav_preview_compact = bottom_nav(
    Some(state.nav_tab),
    false,
    palette,
    false,
    move |tab, _, cx| {
      nav_view_compact.update(cx, |this, cx| {
        state_mut(this).nav_tab = tab;
        cx.notify();
      });
    },
  )
  .id_scope("dev-nav-compact");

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
        section("Toasts", palette)
          .child(subgroup("toast::{ToastQueue, ToastTone, toast_card}", palette))
          .child(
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
          .child(subgroup(
            "controls::button::{action_button, ActionButtonStyle}",
            palette,
          ))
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
              ))
              .child(action_button(
                "dev-btn-modal",
                "Modal".into(),
                ActionButtonStyle::modal(palette),
              )),
          )
          .child(subgroup(
            "controls::button::{back_button, tutorial_button, profile_button}",
            palette,
          ))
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
        section("Guess Buttons", palette)
          .child(subgroup("controls::guess_button::guess_button", palette))
          .child(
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
              .flex()
              .flex_col()
              .gap(px(4.0))
              .child(subgroup(
                "gpui_kit::component::input::Input (Profile callsign)",
                palette,
              ))
              .child(
                Input::new(input)
                  .rounded(px(12.0))
                  .border_color(rgb(palette.accent)),
              )
              .child(
                div()
                  .text_xs()
                  .text_color(rgb(palette.muted))
                  .child(format!("Value: {input_value}")),
              )
          }))
          .children(state.code_input.as_ref().map(|code_input| {
            let copy_button = action_button(
              "dev-code-copy",
              "Copy".into(),
              ActionButtonStyle::compact(palette),
            )
            .into_any_element();
            let input_field = gpui_kit::base::input::Input::new(code_input).into_any_element();
            let launch_button = action_button(
              "dev-code-launch",
              "Start".into(),
              ActionButtonStyle::compact(palette)
                .bg(palette.accent)
                .border(false)
                .text_color(on_fill_color(palette.accent)),
            )
            .into_any_element();
            div()
              .flex()
              .flex_col()
              .gap(px(4.0))
              .child(subgroup(
                "screens::custom_setup::code_section + base::input::Input",
                palette,
              ))
              .child(code_section(
                "dev-code-preview",
                "ABCD-1234-WXYZ".into(),
                copy_button,
                input_field,
                launch_button,
                false,
                palette,
              ))
          }))
          .children(state.message_input.as_ref().map(|message_input| {
            div()
              .flex()
              .flex_col()
              .gap(px(4.0))
              .child(subgroup(
                "gpui_kit::component::input::Textarea (Feedback message)",
                palette,
              ))
              .child(
                Textarea::new(message_input)
                  .rounded(px(12.0))
                  .border_color(rgb(palette.accent)),
              )
          })),
      )
      .child(
        section("Toggles & Choice", palette)
          .child(subgroup("controls::switch::switch_row", palette))
          .child(
            switch_row(
              "dev-switch-row",
              if state.switch_on {
                "Switch row: ON".into()
              } else {
                "Switch row: OFF".into()
              },
              state.switch_on,
              palette,
              false,
              cx,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
              let s = state_mut(this);
              s.switch_on = !s.switch_on;
              cx.notify();
            })),
          )
          .children(state.language_select.as_ref().map(|picker| {
            div()
              .flex()
              .flex_col()
              .gap(px(4.0))
              .child(subgroup("controls::select::select", palette))
              .child(select(
                picker,
                "dev-language-select",
                "Language",
                SelectStyle::new(palette, 44.0),
              ))
          }))
          .child(subgroup(
            "controls::segmented::{SegmentedControl, segment_button}",
            palette,
          ))
          .child(
            SegmentedControl::new("dev-segmented", state.segmented, palette, false)
              .buttons(seg_buttons),
          )
          .child(subgroup("controls::choice_card::radio_card", palette))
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
          .child(subgroup("controls::stepper::number_stepper", palette))
          .child(stepper)
          .children(state.slider.as_ref().map(|s| {
            let toggle = div()
              .id("dev-volume-toggle")
              .cursor_pointer()
              .on_click(cx.listener(move |this, _, _, cx| {
                let s = state_mut(this);
                s.volume_enabled = !s.volume_enabled;
                cx.notify();
              }))
              .child(Switch::new(
                "dev-volume-switch",
                state.volume_enabled,
                false,
                palette,
              ));
            div()
              .flex()
              .flex_col()
              .gap(px(4.0))
              .child(subgroup(
                "volume::volume_control + controls::slider::slider_control_layout",
                palette,
              ))
              .child(slider_control_layout(
                volume_control(s, "Volume".into(), state.volume_enabled, true, palette, cx),
                toggle,
                40.0,
              ))
          })),
      )
      .child(
        section("Bottom Nav", palette)
          .child(subgroup("controls::bottom_nav::bottom_nav (wide)", palette))
          .child(nav_preview_wide)
          .child(subgroup(
            "controls::bottom_nav::bottom_nav (compact)",
            palette,
          ))
          .child(nav_preview_compact),
      )
      .child(
        section("Popups", palette)
          .child(subgroup(
            "controls::confirmation::confirmation_modal_with_body",
            palette,
          ))
          .child(
          div()
            .flex()
            .flex_wrap()
            .gap(px(8.0))
            .child(
              action_button("dev-open-popup", "Confirm modal".into(), success()).on_click(
                cx.listener(move |this, _, _, cx| {
                  let s = state_mut(this);
                  s.popup_kind = 0;
                  s.popup_open = true;
                  cx.notify();
                }),
              ),
            )
            .child(
              action_button("dev-open-popup-danger", "Danger modal".into(), danger()).on_click(
                cx.listener(move |this, _, _, cx| {
                  let s = state_mut(this);
                  s.popup_kind = 1;
                  s.popup_open = true;
                  cx.notify();
                }),
              ),
            )
            .child(
              action_button("dev-open-popup-info", "Info modal".into(), neutral()).on_click(
                cx.listener(move |this, _, _, cx| {
                  let s = state_mut(this);
                  s.popup_kind = 2;
                  s.popup_open = true;
                  cx.notify();
                }),
              ),
            ),
        ),
      );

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
    let (title, body, actions) = match state.popup_kind {
      1 => {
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
            action_button("dev-popup-ok", "Delete".into(), danger()).on_click(cx.listener(
              move |this, _, _, cx| {
                state_mut(this).popup_open = false;
                toasts_mut(this).push_message("Item deleted", ToastTone::Error, Instant::now());
                cx.notify();
              },
            )),
          )
          .into_any_element();
        (
          "Delete mission data?",
          "This removes saved attempts and local progress. This action cannot be undone.",
          actions,
        )
      }
      2 => {
        let actions = div()
          .flex()
          .gap(px(8.0))
          .justify_end()
          .child(
            action_button("dev-popup-ok", "Got it".into(), neutral()).on_click(cx.listener(
              move |this, _, _, cx| {
                state_mut(this).popup_open = false;
                cx.notify();
              },
            )),
          )
          .into_any_element();
        (
          "Radar calibration complete",
          "All sensors are online and synced with the latest mission configuration. You can return to the game when ready.",
          actions,
        )
      }
      _ => {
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
        (
          "Sample confirmation modal",
          "Confirm this action to apply the changes immediately and close the dialog.",
          actions,
        )
      }
    };

    overlay = overlay.child(confirmation_modal_with_body(
      "dev-sample-popup",
      palette,
      title.into(),
      Some(body.into()),
      actions,
    ));
  }

  overlay.into_any_element()
}

fn subgroup(name: &'static str, palette: GuiPalette) -> gpui::Div {
  div()
    .text_xs()
    .text_color(rgb(palette.muted))
    .pt(px(2.0))
    .child(name)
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
    .child(section_label(title.into(), palette))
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
