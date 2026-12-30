use super::settings::{panel_heading, panel_scroll};
use super::*;
use gpui_kit::component::button::Button;
use skyshield_components::controls::button::{
  ActionButtonStyle, BackButtonVariant, action_button, back_button,
};
use skyshield_components::leaderboard_client;
use skyshield_components::screens::leaderboard::{LeaderboardActions, content, period_tab};
use skyshield_core::leaderboard::LeaderboardPeriod;

impl MobileSkyShield {
  pub(super) fn open_leaderboard(&mut self, cx: &mut Context<Self>) {
    self.refresh_leaderboard(self.leaderboard.period, cx);
    self.begin_transition(Screen::Leaderboard, cx);
  }

  pub(super) fn refresh_leaderboard(&mut self, period: LeaderboardPeriod, cx: &mut Context<Self>) {
    self.leaderboard.period = period;
    self.leaderboard.loading = true;
    self.leaderboard.error = None;
    let player_code = self.app.profile.as_ref().map(|p| p.player_code.clone());
    cx.notify();

    let task = cx.background_executor().spawn(async move {
      leaderboard_client::fetch_leaderboard(period, 50, player_code.as_deref())
    });
    cx.spawn(async move |this, cx| {
      let result = task.await;
      let _ = this.update(cx, |this, cx| {
        this.leaderboard.loading = false;
        match result {
          Ok(data) => {
            if let (Some(profile), Some(me)) = (&mut this.app.profile, &data.me) {
              match period {
                LeaderboardPeriod::All => {
                  profile.rank_all = Some(me.rank);
                  profile.hits_total = Some(me.hits);
                }
                LeaderboardPeriod::Week => {
                  profile.rank_week = Some(me.rank);
                }
              }
              this.app.save_profile();
            }
            this.leaderboard.error = None;
            this.leaderboard.data = Some(data);
          }
          Err(err) => {
            this.leaderboard.error = Some(err);
          }
        }
        cx.notify();
      });
    })
    .detach();
  }

  pub(super) fn render_leaderboard(
    &self,
    palette: GuiPalette,
    cx: &mut Context<Self>,
  ) -> gpui::AnyElement {
    let back = back_button(
      "mobile-leaderboard-back",
      t!("common.back").to_string(),
      palette,
      BackButtonVariant::Icon,
      cx,
    )
    .cursor_pointer()
    .on_click(cx.listener(|this, _, _, cx| this.show_menu(cx)));

    let refresh = Button::new("mobile-leaderboard-refresh")
      .outline()
      .size(px(44.0))
      .flex_none()
      .p(px(0.0))
      .rounded(px(12.0))
      .bg(rgb(palette.surface))
      .border_1()
      .border_color(rgba(border_strong(palette.accent)))
      .text_lg()
      .text_color(rgb(palette.accent))
      .cursor_pointer()
      .accessibility_label(t!("leaderboard.refresh").to_string())
      .child(
        gpui::img(std::sync::Arc::new(gpui::Image::from_bytes(
          gpui::ImageFormat::Svg,
          format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#{color:06x}" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 12a9 9 0 1 1-2.64-6.36L21 8"/><path d="M21 3v5h-5"/></svg>"##,
            color = palette.accent
          )
          .into_bytes(),
        )))
        .size(px(20.0))
        .flex_none(),
      )
      .on_click(cx.listener(|this, _, _, cx| {
        this.refresh_leaderboard(this.leaderboard.period, cx);
      }))
      .into_any_element();

    let select_all = period_tab(
      "mobile-leaderboard-period-all",
      t!("leaderboard.period_all").to_string(),
      self.leaderboard.period == LeaderboardPeriod::All,
      palette,
    )
    .on_click(cx.listener(|this, _, _, cx| {
      this.refresh_leaderboard(LeaderboardPeriod::All, cx);
    }))
    .into_any_element();

    let select_week = period_tab(
      "mobile-leaderboard-period-week",
      t!("leaderboard.period_week").to_string(),
      self.leaderboard.period == LeaderboardPeriod::Week,
      palette,
    )
    .on_click(cx.listener(|this, _, _, cx| {
      this.refresh_leaderboard(LeaderboardPeriod::Week, cx);
    }))
    .into_any_element();

    let open_profile = self.app.profile.is_none().then(|| {
      action_button(
        "mobile-leaderboard-open-profile",
        t!("profile.create").to_string(),
        ActionButtonStyle::menu(palette),
      )
      .on_click(cx.listener(|this, _, window, cx| this.open_profile(window, cx)))
      .into_any_element()
    });

    panel_scroll("mobile-leaderboard-scroll")
      .pb(px(60.0))
      .child(content(
        &self.leaderboard,
        palette,
        panel_heading(palette, t!("leaderboard.title").to_string(), back),
        LeaderboardActions {
          refresh,
          select_all,
          select_week,
          open_profile,
        },
      ))
      .into_any_element()
  }
}
