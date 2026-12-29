use super::*;
use gpui_kit::component::scroll::{Scrollbar, ScrollbarMode};
use skyshield_components::controls::button::{ActionButtonStyle, action_button};
use skyshield_components::gui_theme::{MissionIcon, mission_icon};
use skyshield_core::game::mission::MissionConfig;
use std::time::Duration;

impl MobileSkyShield {
  pub(super) fn render_menu(
    &self,
    palette: GuiPalette,
    available: (f32, f32),
    cx: &mut Context<Self>,
    fade: ScreenFade,
  ) -> gpui::AnyElement {
    let intro = if matches!(self.app.screen, Screen::Splash) {
      self.app.transition.as_ref()
    } else {
      None
    };
    let reveal = |index| intro.map_or((1.0, 1.0), |transition| transition.splash_reveal(index));
    let (_, footer_opacity) = reveal(3);
    let gear = div()
      .id("home-settings")
      .opacity(reveal(0).1)
      .absolute()
      .top_0()
      .right_0()
      .size(px(44.0))
      .flex()
      .items_center()
      .justify_center()
      .border_1()
      .border_color(rgba(border_strong(palette.accent)))
      .rounded(px(12.0))
      .cursor_pointer()
      .hover(|s| s.border_color(rgb(palette.accent)))
      .children(mission_icon(MissionIcon::Settings, 26.0, palette))
      .on_click(cx.listener(|this, _, _, cx| this.open_settings(cx)));

    let reduced_motion = cx.reduce_motion() || self.app.settings.reduced_motion;
    let city_elapsed = (!reduced_motion).then(|| {
      self
        .menu_frame
        .map_or(Duration::ZERO, |frame| frame.elapsed())
    });
    let wide = mission_assets::wide_layout(available.0, available.1);
    let brand = div()
      .relative()
      .debug_selector(|| "home-brand".into())
      .flex_none()
      .min_h(px(218.0))
      .pt(px(mission_assets::MENU_BRAND_TOP))
      .pb(px(40.0))
      .flex()
      .flex_col()
      .items_center()
      .child(mission_assets::home_city(
        palette,
        city_elapsed,
        0.0,
        reveal(0).1,
      ))
      .child(
        div()
          .opacity(
            if intro.is_some_and(|transition| transition.splash_flight() < 1.0) {
              0.0
            } else {
              1.0
            },
          )
          .child(mission_assets::brand(palette, false)),
      )
      .child(gear);
    let mut cards = div()
      .w_full()
      .grid()
      .grid_cols(if wide { 2 } else { 1 })
      .gap(px(12.0));

    for (index, level) in Level::ALL.into_iter().enumerate() {
      let config = MissionConfig::preset(level);
      let (icon, accent) = match level {
        Level::Easy => (MissionIcon::Training, palette.accent),
        Level::Medium => (MissionIcon::Patrol, palette.accent),
        Level::Hard => (MissionIcon::Night, palette.warm),
        Level::Extreme => (MissionIcon::LastLine, palette.hot),
      };
      let selected = false;
      let attempts = config
        .attempt_budget
        .map_or_else(|| "∞".into(), |n| n.to_string());
      let (stripe, opacity) = reveal(index);
      cards = cards.child(
        div()
          .relative()
          .debug_selector(move || format!("home-card-{index}"))
          .h(px(mission_assets::MENU_CARD_MAX_HEIGHT))
          .flex_none()
          .child(
            div()
              .opacity(opacity)
              .id(("mode", index))
              .relative()
              .h_full()
              .px(px(12.0))
              .py(px(8.0))
              .rounded(px(14.0))
              .border_1()
              .border_color(if selected {
                rgb(accent)
              } else {
                rgba(border_strong(accent))
              })
              .bg(if selected {
                rgba(accent_soft(accent))
              } else {
                rgb(palette.surface_elevated)
              })
              .hover(|s| s.border_color(rgb(accent)))
              .flex()
              .items_center()
              .gap(px(12.0))
              .cursor_pointer()
              .child(
                div()
                  .absolute()
                  .left_0()
                  .top_0()
                  .bottom_0()
                  .w(px(6.0))
                  .rounded(px(14.0))
                  .bg(rgb(accent)),
              )
              .children(mission_icon(icon, 44.0, palette))
              .child(
                div()
                  .flex_1()
                  .min_w_0()
                  .text_size(px(15.0))
                  .text_color(rgb(palette.muted))
                  .child(
                    div()
                      .font_weight(FontWeight::BOLD)
                      .text_size(px(18.0))
                      .text_color(rgb(palette.foreground))
                      .child(level.label()),
                  )
                  .child(format!(
                    "{}: {}–{}",
                    t!("play.range"),
                    config.min,
                    config.max
                  ))
                  .child(format!(
                    "{}: {} · {}: {attempts}",
                    t!("custom.target_count"),
                    config.target_count,
                    t!("play.guesses")
                  )),
              )
              .children(mission_icon(MissionIcon::ChevronRight, 18.0, palette))
              .on_click(cx.listener(move |this, _, _, cx| {
                if matches!(this.app.screen, Screen::Splash) {
                  this.finish_transition(cx);
                }
                this.start_game(level, cx);
              })),
          )
          .children((stripe > 0.0 && opacity < 1.0).then(|| {
            div()
              .absolute()
              .left_0()
              .top_0()
              .bottom_0()
              .w(px(6.0))
              .rounded(px(14.0))
              .bg(rgb(accent))
              .opacity(stripe * (1.0 - opacity))
          })),
      );
    }

    let footer_button = |id, label: String, icon: Option<gpui_kit::Img>| {
      action_button(id, label, ActionButtonStyle::menu(palette).icon(icon))
    };

    let today = skyshield_core::game::daily::utc_day_now();
    let daily_level = skyshield_core::game::daily::daily_level(today);
    let daily_done = self.app.daily_record_today().is_some();
    let daily_streak = self.app.daily_streak_today();
    let daily_accent = if daily_done {
      palette.win
    } else {
      palette.accent
    };
    let daily_meta = if daily_done {
      format!(
        "{} · {}",
        t!("daily.completed"),
        t!("daily.streak", count = daily_streak)
      )
    } else if daily_streak > 0 {
      format!(
        "{} · {}",
        daily_level.label(),
        t!("daily.streak", count = daily_streak)
      )
    } else {
      daily_level.label()
    };
    let daily_card = div()
      .opacity(footer_opacity)
      .id("mobile-daily")
      .w_full()
      .min_h(px(58.0))
      .px(px(14.0))
      .py(px(10.0))
      .rounded(px(14.0))
      .border_1()
      .border_color(rgba(border_strong(daily_accent)))
      .bg(rgba(accent_soft(daily_accent)))
      .hover(|s| s.border_color(rgb(daily_accent)))
      .flex()
      .items_center()
      .justify_between()
      .gap(px(12.0))
      .child(
        div()
          .flex()
          .flex_col()
          .gap(px(2.0))
          .child(
            div()
              .font_weight(FontWeight::BOLD)
              .text_size(px(16.0))
              .text_color(rgb(palette.foreground))
              .child(t!("daily.title").to_string()),
          )
          .child(
            div()
              .text_size(px(13.0))
              .text_color(rgb(palette.muted))
              .child(daily_meta),
          ),
      )
      .children(mission_icon(MissionIcon::ChevronRight, 18.0, palette))
      .on_click(cx.listener(|this, _, _, cx| {
        if matches!(this.app.screen, Screen::Splash) {
          this.finish_transition(cx);
        }
        this.start_daily(cx);
      }));

    let content = div()
      .w_full()
      .flex()
      .flex_col()
      .gap(px(12.0))
      .child(brand)
      .child(daily_card)
      .child(cards);
    let content = content.child(
      div()
        .opacity(footer_opacity)
        .flex_none()
        .debug_selector(|| "home-footer".into())
        .grid()
        .grid_cols(2)
        .gap(px(12.0))
        .child(
          footer_button(
            "mobile-custom",
            t!("custom.title").to_string(),
            mission_icon(MissionIcon::Sliders, 24.0, palette),
          )
          .on_click(cx.listener(|this, _, window, cx| {
            if matches!(this.app.screen, Screen::Splash) {
              this.finish_transition(cx);
            }
            if let Some(target) = this.app.custom_setup_target() {
              if let Screen::CustomSetup(config) = target {
                this.movement_picker = Self::movement_picker(config, window, cx);
                this.time_slider =
                  Self::time_slider(config.time_limit.map_or(0, |limit| limit.as_secs()), cx);
              }
              this.begin_transition(target, cx);
            }
          })),
        )
        .child(
          footer_button(
            "mobile-stats",
            t!("achievements.title").to_string(),
            mission_icon(MissionIcon::Trophy, 24.0, palette),
          )
          .on_click(cx.listener(|this, _, _, cx| {
            if matches!(this.app.screen, Screen::Splash) {
              this.finish_transition(cx);
            }
            this.begin_transition(Screen::Stats, cx);
          })),
        )
        .child(
          footer_button(
            "mobile-profile",
            t!("profile.title").to_string(),
            mission_icon(MissionIcon::Patrol, 24.0, palette),
          )
          .debug_selector(|| "home-profile".into())
          .on_click(cx.listener(|this, _, window, cx| {
            if matches!(this.app.screen, Screen::Splash) {
              this.finish_transition(cx);
            }
            this.open_profile(window, cx);
          })),
        )
        .child(
          footer_button(
            "mobile-leaderboard",
            t!("leaderboard.title").to_string(),
            mission_icon(MissionIcon::Stats, 24.0, palette),
          )
          .debug_selector(|| "home-leaderboard".into())
          .on_click(cx.listener(|this, _, _, cx| {
            if matches!(this.app.screen, Screen::Splash) {
              this.finish_transition(cx);
            }
            this.open_leaderboard(cx);
          })),
        ),
    );

    let content = content.flex_none();
    let content = if wide {
      content.max_w(px(mission_assets::WIDE_CONTENT_WIDTH))
    } else {
      content
        .max_w(px(398.0))
        .min_h(px(mission_assets::MENU_MIN_HEIGHT))
    };
    let scroll = div()
      .id("menu-scroll")
      .debug_selector(|| "home-scroll".into())
      .relative()
      .size_full()
      .min_h_0()
      .track_scroll(&self.menu_scroll)
      .overflow_y_scroll()
      .flex()
      .flex_col()
      .items_center()
      .px(px(12.0))
      .pt(px(mission_assets::MENU_TOP))
      .pb(px(16.0))
      .child(content);
    let content = div()
      .flex_1()
      .min_h_0()
      .w_full()
      .flex()
      .flex_col()
      .child(
        div()
          .relative()
          .flex_1()
          .min_h_0()
          .w_full()
          .child(scroll)
          .child(Scrollbar::vertical(&self.menu_scroll).mode(ScrollbarMode::Always)),
      )
      .child(
        div()
          .debug_selector(|| "home-links-footer".into())
          .opacity(footer_opacity)
          .flex_none()
          .w_full()
          .flex()
          .justify_center()
          .px(px(12.0))
          .pb(px(8.0))
          .child(
            div()
              .w_full()
              .max_w(px(if wide {
                mission_assets::WIDE_CONTENT_WIDTH
              } else {
                398.0
              }))
              .child(skyshield_components::corner_links::home_links(
                palette,
                cx.listener(|this, _, window, cx| this.open_feedback(window, cx)),
              )),
          ),
      );
    let fade_duration = self.content_fade_duration();
    match fade {
      ScreenFade::None => content.into_any_element(),
      ScreenFade::Out => content
        .with_animation(
          "menu-content-out",
          content_out_anim_for(fade_duration),
          |el, d| el.opacity(1.0 - d),
        )
        .into_any_element(),
      ScreenFade::In => content
        .with_animation(
          "menu-content-in",
          content_in_anim_for(fade_duration),
          |el, d| el.opacity(d),
        )
        .into_any_element(),
    }
  }
}
