use super::*;

impl SkyShieldApp {
  pub(super) fn render_title_bar(&self, palette: GuiPalette, cx: &mut Context<Self>) -> AnyElement {
    let mut actions = div()
      .flex()
      .items_center()
      .gap(px(6.0))
      .pr(px(10.0))
      .flex_shrink_0();
    let title_pill = |id: &'static str| {
      div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .h(px(24.0))
        .px(px(10.0))
        .rounded_full()
        .border_1()
        .border_color(rgba(border_strong(palette.accent)))
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .whitespace_nowrap()
        .text_color(rgb(palette.foreground))
        .cursor_pointer()
        .hover(|s| s.bg(rgba(accent_soft(palette.accent))))
    };

    if self.feedback.is_none()
      && !self.app.hint_menu_open()
      && !matches!(self.app.screen, Screen::Splash | Screen::Playing)
    {
      let has_profile = self.app.profile.is_some();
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
      actions = actions.child(
        title_pill("profile-btn")
          .debug_selector(|| "profile-btn".into())
          .relative()
          .border_color(rgba(border_color))
          .aria_label(t!("profile.title").to_string())
          .child(
            gpui::svg()
              .data(skyshield_components::controls::button::PROFILE_ICON)
              .size(px(15.0))
              .flex_shrink_0()
              .text_color(rgb(icon_color)),
          )
          .children(has_profile.then(|| {
            div()
              .debug_selector(|| "profile-dot".into())
              .absolute()
              .top(px(3.0))
              .right(px(4.0))
              .size(px(6.0))
              .rounded_full()
              .bg(rgb(palette.win))
          }))
          .on_click(cx.listener(|this, _, window, cx| this.open_profile(window, cx))),
      );
    }

    #[cfg(target_os = "macos")]
    {
      div()
        .id("title-bar")
        .flex()
        .items_center()
        .justify_between()
        .h(px(34.0))
        .flex_shrink_0()
        .pl(px(80.0))
        .border_b_1()
        .border_color(rgba(border_subtle(palette.accent)))
        .bg(rgb(palette.surface_elevated))
        .text_color(rgb(palette.foreground))
        .child(
          div()
            .font_family("Neboshchyt Pixel")
            .text_sm()
            .whitespace_nowrap()
            .child(skyshield_locales::app_name()),
        )
        .child(actions)
        .into_any_element()
    }

