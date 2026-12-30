use crate::mission_assets;
use gpui::{InteractiveElement, ParentElement, StatefulInteractiveElement, Styled, div, px};

pub fn result_rating(
  mission: &skyshield_core::game::mission::MissionState,
) -> gpui::Stateful<gpui::Div> {
  div()
    .id("result-rating")
    .w_full()
    .max_h(px(172.0))
    .overflow_y_scroll()
    .child(
      div()
        .flex()
        .flex_wrap()
        .justify_center()
        .gap(px(8.0))
        .children(
          mission
            .damage_ids()
            .zip(mission.target_models())
            .map(|(damage, model)| {
              div().size(px(52.0)).flex_none().children(
                mission_assets::target(damage, model, false).map(|icon| icon.size(px(52.0))),
              )
            }),
        ),
    )
}

pub fn mission_code_card(
  palette: crate::gui_theme::GuiPalette,
  code: String,
  share: gpui::AnyElement,
) -> gpui::Div {
  use crate::gui_theme::{border_strong, with_alpha};
  use gpui::{FontWeight, rgb, rgba};
  use rust_i18n::t;
  let border = rgba(border_strong(palette.accent));
  div()
    .w_full()
    .rounded(px(10.0))
    .bg(rgba(with_alpha(palette.accent, 0x16)))
    .border_1()
    .border_color(border)
    .pl(px(12.0))
    .pr(px(6.0))
    .py(px(6.0))
    .flex()
    .items_center()
    .justify_between()
    .gap(px(8.0))
    .child(
      div()
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .items_start()
        .gap(px(2.0))
        .child(
          div()
            .text_xs()
            .text_color(rgb(palette.muted))
            .child(t!("code.label").to_string()),
        )
        .child(
          div()
            .text_xs()
            .font_weight(FontWeight::BOLD)
            .text_color(rgb(palette.foreground))
            .child(code),
        ),
    )
    .child(share)
}

pub fn share_button(
  id: &'static str,
  palette: crate::gui_theme::GuiPalette,
  copied: bool,
) -> gpui::Stateful<gpui::Div> {
  use crate::gui_theme::{accent_soft, border_strong};
  use gpui::{rgb, rgba, svg};
  const SHARE_SVG: &[u8] = include_bytes!("../../assets/neboshchyt/icons/share.svg");
  const CHECK_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"><polyline points="20 6 9 17 4 12"/></svg>"#;
  let border = rgba(border_strong(palette.accent));
  let icon_color = if copied {
    palette.accent
  } else {
    palette.foreground
  };
  div()
    .id(id)
    .size(px(44.0))
    .flex_none()
    .flex()
    .items_center()
    .justify_center()
    .rounded(px(8.0))
    .border_1()
    .border_color(if copied { rgb(palette.accent) } else { border })
    .cursor_pointer()
    .hover(|s| {
      s.border_color(rgb(palette.accent))
        .bg(rgba(accent_soft(palette.accent)))
    })
    .child(
      svg()
        .data(if copied { CHECK_SVG } else { SHARE_SVG })
        .size(px(18.0))
        .flex_shrink_0()
        .text_color(rgb(icon_color)),
    )
}

pub struct ResultSlots {
  pub clock: Option<gpui::AnyElement>,
  pub share: gpui::AnyElement,
  pub actions: gpui::AnyElement,
}

