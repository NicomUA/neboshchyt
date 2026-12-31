use super::panels::panel_column;
use crate::controls::segmented::SegmentedControl;
use crate::gui_theme::{GuiPalette, accent_soft, border_strong, with_alpha};
use crate::leaderboard_client::{ApiError, error_message};
use gpui::{AnyElement, FontWeight, InteractiveElement, ParentElement, Styled, div, px, rgb, rgba};
use rust_i18n::t;
use skyshield_core::leaderboard::{LeaderboardPeriod, LeaderboardResponse};

#[derive(Default)]
pub struct LeaderboardViewState {
  pub period: LeaderboardPeriod,
  pub loading: bool,
  pub error: Option<ApiError>,
  pub data: Option<LeaderboardResponse>,
}

pub struct LeaderboardActions {
  pub refresh: AnyElement,
  pub select_all: AnyElement,
  pub select_week: AnyElement,
  pub open_profile: Option<AnyElement>,
  pub reduced_motion: bool,
}

pub fn content(
  state: &LeaderboardViewState,
  palette: GuiPalette,
  heading: gpui::Div,
  actions: LeaderboardActions,
) -> gpui::Div {
  let mut root = panel_column().child(
    div()
      .flex()
      .items_center()
      .gap(px(8.0))
      .child(heading.flex_1().min_w(px(0.0)))
      .child(actions.refresh),
  );

  if let Some(open_profile) = actions.open_profile {
    root = root.child(
      div()
        .p(px(12.0))
        .rounded(px(14.0))
        .border_1()
        .border_color(rgba(border_strong(palette.accent)))
        .bg(rgba(accent_soft(palette.accent)))
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(
          div()
            .text_sm()
            .text_color(rgb(palette.foreground))
            .child(t!("leaderboard.no_profile_banner").to_string()),
        )
        .child(open_profile),
    );
  }

  let selected_period = match state.period {
    LeaderboardPeriod::All => 0,
    LeaderboardPeriod::Week => 1,
  };
  root = root.child(
    SegmentedControl::new(
      "leaderboard-period",
      selected_period,
      palette,
      actions.reduced_motion,
    )
    .buttons([actions.select_all, actions.select_week]),
  );

  let body = if state.loading && state.data.is_none() {
    skeleton_list(palette)
  } else if let Some(err) = &state.error {
    status_card(palette, error_message(err), palette.hot)
  } else if let Some(data) = &state.data
    && !data.top.is_empty()
  {
    let mut list = div().flex().flex_col().gap(px(6.0));
    let mut me_in_top = false;
    for entry in &data.top {
      if entry.is_me {
        me_in_top = true;
      }
      list = list.child(entry_row(
        palette,
        entry.rank,
        &entry.callsign,
        entry.hits,
        entry.is_me,
      ));
    }

    if !me_in_top && let Some(me) = &data.me {
      list = list
        .child(
          div()
            .h(px(1.0))
            .my(px(4.0))
            .bg(rgba(border_strong(palette.muted))),
        )
        .child(entry_row(palette, me.rank, &me.callsign, me.hits, true));
    }

    list
  } else {
    status_card(palette, t!("leaderboard.empty").to_string(), palette.muted)
  };

  root.child(
    div()
      .flex()
      .flex_col()
      .flex_1()
      .min_h(px(320.0))
      .child(body),
  )
}

pub fn period_tab(
  id: &'static str,
  label: String,
  active: bool,
  palette: GuiPalette,
) -> gpui::Stateful<gpui::Div> {
  div()
    .id(id)
    .flex_1()
    .h(px(44.0))
    .px(px(12.0))
    .rounded(px(10.0))
    .flex()
    .items_center()
    .justify_center()
    .text_sm()
    .font_weight(if active {
      FontWeight::BOLD
    } else {
      FontWeight::MEDIUM
    })
    .text_color(rgb(if active {
      palette.foreground
    } else {
      palette.muted
    }))
    .cursor_pointer()
    .child(label)
}

fn entry_row(palette: GuiPalette, rank: i64, callsign: &str, hits: i64, is_me: bool) -> gpui::Div {
  let stripe = match rank {
    1 => palette.warm,
    2 => palette.accent,
    3 => palette.cold,
    _ => palette.muted,
  };
  let name = if is_me {
    format!("{callsign} ({})", t!("leaderboard.you"))
  } else {
    callsign.to_owned()
  };

  div()
    .min_h(px(48.0))
    .px(px(12.0))
    .py(px(8.0))
    .rounded(px(12.0))
    .border_1()
    .border_color(if is_me {
      rgb(palette.accent)
    } else {
      rgba(border_strong(palette.muted))
    })
    .border_l(px(4.0))
    .border_color(rgb(if is_me { palette.accent } else { stripe }))
    .bg(if is_me {
      rgba(accent_soft(palette.accent))
    } else {
      rgb(palette.surface)
    })
    .flex()
    .items_center()
    .gap(px(10.0))
    .child(
      div()
        .w(px(42.0))
        .font_family("Neboshchyt Pixel")
        .text_size(px(18.0))
        .text_color(rgb(stripe))
        .child(format!("#{rank}")),
    )
    .child(
      div()
        .flex_1()
        .min_w(px(0.0))
        .text_sm()
        .font_weight(if is_me {
          FontWeight::BOLD
        } else {
          FontWeight::MEDIUM
        })
        .text_color(rgb(palette.foreground))
        .child(name),
    )
    .child(
      div()
        .font_family("Neboshchyt Pixel")
        .text_size(px(20.0))
        .text_color(rgb(palette.warm))
        .child(hits.to_string()),
    )
}

fn skeleton_list(palette: GuiPalette) -> gpui::Div {
  let bar = rgba(with_alpha(palette.muted, 48));
  let border = rgba(border_strong(palette.muted));
  let widths = [120.0_f32, 160.0, 100.0, 145.0, 115.0, 135.0];
  let mut list = div().flex().flex_col().gap(px(6.0));
  for width in widths {
    list = list.child(
      div()
        .min_h(px(48.0))
        .px(px(12.0))
        .py(px(8.0))
        .rounded(px(12.0))
        .border_1()
        .border_color(border)
        .border_l(px(4.0))
        .border_color(bar)
        .bg(rgb(palette.surface))
        .flex()
        .items_center()
        .gap(px(10.0))
        .child(div().w(px(30.0)).h(px(16.0)).rounded(px(4.0)).bg(bar))
        .child(
          div()
            .flex_1()
            .min_w(px(0.0))
            .child(div().w(px(width)).h(px(14.0)).rounded(px(4.0)).bg(bar)),
        )
        .child(div().w(px(36.0)).h(px(16.0)).rounded(px(4.0)).bg(bar)),
    );
  }
  list
}

fn status_card(palette: GuiPalette, message: String, color: u32) -> gpui::Div {
  div()
    .p(px(16.0))
    .rounded(px(14.0))
    .border_1()
    .border_color(rgba(border_strong(palette.muted)))
    .bg(rgb(palette.surface))
    .text_center()
    .text_sm()
    .text_color(rgb(color))
    .child(message)
}
