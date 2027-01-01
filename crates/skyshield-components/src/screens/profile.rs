use super::panels::panel_column;
use crate::controls::input::text_input;
use crate::gui_theme::{GuiPalette, accent_soft, border_strong};
use crate::mission_assets;
use gpui::prelude::FluentBuilder;
use gpui::{
  AnyElement, App, AppContext, Entity, Focusable, FontWeight, InteractiveElement, IntoElement,
  ParentElement, Styled, Window, div, px, rgb, rgba,
};
use gpui_kit::component::input::InputState;
use rust_i18n::t;
use skyshield_core::{
  achievements::Achievements,
  leaderboard::{CALLSIGN_MAX_LEN, CALLSIGN_MIN_LEN, PlayerProfile},
};

pub struct ProfileFormState {
  pub callsign_input: Entity<InputState>,
  pub restore_code_input: Entity<InputState>,
  pub restore_key_input: Entity<InputState>,
  pub show_recovery_key: bool,
  pub show_restore_form: bool,
  pub show_rename_form: bool,
  pub busy: bool,
  pub status_message: Option<(String, bool)>,
}

impl ProfileFormState {
  pub fn new(window: &mut Window, cx: &mut App) -> Self {
    let callsign_input = cx.new(|cx| InputState::new(window, cx));
    let restore_code_input = cx.new(|cx| InputState::new(window, cx));
    let restore_key_input = cx.new(|cx| InputState::new(window, cx));
    Self {
      callsign_input,
      restore_code_input,
      restore_key_input,
      show_recovery_key: false,
      show_restore_form: false,
      show_rename_form: false,
      busy: false,
      status_message: None,
    }
  }

  pub fn has_focused_input(&self, window: &Window, cx: &App) -> bool {
    self.callsign_input.focus_handle(cx).is_focused(window)
      || self.restore_code_input.focus_handle(cx).is_focused(window)
      || self.restore_key_input.focus_handle(cx).is_focused(window)
  }
}

pub struct ProfileActions {
  pub primary_action: AnyElement,
  pub generate_callsign: AnyElement,
  pub open_rename: Option<AnyElement>,
  pub copy_code: Option<AnyElement>,
  pub toggle_key: Option<AnyElement>,
  pub copy_key: Option<AnyElement>,
  pub open_leaderboard: AnyElement,
  pub toggle_restore: AnyElement,
}