pub fn result_modal(
  palette: crate::gui_theme::GuiPalette,
  mission: &skyshield_core::game::mission::MissionState,
  won: bool,
  overlay: &'static str,
  bottom_padding: f32,
  slots: ResultSlots,
) -> gpui::AnyElement {
  let ResultSlots {
    clock,
    share,
    actions,
  } = slots;
  use crate::gui_theme::{MissionIcon, border_strong, mission_icon, with_alpha};
  use gpui::{FontWeight, prelude::*, rgb, rgba};
  use rust_i18n::t;
  use skyshield_core::{
    app::mission_attempts,
    game::mission::{Outcome, Phase},
  };
  let status = if won { palette.win } else { palette.hot };
  let score = status;
  let border = rgba(border_strong(palette.accent));
  let reason = match mission.phase() {
    Phase::Finished(Outcome::TimeExpired) => Some(t!("mission.time_expired").to_string()),
    Phase::Finished(Outcome::AttemptsExhausted) => {
      Some(t!("mission.attempts_exhausted").to_string())
    }
    _ => None,
  };
  let attempts = div()
    .w_full()
    .text_size(px(15.0))
    .flex()
    .items_center()
    .gap(px(4.0))
    .when(won, |el| el.justify_between().flex_wrap())
    .when(!won, |el| el.flex_col().text_center())
    .child(
      div()
        .text_color(rgb(if won { palette.muted } else { status }))
        .when(!won, |el| {
          el.text_size(px(20.0)).font_weight(FontWeight::BOLD)
        })
        .child(reason.unwrap_or_else(|| t!("play.guesses").to_string())),
    )
    .child(
      div()
        .text_color(rgb(if won { score } else { palette.foreground }))
        .when(!won, |el| el.text_size(px(20.0)))
        .font_weight(FontWeight::BOLD)
        .child(mission_attempts(mission)),
    );
  let rating = result_rating(mission);

  div()
    .id(overlay)
    .occlude()
    .absolute()
    .inset_0()
    .bg(rgba(with_alpha(palette.background, 0x9E)))
    .flex()
    .items_center()
    .justify_center()
    .px(px(16.0))
    .pt(px(12.0))
    .pb(px(bottom_padding))
    .child(
      div()
        .id("result-scroll")
        .w_full()
        .max_w(px(396.0))
        .max_h_full()
        .overflow_y_scroll()
        .rounded(px(18.0))
        .bg(rgb(palette.surface))
        .border_1()
        .border_color(rgb(palette.accent))
        .child(
          div()
            .w_full()
            .p(px(20.0))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(12.0))
            .child(
              div()
                .w_full()
                .font_family("Neboshchyt Pixel")
                .text_size(px(if won { 30.0 } else { 24.0 }))
                .text_center()
                .text_color(rgb(status))
                .child(if won {
                  t!("win.badge").to_string()
                } else {
                  t!("loss.badge").to_string()
                }),
            )
            .child(
              div()
                .w_full()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(div().flex_1().h(px(1.0)).bg(border))
                .children(mission_icon(MissionIcon::LastLine, 24.0, palette))
                .child(div().flex_1().h(px(1.0)).bg(border)),
            )
            .child(rating)
            .child(
              div()
                .w_full()
                .text_center()
                .child(
                  div()
                    .font_family("Neboshchyt Pixel")
                    .text_size(px(36.0))
                    .text_color(rgb(score))
                    .child(format!(
                      "{} / {}",
                      mission.hits(),
                      mission.config().target_count
                    )),
                )
                .child(
                  div()
                    .text_size(px(15.0))
                    .text_color(rgb(palette.muted))
                    .child(
                      t!(
                        "mission.targets_hit",
                        hits = mission.hits(),
                        total = mission.config().target_count
                      )
                      .to_string(),
                    ),
                ),
            )
            .child(
              div()
                .w_full()
                .border_t_1()
                .border_color(border)
                .pt(px(10.0))
                .child(attempts)
                .children(clock),
            )
            .child(mission_code_card(palette, mission.code(), share))
            .child(actions),
        ),
    )
    .into_any_element()
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::gui_theme::GuiPalette;
  use gpui::IntoElement;

  #[test]
  fn share_button_and_mission_code_card_build_for_both_states() {
    let palette = GuiPalette::new(false);
    for copied in [false, true] {
      let share = share_button("test-share", palette, copied).into_any_element();
      let _card = mission_code_card(palette, "ABCD-1234".to_string(), share);
    }
  }
}
