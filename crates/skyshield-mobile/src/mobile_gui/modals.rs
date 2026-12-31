use super::*;
use skyshield_components::controls::button::{ActionButtonStyle, action_button};
use skyshield_components::gui_theme::on_fill_color;

impl MobileSkyShield {
  pub(super) fn render_win_modal(
    &self,
    palette: GuiPalette,
    mission: &skyshield_core::game::mission::MissionState,
    _progress: Option<f32>,
    cx: &mut Context<Self>,
  ) -> gpui::AnyElement {
    self.render_result_modal(palette, mission, true, cx)
  }

  pub(super) fn render_loss_modal(
    &self,
    palette: GuiPalette,
    mission: &skyshield_core::game::mission::MissionState,
    _progress: Option<f32>,
    cx: &mut Context<Self>,
  ) -> gpui::AnyElement {
    self.render_result_modal(palette, mission, false, cx)
  }

  fn render_result_modal(
    &self,
    palette: GuiPalette,
    mission: &skyshield_core::game::mission::MissionState,
    won: bool,
    cx: &mut Context<Self>,
  ) -> gpui::AnyElement {
    let status = if won { palette.win } else { palette.hot };
    let border = rgba(border_strong(palette.accent));
    let button_fill = status;
    let (overlay, retry_id, menu_id) = if won {
      ("win-modal-overlay", "replay", "win-menu")
    } else {
      ("loss-modal-overlay", "loss-replay", "loss-menu")
    };
    let button = |id, label: String| {
      action_button(
        id,
        label,
        ActionButtonStyle::modal(palette).full_width(true),
      )
    };
    let is_daily = mission.is_daily();
    let copied = self.report_copied();
    let elapsed = mission.elapsed(Instant::now());
    let report = mission.share_report(elapsed);
    let level_label = if mission.config().assault {
      t!("level.assault").to_string()
    } else {
      mission
        .config()
        .level
        .map_or_else(|| t!("custom.title").to_string(), Level::label)
    };
    let share_title = t!("share.header", level = level_label).to_string();
    let share_status_label = if won {
      t!("win.badge").to_string()
    } else {
      t!("loss.badge").to_string()
    };
    let share_attempts_label = t!("play.guesses").to_string();
    let share_time_label = t!("play.hint_time").to_string();
    let share_code_label = t!("code.label").to_string();
    let share_code = mission.code();
    let share_caption = format!(
      "{} · {}",
      t!("menu.brand"),
      t!("share.code_line", code = share_code)
    );
    let share_hits = mission.hits();
    let share_total = mission.config().target_count;
    let share_attempts = mission.attempts_spent();
    let share_elapsed_secs = elapsed.as_secs();
    let share_targets: Vec<skyshield_components::screens::share_card::ShareTarget> = mission
      .damage_ids()
      .zip(mission.target_models())
      .map(
        |(damage, model)| skyshield_components::screens::share_card::ShareTarget { damage, model },
      )
      .collect();
    let share =
      skyshield_components::screens::result::share_button("m-share-report-btn", palette, copied)
        .on_click(cx.listener(move |this, _, _, cx| {
          let card_data = skyshield_components::screens::share_card::ShareCardData {
            title: &share_title,
            status_label: &share_status_label,
            attempts_label: &share_attempts_label,
            time_label: &share_time_label,
            code_label: &share_code_label,
            code: &share_code,
            won,
            hits: share_hits,
            total: share_total,
            attempts: share_attempts,
            elapsed_secs: share_elapsed_secs,
            targets: &share_targets,
          };
          let shared = if let Ok(png_bytes) =
            skyshield_components::screens::share_card::render_share_card_png(&card_data, palette)
          {
            crate::share::share_image(&png_bytes, &share_caption)
          } else {
            false
          };
          if !shared {
            this.copy_share_text(report.clone(), cx);
          }
        }))
        .into_any_element();
    let actions = div()
      .w_full()
      .flex()
      .flex_col()
      .gap(px(8.0))
      .when(!is_daily, |el| {
        el.child(
          button(retry_id, t!("common.play_again").to_string())
            .bg(if won {
              rgb(button_fill)
            } else {
              rgba(accent_soft(button_fill))
            })
            .border_color(rgb(button_fill))
            .text_color(rgb(if won {
              on_fill_color(button_fill)
            } else {
              button_fill
            }))
            .on_click(cx.listener(|this, _, _, cx| this.replay(cx))),
        )
      })
      .child(
        button(menu_id, t!("common.change_difficulty").to_string())
          .border_color(border)
          .text_color(rgb(palette.foreground))
          .hover(|s| s.border_color(rgb(palette.accent)))
          .on_click(cx.listener(|this, _, _, cx| this.show_menu(cx))),
      )
      .into_any_element();
    skyshield_components::screens::result::result_modal(
      palette,
      mission,
      won,
      overlay,
      12.0,
      skyshield_components::screens::result::ResultSlots {
        clock: None,
        share,
        actions,
      },
    )
  }