    #[cfg(not(target_os = "macos"))]
    TitleBar::new()
      .bg(rgb(palette.surface_elevated))
      .border_color(rgba(border_subtle(palette.accent)))
      .text_color(rgb(palette.foreground))
      .child(
        div().flex().items_center().child(
          div()
            .font_family("Neboshchyt Pixel")
            .text_sm()
            .whitespace_nowrap()
            .child(skyshield_locales::app_name()),
        ),
      )
      .child(actions)
      .into_any_element()
  }

  pub(super) fn render_screen(
    &self,
    screen: &Screen,
    available: (f32, f32),
    palette: GuiPalette,
    fade: ScreenFade,
    cx: &mut Context<Self>,
  ) -> AnyElement {
    let reduced_motion = cx.reduce_motion() || self.app.settings.reduced_motion;
    match screen {
      Screen::Splash => mission_assets::splash(
        palette,
        self
          .splash_frame
          .filter(|_| !reduced_motion)
          .map(|frame| frame.elapsed()),
        0.0,
        self.app.transition.is_some(),
        reduced_motion,
      ),
      Screen::Menu { selected } => self.render_menu(palette, *selected, available, cx, fade),
      Screen::Playing => self.render_playing(available, palette, cx, fade),
      Screen::Stats => self.render_stats(available, palette, cx),
      Screen::Profile => self.render_profile(available, palette, cx),
      Screen::Leaderboard => self.render_leaderboard(palette, cx),
      Screen::CustomSetup(config) => self.render_custom_setup(palette, *config, cx),
      Screen::Settings => self.render_settings(available, palette, cx),
    }
  }

  pub(super) fn morph_scroll_offsets(&self) -> (f32, f32) {
    (
      f32::from(self.menu_scroll.offset().y),
      f32::from(self.playing_scroll.offset().y),
    )
  }

  pub(super) fn render_transition(
    &self,
    trans: &Transition,
    available: (f32, f32),
    palette: GuiPalette,
    cx: &mut Context<Self>,
  ) -> AnyElement {
    if trans.is_morph(&self.app.screen) {
      let to_game = matches!(trans.target, Screen::Playing);
      let (menu_offset, game_offset) = self.morph_scroll_offsets();
      let (logo_cx, logo_cy, logo_radius) = mission_assets::menu_logo_slot(available.0);
      let logo = (logo_cx, logo_cy + menu_offset, logo_radius);
      let (game_cx, game_cy, game_size) = self.playing_radar_slot(available);
      let game = (game_cx, game_cy + game_offset, game_size * 0.5);
      let (from, to) = if to_game { (logo, game) } else { (game, logo) };
      let sweep_angle = (-std::f32::consts::FRAC_PI_4 + trans.elapsed().as_secs_f32() * 1.5)
        % std::f32::consts::TAU;
      let radar = mission_assets::radar_morph(palette, from, to, to_game, sweep_angle);
      let morph_t = (trans.elapsed().as_secs_f32() / MORPH_DURATION.as_secs_f32()).clamp(0.0, 1.0);
      let lock_progress = ((morph_t - 0.5) / 0.5).clamp(0.0, 1.0);
      let lock_ring =
        mission_assets::radar_ping_ring(palette, (to.0, to.1), to.2 * 2.2, lock_progress);
      let source = self.render_screen(&self.app.screen, available, palette, ScreenFade::Out, cx);
      let destination = self.render_screen(&trans.target, available, palette, ScreenFade::In, cx);
      return div()
        .relative()
        .flex_1()
        .min_h_0()
        .w_full()
        .overflow_hidden()
        .flex()
        .flex_col()
        .child(radar)
        .child(source)
        .child(
          div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .flex_col()
            .child(destination),
        )
        .child(lock_ring)
        .into_any_element();
    }
    let splash = matches!(self.app.screen, Screen::Splash);
    let panel = trans.panel_motion(&self.app.screen);
    let layer = |screen: &Screen, incoming: bool, cx: &mut Context<Self>| {
      let own_fade =
        !splash && panel.is_none() && matches!(screen, Screen::Menu { .. } | Screen::Playing);
      let fade = if own_fade {
        if incoming {
          ScreenFade::In
        } else {
          ScreenFade::Out
        }
      } else {
        ScreenFade::None
      };
      let content = div()
        .size_full()
        .flex()
        .flex_col()
        .child(self.render_screen(screen, available, palette, fade, cx));
      if splash {
        let progress = trans.splash_flight();
        content
          .opacity(if incoming { 1.0 } else { 1.0 - progress })
          .into_any_element()
      } else if let Some((direction, progress)) = panel {
        let travel = direction * 12.0;
        let (offset, opacity) = if incoming {
          let p = skyshield_components::gui_theme::ease_out_cubic(progress);
          (travel * (1.0 - p), p)
        } else {
          let p = skyshield_components::gui_theme::ease_in_quad((progress / 0.7).clamp(0.0, 1.0));
          (-travel * p, 1.0 - p)
        };
        content
          .relative()
          .top(px(offset))
          .opacity(opacity)
          .into_any_element()
      } else if own_fade {
        content.into_any_element()
      } else if incoming {
        content
          .with_animation("trans-fade-in", content_in_anim(), |el, d| el.opacity(d))
          .into_any_element()
      } else {
        content
          .with_animation("trans-fade-out", content_out_anim(), |el, d| {
            el.opacity(1.0 - d)
          })
          .into_any_element()
      }
    };
    let overlay = if splash && !trans.is_finished(&self.app.screen) {
      let (logo_cx, logo_cy, _) = mission_assets::menu_logo_slot(available.0);
      let wave_p = ((trans.elapsed().as_secs_f32() - 0.5) / 0.45).clamp(0.0, 1.0);
      Some(mission_assets::radar_ping_ring(
        palette,
        (logo_cx, logo_cy),
        available.0.max(available.1) * 0.85,
        wave_p,
      ))
    } else if let Some((direction, progress)) = panel {
      Some(mission_assets::radar_scan_bar(
        palette, available, progress, direction,
      ))
    } else if !trans.is_finished(&self.app.screen) {
      let pulse_p =
        (trans.elapsed().as_secs_f32() / TRANSITION_DURATION.as_secs_f32()).clamp(0.0, 1.0);
      Some(mission_assets::radar_ping_ring(
        palette,
        (available.0 * 0.5, available.1 * 0.5),
        available.0.min(available.1) * 0.55,
        pulse_p,
      ))
    } else {
      None
    };
    div()
      .relative()
      .flex_1()
      .min_h_0()
      .w_full()
      .overflow_hidden()
      .child(layer(&self.app.screen, false, cx))
      .child(
        div()
          .absolute()
          .top_0()
          .left_0()
          .size_full()
          .child(layer(&trans.target, true, cx)),
      )
      .children(overlay)
      .children(
        (splash && !trans.is_finished(&self.app.screen))
          .then(|| mission_assets::flying_brand(palette, trans.splash_flight(), available)),
      )
      .into_any_element()
  }
}