#[allow(clippy::too_many_arguments)]
pub fn content(
  profile: Option<&PlayerProfile>,
  achievements: &Achievements,
  form: &ProfileFormState,
  next_rank: Option<String>,
  available: (f32, f32),
  palette: GuiPalette,
  heading: gpui::Div,
  actions: ProfileActions,
) -> gpui::Div {
  let wide = mission_assets::wide_layout(available.0, available.1);
  let achievements_section = div()
    .debug_selector(|| "profile-achievements-section".to_string())
    .flex()
    .flex_col()
    .gap(px(12.0))
    .min_w(px(0.0))
    .child(
      div()
        .debug_selector(|| "profile-achievements-heading".to_string())
        .font_family("Neboshchyt Pixel")
        .text_size(px(23.0))
        .child(t!("achievements.title").to_string()),
    )
    .child(crate::achievements::grid(achievements, palette));
  let root = panel_column()
    .when(wide, |column| {
      column.max_w(px(mission_assets::WIDE_CONTENT_WIDTH))
    })
    .child(
      div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(heading.flex_1().min_w(px(0.0)))
        .child(actions.toggle_restore),
    );

  match profile {
    None => root
      .child(
        card(palette)
          .border_l(px(4.0))
          .border_color(rgb(palette.accent))
          .child(
            div()
              .text_sm()
              .text_color(rgb(palette.muted))
              .child(t!("profile.create_hint").to_string()),
          )
          .child(field_label(t!("profile.callsign").to_string(), palette))
          .child(
            div()
              .flex()
              .gap(px(8.0))
              .items_center()
              .child(
                div()
                  .flex_1()
                  .min_w(px(0.0))
                  .child(text_input(&form.callsign_input, palette.accent).disabled(form.busy)),
              )
              .child(actions.generate_callsign),
          )
          .child(callsign_hint(palette))
          .child(actions.primary_action),
      )
      .child(actions.open_leaderboard)
      .child(achievements_section),
    Some(profile) => {
      let rank_label = profile
        .rank_all
        .map_or_else(|| "—".to_string(), |r| format!("#{r}"));
      let hits_label = profile
        .hits_total
        .map_or_else(|| "0".to_string(), |h| h.to_string());
      let masked_key = if form.show_recovery_key {
        profile.recovery_key.clone()
      } else {
        "••••-••••-••••-••••".to_string()
      };

      let identity_section = div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .min_w(px(0.0))
        .justify_between()
        .when(wide, |c| c.flex_1())
        .child(
          div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .child(
              div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .min_w(px(0.0))
                .child(
                  div()
                    .font_family("Neboshchyt Pixel")
                    .text_size(px(26.0))
                    .text_color(rgb(palette.foreground))
                    .child(profile.callsign.clone()),
                )
                .children(actions.open_rename),
            )
            .children(actions.copy_code),
        )
        .when_some(next_rank, |section, text| {
          section.child(
            div()
              .px(px(10.0))
              .py(px(7.0))
              .rounded(px(10.0))
              .bg(rgb(palette.background))
              .border_1()
              .border_color(rgba(border_strong(palette.accent)))
              .text_xs()
              .font_weight(FontWeight::SEMIBOLD)
              .text_color(rgb(palette.accent))
              .child(text),
          )
        })
        .child(
          div()
            .flex()
            .gap(px(10.0))
            .child(stat_tile(
              palette,
              t!("profile.rank").to_string(),
              rank_label,
              palette.accent,
            ))
            .child(stat_tile(
              palette,
              t!("profile.hits").to_string(),
              hits_label,
              palette.warm,
            )),
        );

      let key_section = div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .min_w(px(0.0))
        .justify_between()
        .when(wide, |c| c.flex_1())
        .child(field_label(t!("profile.recovery_key").to_string(), palette))
        .child(
          div()
            .p(px(12.0))
            .rounded(px(10.0))
            .bg(rgb(palette.background))
            .border_1()
            .border_color(rgba(border_strong(palette.muted)))
            .text_center()
            .text_sm()
            .font_weight(FontWeight::BOLD)
            .text_color(rgb(palette.foreground))
            .child(masked_key),
        )
        .child(
          div()
            .flex()
            .gap(px(8.0))
            .children(actions.toggle_key.map(|el| div().flex_1().child(el)))
            .children(actions.copy_key.map(|el| div().flex_1().child(el))),
        )
        .child(
          div()
            .text_xs()
            .text_color(rgb(palette.muted))
            .child(t!("profile.recovery_hint").to_string()),
        );

      let divider = if wide {
        div()
          .w(px(1.0))
          .my(px(2.0))
          .bg(rgba(border_strong(palette.muted)))
      } else {
        div()
          .h(px(1.0))
          .w_full()
          .bg(rgba(border_strong(palette.muted)))
      };

      root
        .child(
          card(palette).child(
            div()
              .flex()
              .when(!wide, |cols| cols.flex_col())
              .when(wide, |cols| cols.items_stretch())
              .gap(px(16.0))
              .child(identity_section)
              .child(divider)
              .child(key_section),
          ),
        )
        .child(actions.open_leaderboard)
        .child(achievements_section)
    }
  }
}

pub fn code_chip(id: &'static str, code: String, palette: GuiPalette) -> gpui::Stateful<gpui::Div> {
  div()
    .id(id)
    .px(px(10.0))
    .py(px(6.0))
    .rounded(px(8.0))
    .bg(rgba(accent_soft(palette.accent)))
    .border_1()
    .border_color(rgba(border_strong(palette.accent)))
    .flex()
    .items_center()
    .gap(px(6.0))
    .text_xs()
    .font_weight(FontWeight::BOLD)
    .text_color(rgb(palette.accent))
    .cursor_pointer()
    .hover(|s| s.border_color(rgb(palette.accent)))
    .child(code)
    .child(
      gpui::svg()
        .data(br#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="9" y="9" width="13" height="13" rx="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/></svg>"#.as_slice())
        .size(px(14.0))
        .flex_none()
        .text_color(rgb(palette.accent)),
    )
}

fn stat_tile(palette: GuiPalette, label: String, value: String, color: u32) -> gpui::Div {
  div()
    .flex_1()
    .min_w(px(0.0))
    .p(px(12.0))
    .rounded(px(12.0))
    .bg(rgb(palette.background))
    .border_1()
    .border_color(rgba(border_strong(palette.muted)))
    .flex()
    .flex_col()
    .gap(px(2.0))
    .child(
      div()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(palette.muted))
        .child(label),
    )
    .child(
      div()
        .font_family("Neboshchyt Pixel")
        .text_size(px(28.0))
        .line_height(px(32.0))
        .text_color(rgb(color))
        .child(value),
    )
}

pub fn callsign_length_error() -> String {
  t!(
    "profile.callsign_length_error",
    min = CALLSIGN_MIN_LEN,
    max = CALLSIGN_MAX_LEN
  )
  .to_string()
}