  pub(super) fn render_daily_done_modal(
    &self,
    palette: GuiPalette,
    cx: &mut Context<Self>,
  ) -> gpui::AnyElement {
    let record = self.app.daily_record_today().cloned();
    let streak = self.app.daily_streak_today();
    let report = record.as_ref().and_then(|r| r.report.clone());
    let code = record.as_ref().and_then(|r| r.mission_code.clone());
    let copied = self.report_copied();
    let summary = record.as_ref().map_or_else(
      || t!("daily.attempt_used").to_string(),
      |r| {
        format!(
          "{} · {}",
          t!("mission.targets_hit", hits = r.hits, total = r.targets),
          t!("daily.streak", count = streak),
        )
      },
    );
    skyshield_components::controls::confirmation::confirmation_modal(
      "m-daily-done-overlay",
      palette,
      t!("daily.completed").to_string(),
      div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(
          div()
            .text_sm()
            .text_color(rgb(palette.muted))
            .text_center()
            .child(summary),
        )
        .when_some(code, |el, code| {
          let share = if let Some(report) = report.clone() {
            skyshield_components::screens::result::share_button(
              "m-daily-share-btn",
              palette,
              copied,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
              this.copy_share_text(report.clone(), cx);
            }))
            .into_any_element()
          } else {
            div().into_any_element()
          };
          el.child(skyshield_components::screens::result::mission_code_card(
            palette, code, share,
          ))
        })
        .child(
          action_button(
            "m-daily-close-btn",
            t!("common.back").to_string(),
            ActionButtonStyle::modal(palette).full_width(true),
          )
          .on_click(cx.listener(|this, _, _, cx| {
            this.daily_done_modal = false;
            cx.notify();
          })),
        )
        .into_any_element(),
    )
    .into_any_element()
  }

  pub(super) fn render_tutorial_offer_modal(
    &self,
    palette: GuiPalette,
    cx: &mut Context<Self>,
  ) -> gpui::AnyElement {
    let start = action_button(
      "tutorial-start-btn",
      t!("tutorial.start").to_string(),
      ActionButtonStyle::modal(palette)
        .full_width(true)
        .border(false)
        .bg(palette.accent)
        .text_color(on_fill_color(palette.accent)),
    )
    .on_click(cx.listener(|this, _, _, cx| this.accept_tutorial(cx)));
    let skip = action_button(
      "tutorial-skip-btn",
      t!("tutorial.skip").to_string(),
      ActionButtonStyle::modal(palette)
        .full_width(true)
        .hover_border(palette.accent),
    )
    .on_click(cx.listener(|this, _, _, cx| this.skip_tutorial(cx)));
    skyshield_components::tutorial::offer_modal(
      palette,
      start.into_any_element(),
      skip.into_any_element(),
    )
  }

  pub(super) fn render_tutorial_completion_modal(
    &self,
    palette: GuiPalette,
    cx: &mut Context<Self>,
  ) -> gpui::AnyElement {
    let action = action_button(
      "tutorial-home-btn",
      t!("tutorial.return_home").to_string(),
      ActionButtonStyle::modal(palette)
        .full_width(true)
        .border(false)
        .bg(palette.accent)
        .text_color(on_fill_color(palette.accent)),
    )
    .on_click(cx.listener(|this, _, _, cx| this.finish_tutorial(cx)));
    skyshield_components::tutorial::completion_modal(palette, action.into_any_element())
  }

  pub(super) fn render_tutorial_overlay(
    &self,
    palette: GuiPalette,
    step: TutorialStep,
    viewport: (f32, f32),
    safe_top: f32,
    safe_bottom: f32,
    cx: &mut Context<Self>,
  ) -> gpui::AnyElement {
    if self.back_bounds.borrow().is_none() {
      return div().into_any_element();
    }
    let action = (!step.is_practical()).then(|| {
      action_button(
        "tutorial-next-btn",
        if step == TutorialStep::SecondTarget {
          t!("tutorial.continue").to_string()
        } else {
          t!("tutorial.next").to_string()
        },
        ActionButtonStyle::modal(palette)
          .full_width(true)
          .border(false)
          .bg(palette.accent)
          .text_color(on_fill_color(palette.accent)),
      )
      .on_click(cx.listener(|this, _, _, cx| {
        this.app.tutorial_next(Instant::now());
        cx.notify();
      }))
      .into_any_element()
    });
    skyshield_components::tutorial::spotlight_overlay(
      palette,
      step,
      skyshield_components::tutorial::SafeViewport {
        width: viewport.0,
        height: viewport.1,
        safe_top,
        safe_bottom,
      },
      self.tutorial_target_bounds(),
      *self.back_bounds.borrow(),
      action,
    )
  }

  pub(super) fn tutorial_target_bounds(&self) -> Option<Bounds<Pixels>> {
    match self.app.tutorial_step()? {
      TutorialStep::Objective
      | TutorialStep::Completed
      | TutorialStep::SecondTarget
      | TutorialStep::Independent => None,
      TutorialStep::Help => *self.hint_bounds.borrow(),
      TutorialStep::Radar => *self.radar_bounds.borrow(),
      TutorialStep::Attempts => *self.attempt_bounds.borrow(),
      TutorialStep::Countdown => *self.countdown_bounds.borrow(),
      TutorialStep::Range => *self.numberline_bounds.borrow(),
      TutorialStep::Options => *self.candidates_bounds.borrow(),
      TutorialStep::Destroy => {
        let secret = self.app.mission()?.round().secret;
        let index = self
          .candidate_numbers
          .borrow()
          .iter()
          .position(|number| *number == secret)?;
        self.candidate_bounds.borrow().get(index).copied()
      }
    }
  }

  pub(super) fn render_stats_reset_modal(
    &self,
    palette: GuiPalette,
    cx: &mut Context<Self>,
  ) -> gpui::AnyElement {
    let button = |id, label: String| action_button(id, label, ActionButtonStyle::compact(palette));

    skyshield_components::controls::confirmation::confirmation_modal(
      "stats-reset-overlay",
      palette,
      t!("stats.reset_title").to_string(),
      div()
        .flex()
        .flex_wrap()
        .justify_end()
        .gap(px(8.0))
        .child(
          button("stats-reset-cancel", t!("common.cancel").to_string()).on_click(cx.listener(
            |this, _, _, cx| {
              this.confirm_stats_reset = false;
              cx.notify();
            },
          )),
        )
        .child(
          button("stats-reset-confirm", t!("stats.reset_confirm").to_string())
            .border_color(rgb(palette.hot))
            .text_color(rgb(palette.hot))
            .on_click(cx.listener(|this, _, _, cx| {
              this.app.reset_stats();
              this.confirm_stats_reset = false;
              cx.notify();
            })),
        )
        .into_any_element(),
    )
    .into_any_element()
  }

  pub(super) fn render_exit_mission_modal(
    &self,
    palette: GuiPalette,
    cx: &mut Context<Self>,
  ) -> gpui::AnyElement {
    let button = |id, label: String| action_button(id, label, ActionButtonStyle::compact(palette));

    skyshield_components::controls::confirmation::confirmation_modal(
      "exit-mission-overlay",
      palette,
      t!("quit.title").to_string(),
      div()
        .flex()
        .flex_wrap()
        .justify_end()
        .gap(px(8.0))
        .child(
          button("exit-mission-cancel", t!("common.cancel").to_string()).on_click(cx.listener(
            |this, _, _, cx| {
              this.confirm_exit_mission = false;
              this.app.resume_gameplay(std::time::Instant::now());
              cx.notify();
            },
          )),
        )
        .child(
          button("exit-mission-confirm", t!("common.quit").to_string())
            .border_color(rgb(palette.hot))
            .text_color(rgb(palette.hot))
            .on_click(cx.listener(|this, _, _, cx| {
              this.confirm_exit_mission = false;
              this.show_menu(cx);
            })),
        )
        .into_any_element(),
    )
    .into_any_element()
  }
}

#[cfg(all(test, feature = "test-support"))]
use skyshield_components::screens::result::result_rating;

#[cfg(all(test, feature = "test-support"))]
#[gpui::test]
fn large_ratings_wrap_and_scroll_on_narrow_screens(cx: &mut gpui::TestAppContext) {
  use gpui::{ScrollHandle, VisualTestContext, size};
  use skyshield_core::game::mission::{MissionLimits, MissionState};

  struct RatingView(MissionState, ScrollHandle);

  impl Render for RatingView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
      result_rating(&self.0).track_scroll(&self.1)
    }
  }

  for (target_count, scrolls) in [(5, false), (48, true)] {
    let config = MissionConfig {
      target_count,
      ..MissionConfig::preset(Level::Extreme)
    };
    let mission = MissionState::new(config, MissionLimits::bundled()).unwrap();
    let scroll = ScrollHandle::new();
    let window = cx.open_window(size(px(248.), px(200.)), |_, _| {
      RatingView(mission, scroll.clone())
    });
    VisualTestContext::from_window(*window, cx).update(|window, cx| {
      let _ = window.draw(cx);
    });
    assert_eq!(scroll.max_offset().x, px(0.));
    assert_eq!(scroll.max_offset().y > px(0.), scrolls);
  }
}
