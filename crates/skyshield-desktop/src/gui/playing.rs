use gpui_kit::component::scroll::{Scrollbar, ScrollbarMode};

use super::*;
use gpui_kit::component::{Disableable, button::Button};
use skyshield_components::controls::button::{BackButtonVariant, back_button};
use skyshield_components::controls::guess_button::{GuessButtonStyle, guess_button};
use skyshield_core::game::mission::Hint;

impl SkyShieldApp {
  pub(super) fn render_playing(
    &self,
    (width, height): (f32, f32),
    palette: GuiPalette,
    cx: &mut Context<Self>,
    fade: ScreenFade,
  ) -> AnyElement {
    let Some(mission) = self.app.mission() else {
      return div().into_any_element();
    };
    if self.app.hint_menu_open() {
      return self.render_hint_menu(palette, cx);
    }
    let hint_visible =
      mission.is_tutorial() || !matches!(mission.config().level, Some(Level::Easy));
    let hint_enabled = mission.hint().is_none() && self.app.accepts_guesses();
    if !hint_visible {
      *self.hint_bounds.borrow_mut() = None;
    }
    let hint_bounds = self.hint_bounds.clone();
    let hint_button = Button::new("hint-open")
      .outline()
      .size(px(44.0))
      .flex_none()
      .p(px(0.0))
      .rounded(px(12.0))
      .bg(rgb(palette.background))
      .border_color(rgba(border_strong(palette.muted)))
      .text_color(rgb(if hint_enabled {
        palette.foreground
      } else {
        palette.muted
      }))
      .accessibility_label(t!("play.hint_button").to_string())
      .tooltip(t!("play.hint_button").to_string())
      .track_focus(&self.hint_trigger_focus)
      .disabled(!hint_enabled)
      .icon(gpui_kit::assets::IconName::Zap)
      .on_click(cx.listener(|this, _, window, cx| {
        if this.app.open_hint_menu(Instant::now()) {
          window.focus(&this.hint_menu_focus, cx);
          cx.notify();
        }
      }))
      .into_any_element();
    let hint_button = div()
      .absolute()
      .top_0()
      .right_0()
      .size(px(44.0))
      .child(hint_button)
      .on_children_prepainted(move |children, _, _| {
        *hint_bounds.borrow_mut() = children.first().copied();
      })
      .into_any_element();
    let state = mission.round();
    let progress = if cx.reduce_motion() || self.app.settings.reduced_motion {
      None
    } else {
      self.app.guess_effect_progress(state)
    };
    let mode_pill = skyshield_components::screens::gameplay::header(
      palette,
      mission,
      back_button(
        "game-back",
        t!("common.back").to_string(),
        palette,
        BackButtonVariant::Icon,
        cx,
      )
      .on_click(cx.listener(|this, _, window, cx| this.show_menu(window, cx))),
    );

    let fx = (!(cx.reduce_motion() || self.app.settings.reduced_motion))
      .then(|| self.app.hit_progress())
      .flatten();
    let movement_time = if cx.reduce_motion() || self.app.settings.reduced_motion {
      None
    } else {
      Some(mission.elapsed(Instant::now()).as_secs_f32())
    };
    let wide = mission_assets::wide_layout(width, height);
    let radar_size = self.playing_radar_slot((width, height)).2;
    let countdown_bounds = self.countdown_bounds.clone();
    let attempts = self.track_bounds(
      mission_assets::attempt_meter(mission, palette, move |bounds| {
        *countdown_bounds.borrow_mut() = bounds;
      }),
      self.attempt_bounds.clone(),
    );
    let numberline_card = self.track_bounds(
      self.render_numberline(palette, state, progress),
      self.numberline_bounds.clone(),
    );
    let candidates_panel = self.track_bounds(
      self.render_candidates_panel(palette, state, cx),
      self.candidates_bounds.clone(),
    );

    let radar = div().w_full().flex().justify_center().child(
      self.track_bounds(
        div()
          .relative()
          .size(px(radar_size))
          .child(mission_assets::radar(
            mission,
            radar_size,
            palette,
            movement_time,
            fx,
            progress,
          ))
          .children(hint_visible.then_some(hint_button))
          .into_any_element(),
        self.radar_bounds.clone(),
      ),
    );
    let content = if wide {
      div()
        .w_full()
        .max_w(px(mission_assets::WIDE_CONTENT_WIDTH))
        .flex()
        .gap(px(mission_assets::WIDE_GAP))
        .child(
          div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(CONTENT_GAP))
            .child(mode_pill)
            .child(radar)
            .child(attempts),
        )
        .child(
          div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(CONTENT_GAP))
            .child(numberline_card)
            .child(candidates_panel),
        )
    } else {
      div()
        .w_full()
        .max_w(px(398.0))
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(CONTENT_GAP))
        .child(mode_pill)
        .child(radar)
        .child(attempts)
        .child(numberline_card)
        .child(candidates_panel)
    };
    let scroll = div()
      .id("playing-scroll")
      .relative()
      .size_full()
      .min_h_0()
      .track_scroll(&self.playing_scroll)
      .overflow_y_scroll()
      .flex()
      .flex_col()
      .items_center()
      .px(px(if wide {
        12.0
      } else {
        mission_assets::page_padding(width)
      }))
      .pt(px(PLAY_TOP_PAD))
      .pb(px(28.0))
      .child(content);

    let mut page = div()
      .relative()
      .flex_1()
      .min_h_0()
      .w_full()
      .child(scroll)
      .child(Scrollbar::vertical(&self.playing_scroll).mode(ScrollbarMode::Always));

    if fade == ScreenFade::None {
      let result_progress = (!(cx.reduce_motion() || self.app.settings.reduced_motion))
        .then(|| self.app.result_progress())
        .flatten();
      if !mission.is_tutorial() || self.app.tutorial_step().is_none() {
        match mission.phase() {
          Phase::Finished(Outcome::Won) => {
            page = page.child(self.render_win_modal(palette, mission, result_progress, cx));
          }
          Phase::Finished(Outcome::AttemptsExhausted | Outcome::TimeExpired) => {
            page = page.child(self.render_loss_modal(palette, mission, result_progress, cx));
          }
          _ => {}
        }
      }
    }

    let fade_duration = self.content_fade_duration();
    match fade {
      ScreenFade::None => page.into_any_element(),
      ScreenFade::Out => page
        .with_animation("play-out", content_out_anim_for(fade_duration), |el, d| {
          el.opacity(1.0 - d)
        })
        .into_any_element(),
      ScreenFade::In => page
        .with_animation("play-in", content_in_anim_for(fade_duration), |el, d| {
          el.opacity(d)
        })
        .into_any_element(),
    }
  }

  fn render_hint_menu(&self, palette: GuiPalette, cx: &mut Context<Self>) -> AnyElement {
    let Some(mission) = self.app.mission() else {
      return div().into_any_element();
    };
    let first_available = [Hint::Scan, Hint::Time, Hint::Shots]
      .into_iter()
      .find(|hint| mission.hint_available(*hint));
    let mut content = div()
      .w_full()
      .max_w(px(398.0))
      .flex()
      .flex_col()
      .gap(px(12.0))
      .child(
        div()
          .text_size(px(23.0))
          .child(t!("play.hint_title").to_string()),
      )
      .child(t!("play.hint_description").to_string());
    for (hint, id, icon, label, effect, reason) in [
      (
        Hint::Scan,
        "hint-scan",
        gpui_kit::assets::IconName::Scan,
        t!("play.hint_scan").to_string(),
        t!("play.hint_scan_effect").to_string(),
        t!("play.hint_scan_unavailable").to_string(),
      ),
      (
        Hint::Time,
        "hint-time",
        gpui_kit::assets::IconName::Clock,
        t!("play.hint_time").to_string(),
        String::new(),
        t!("play.hint_time_unavailable").to_string(),
      ),
      (
        Hint::Shots,
        "hint-shots",
        gpui_kit::assets::IconName::Crosshair,
        t!("play.hint_shots").to_string(),
        String::new(),
        t!("play.hint_shots_unavailable").to_string(),
      ),
    ] {
      if mission.is_tutorial() && hint != Hint::Scan {
        continue;
      }
      let enabled = mission.hint_available(hint);
      let button = Button::new(id)
        .icon(icon)
        .label(label.clone())
        .accessibility_label(if enabled {
          label.clone()
        } else {
          format!("{label}. {reason}")
        })
        .disabled(!enabled)
        .on_click(cx.listener(move |this, _, window, cx| {
          this.app.choose_hint(hint, Instant::now());
          window.focus(&this.focus_handle, cx);
          cx.notify();
        }));
      content = content.child(if first_available == Some(hint) {
        button.track_focus(&self.hint_menu_focus)
      } else {
        button
      });
      if !effect.is_empty() {
        content = content.child(div().text_color(rgb(palette.muted)).child(effect));
      }
      if !enabled {
        content = content.child(div().text_color(rgb(palette.muted)).child(reason));
      }
    }
    let cancel = Button::new("hint-cancel")
      .label(t!("common.cancel").to_string())
      .on_click(cx.listener(|this, _, window, cx| {
        this.app.close_hint_menu(Instant::now());
        window.focus(&this.hint_trigger_focus, cx);
        cx.notify();
      }));
    content = content.child(if first_available.is_some() {
      cancel
    } else {
      cancel.track_focus(&self.hint_menu_focus)
    });
    div()
      .id("hint-menu-scroll")
      .size_full()
      .min_h_0()
      .overflow_y_scroll()
      .bg(rgb(palette.background))
      .p(px(16.0))
      .flex()
      .justify_center()
      .child(content.flex_none())
      .into_any_element()
  }

  pub(super) fn playing_radar_slot(&self, (width, height): (f32, f32)) -> (f32, f32, f32) {
    let wide = mission_assets::wide_layout(width, height);
    let size = if wide {
      (((width - 24.0).min(mission_assets::WIDE_CONTENT_WIDTH) - mission_assets::WIDE_GAP) * 0.5)
        .min(340.0)
        .min((height - 150.0).max(1.0))
    } else {
      mission_assets::radar_size(width).min(398.0)
    };
    let cy = PLAY_TOP_PAD + mission_assets::PLAY_MODE_ROW_HEIGHT + CONTENT_GAP + size * 0.5;
    let cx = if wide {
      mission_assets::wide_column_center(width)
    } else {
      width * 0.5
    };
    (cx, cy, size)
  }

  fn render_numberline(
    &self,
    palette: GuiPalette,
    state: &GameState,
    progress: Option<f32>,
  ) -> gpui::AnyElement {
    skyshield_components::screens::gameplay::numberline(
      &self.app,
      palette,
      state,
      progress,
      self.flight.as_ref().map(|flight| flight.number),
      8.0,
      skyshield_components::screens::gameplay::HistorySlots {
        numbers: self.chip_numbers.clone(),
        bounds: self.chip_bounds.clone(),
      },
    )
  }

  pub(super) fn render_candidates_panel(
    &self,
    palette: GuiPalette,
    state: &GameState,
    cx: &mut Context<Self>,
  ) -> AnyElement {
    let buttons = state.current_buttons();
    let won = state.won();
    let lost = matches!(
      self.app.outcome(),
      Some(Outcome::AttemptsExhausted | Outcome::TimeExpired)
    );
    *self.candidate_numbers.borrow_mut() = buttons.to_vec();
    let mut grid = div().w_full().grid().grid_cols(5).gap(px(8.0));
    for (index, &number) in buttons.iter().enumerate() {
      let is_winner = won && number == state.secret;
      let is_revealed = lost && number == state.secret;
      let disabled = !self.app.accepts_number(number);
      let btn = guess_button(
        ("cand", usize::from(number)),
        number,
        GuessButtonStyle::new(palette, 52.0)
          .winner(is_winner)
          .revealed(is_revealed)
          .selected(!disabled && self.candidate_selected == Some(index))
          .disabled(disabled),
      );

      let btn = if is_winner || is_revealed || disabled {
        btn
      } else {
        btn.on_click(cx.listener(move |this, _, window, cx| {
          window.focus(&this.focus_handle, cx);
          let from = {
            let numbers = this.candidate_numbers.borrow();
            numbers
              .iter()
              .position(|n| *n == number)
              .and_then(|index| this.candidate_bounds.borrow().get(index).copied())
          };
          let repeated = this
            .app
            .mission()
            .is_some_and(|mission| mission.round().guesses.contains(&number));
          let accepted = this.guess(number, window, cx);
          if let Some(from) = from
            && accepted
            && !repeated
            && this.app.accepts_guesses()
            && !(cx.reduce_motion() || this.app.settings.reduced_motion)
          {
            this.flight = Some(GuessFlight {
              number,
              from,
              to: None,
              started: Some(Instant::now()),
            });
            cx.notify();
          }
        }))
      };
      grid = grid.child(btn);
    }

    let candidate_bounds = self.candidate_bounds.clone();
    let grid = grid.on_children_prepainted(move |children, _, _| {
      *candidate_bounds.borrow_mut() = children;
    });

    grid.into_any_element()
  }

  pub(super) fn track_bounds(
    &self,
    element: AnyElement,
    slot: Rc<RefCell<Option<Bounds<Pixels>>>>,
  ) -> AnyElement {
    div()
      .w_full()
      .relative()
      .flex()
      .justify_center()
      .child(element)
      .on_children_prepainted(move |children, _, _| {
        *slot.borrow_mut() = children.first().copied();
      })
      .into_any_element()
  }

  pub(super) fn render_guess_flight(
    &self,
    palette: GuiPalette,
    flight: &GuessFlight,
    to: &Bounds<Pixels>,
  ) -> gpui::AnyElement {
    skyshield_components::screens::gameplay::guess_flight(
      palette,
      flight.number,
      flight.from,
      *to,
      FLIGHT_DURATION,
    )
  }
}