pub fn rename_modal(
  form: &ProfileFormState,
  palette: GuiPalette,
  bottom_inset: f32,
  generate_callsign: AnyElement,
  save_rename: AnyElement,
  cancel_rename: AnyElement,
) -> AnyElement {
  div()
    .id("profile-rename-modal-overlay")
    .absolute()
    .inset_0()
    .occlude()
    .bg(rgba(0x000000a8))
    .flex()
    .items_center()
    .justify_center()
    .px(px(16.0))
    .pt(px(24.0))
    .pb(px(24.0 + bottom_inset))
    .child(
      card(palette)
        .w_full()
        .max_w(px(420.0))
        .border_color(rgb(palette.accent))
        .child(
          div()
            .font_family("Neboshchyt Pixel")
            .text_size(px(20.0))
            .text_color(rgb(palette.foreground))
            .child(t!("profile.rename").to_string()),
        )
        .when_some(
          form.status_message.as_ref().filter(|(_, is_err)| *is_err),
          |el, (msg, _)| {
            el.child(
              div()
                .text_xs()
                .text_color(rgb(palette.hot))
                .child(msg.clone()),
            )
          },
        )
        .child(field_label(t!("profile.callsign").to_string(), palette))
        .child(
          div()
            .flex()
            .gap(px(8.0))
            .items_center()
            .child(
              div()
                .flex_1()
                .min_w(px(0.0))
                .child(text_input(&form.callsign_input, palette.accent).disabled(form.busy)),
            )
            .child(generate_callsign),
        )
        .child(callsign_hint(palette))
        .child(
          div()
            .flex()
            .gap(px(8.0))
            .pt(px(4.0))
            .child(div().flex_1().child(cancel_rename))
            .child(div().flex_1().child(save_rename)),
        ),
    )
    .into_any_element()
}

pub fn restore_modal(
  form: &ProfileFormState,
  palette: GuiPalette,
  bottom_inset: f32,
  submit_restore: AnyElement,
  cancel_restore: AnyElement,
) -> AnyElement {
  div()
    .id("profile-restore-modal-overlay")
    .absolute()
    .inset_0()
    .occlude()
    .bg(rgba(0x000000a8))
    .flex()
    .items_center()
    .justify_center()
    .px(px(16.0))
    .pt(px(24.0))
    .pb(px(24.0 + bottom_inset))
    .child(
      card(palette)
        .w_full()
        .max_w(px(420.0))
        .border_color(rgb(palette.hot))
        .child(
          div()
            .font_family("Neboshchyt Pixel")
            .text_size(px(20.0))
            .text_color(rgb(palette.foreground))
            .child(t!("profile.restore_title").to_string()),
        )
        .child(
          div()
            .p(px(10.0))
            .rounded(px(10.0))
            .border_1()
            .border_color(rgb(palette.hot))
            .text_xs()
            .text_color(rgb(palette.hot))
            .child(t!("profile.restore_warning").to_string()),
        )
        .when_some(
          form.status_message.as_ref().filter(|(_, is_err)| *is_err),
          |el, (msg, _)| {
            el.child(
              div()
                .text_xs()
                .text_color(rgb(palette.hot))
                .child(msg.clone()),
            )
          },
        )
        .child(field_label(t!("profile.player_code").to_string(), palette))
        .child(text_input(&form.restore_code_input, palette.muted).disabled(form.busy))
        .child(field_label(t!("profile.recovery_key").to_string(), palette))
        .child(text_input(&form.restore_key_input, palette.muted).disabled(form.busy))
        .child(
          div()
            .flex()
            .gap(px(8.0))
            .pt(px(4.0))
            .child(div().flex_1().child(cancel_restore))
            .child(submit_restore),
        ),
    )
    .into_any_element()
}

fn card(palette: GuiPalette) -> gpui::Div {
  div()
    .flex()
    .flex_col()
    .gap(px(12.0))
    .p(px(16.0))
    .rounded(px(14.0))
    .bg(rgb(palette.surface))
    .text_color(rgb(palette.foreground))
}

fn field_label(label: String, palette: GuiPalette) -> gpui::Div {
  div()
    .text_xs()
    .font_weight(FontWeight::SEMIBOLD)
    .text_color(rgb(palette.muted))
    .child(label)
}

fn callsign_hint(palette: GuiPalette) -> gpui::Div {
  div().text_xs().text_color(rgb(palette.muted)).child(
    t!(
      "profile.callsign_hint",
      min = CALLSIGN_MIN_LEN,
      max = CALLSIGN_MAX_LEN
    )
    .to_string(),
  )
}
