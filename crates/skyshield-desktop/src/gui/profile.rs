use super::settings::{panel_heading, panel_scroll};
use super::*;
use skyshield_components::controls::button::{
  ActionButtonStyle, BackButtonVariant, action_button, back_button,
};
use skyshield_components::leaderboard_client::{self, error_message};
use skyshield_components::screens::profile::{ProfileActions, ProfileFormState, content};
use skyshield_core::leaderboard::{LeaderboardPeriod, PlayerProfile};

impl SkyShieldApp {
  pub(super) fn show_toast(
    &mut self,
    message: String,
    tone: skyshield_components::toast::ToastTone,
    cx: &mut Context<Self>,
  ) {
    let now = Instant::now();
    self.toasts.push_message(message, tone, now);
    cx.notify();
  }

  pub(super) fn open_profile(&mut self, window: &mut Window, cx: &mut Context<Self>) {
    if matches!(
      self.app.screen,
      Screen::Profile | Screen::Playing | Screen::Splash
    ) || self.app.hint_menu_open()
      || matches!(self.app.tutorial_step(), Some(step) if step != TutorialStep::Completed)
    {
      return;
    }
    if self.profile_form.is_none() {
      self.profile_form = Some(ProfileFormState::new(window, cx));
    }
    if let (Some(form), Some(profile)) = (&self.profile_form, &self.app.profile) {
      let current = profile.callsign.clone();
      form
        .callsign_input
        .update(cx, |input, cx| input.set_value(current, window, cx));
    }
    if self.leaderboard.data.is_none() {
      self.refresh_leaderboard(LeaderboardPeriod::All, cx);
    }
    self.begin_transition(Screen::Profile, window, cx);
  }

  pub(super) fn render_profile(
    &self,
    available: (f32, f32),
    palette: GuiPalette,
    cx: &mut Context<Self>,
  ) -> gpui::AnyElement {
    let Some(form) = &self.profile_form else {
      return div().into_any_element();
    };
    let back = back_button(
      "profile-back",
      t!("common.back").to_string(),
      palette,
      BackButtonVariant::Icon,
      cx,
    )
    .cursor_pointer()
    .on_click(cx.listener(|this, _, window, cx| this.show_menu(window, cx)));

    let has_profile = self.app.profile.is_some();
    let primary_label = if has_profile {
      t!("profile.save_callsign")
    } else {
      t!("profile.create")
    }
    .to_string();

    let primary_action = action_button(
      "profile-primary",
      primary_label,
      ActionButtonStyle::menu(palette),
    )
    .on_click(cx.listener(|this, _, window, cx| {
      if this.app.profile.is_some() {
        this.submit_rename(window, cx);
      } else {
        this.submit_register(window, cx);
      }
    }))
    .into_any_element();

    let generate_callsign = action_button(
      "profile-generate",
      t!("profile.generate").to_string(),
      ActionButtonStyle::menu(palette),
    )
    .on_click(cx.listener(|this, _, window, cx| {
      if let Some(form) = &this.profile_form {
        let generated = skyshield_core::leaderboard::generate_callsign();
        form
          .callsign_input
          .update(cx, |input, cx| input.set_value(generated, window, cx));
      }
      cx.notify();
    }))
    .into_any_element();

    let copy_code = self.app.profile.as_ref().map(|profile| {
      let code = profile.player_code.clone();
      skyshield_components::screens::profile::code_chip(
        "profile-copy-code",
        profile.player_code.clone(),
        palette,
      )
      .tooltip(|window, cx| {
        gpui_kit::component::tooltip::Tooltip::new(t!("profile.copy_code").to_string())
          .build(window, cx)
      })
      .on_click(cx.listener(move |this, _, _, cx| {
        cx.write_to_clipboard(ClipboardItem::new_string(code.clone()));
        this.show_toast(
          t!("profile.copied").to_string(),
          skyshield_components::toast::ToastTone::Success,
          cx,
        );
      }))
      .into_any_element()
    });

    let toggle_key = self.app.profile.as_ref().map(|_| {
      let label = if form.show_recovery_key {
        t!("profile.hide_key")
      } else {
        t!("profile.show_key")
      }
      .to_string();
      action_button(
        "profile-toggle-key",
        label,
        ActionButtonStyle::menu(palette),
      )
      .on_click(cx.listener(|this, _, _, cx| {
        if let Some(form) = &mut this.profile_form {
          form.show_recovery_key = !form.show_recovery_key;
        }
        cx.notify();
      }))
      .into_any_element()
    });

    let copy_key = self.app.profile.as_ref().map(|profile| {
      let key = profile.recovery_key.clone();
      action_button(
        "profile-copy-key",
        t!("profile.copy_key").to_string(),
        ActionButtonStyle::menu(palette),
      )
      .on_click(cx.listener(move |this, _, _, cx| {
        cx.write_to_clipboard(ClipboardItem::new_string(key.clone()));
        this.show_toast(
          t!("profile.copied").to_string(),
          skyshield_components::toast::ToastTone::Success,
          cx,
        );
      }))
      .into_any_element()
    });

    let open_leaderboard = action_button(
      "profile-open-leaderboard",
      t!("profile.view_leaderboard").to_string(),
      ActionButtonStyle::menu(palette),
    )
    .on_click(cx.listener(|this, _, window, cx| this.open_leaderboard(window, cx)))
    .into_any_element();

    let toggle_restore = div()
      .id("profile-toggle-restore")
      .size(px(44.0))
      .flex_none()
      .flex()
      .items_center()
      .justify_center()
      .rounded(px(12.0))
      .bg(rgb(palette.surface))
      .border_1()
      .border_color(rgba(border_strong(palette.accent)))
      .text_lg()
      .text_color(rgb(palette.accent))
      .font(mission_assets::icon_font())
      .cursor_pointer()
      .child("⇄")
      .tooltip(|window, cx| {
        gpui_kit::component::tooltip::Tooltip::new(t!("profile.restore_open").to_string())
          .build(window, cx)
      })
      .on_click(cx.listener(|this, _, _, cx| {
        if let Some(form) = &mut this.profile_form {
          form.show_restore_form = true;
          form.status_message = None;
        }
        cx.notify();
      }))
      .into_any_element();

    let open_rename = self.app.profile.as_ref().map(|profile| {
      let current = profile.callsign.clone();
      div()
        .id("profile-open-rename")
        .size(px(32.0))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8.0))
        .bg(rgb(palette.background))
        .border_1()
        .border_color(rgba(border_strong(palette.accent)))
        .text_sm()
        .text_color(rgb(palette.accent))
        .font(mission_assets::icon_font())
        .cursor_pointer()
        .child("✎")
        .tooltip(|window, cx| {
          gpui_kit::component::tooltip::Tooltip::new(t!("profile.rename").to_string())
            .build(window, cx)
        })
        .on_click(cx.listener(move |this, _, window, cx| {
          if let Some(form) = &mut this.profile_form {
            form
              .callsign_input
              .update(cx, |input, cx| input.set_value(current.clone(), window, cx));
            form.show_rename_form = true;
            form.status_message = None;
          }
          cx.notify();
        }))
        .into_any_element()
    });

    let next_rank = self.next_rank_hint();
    panel_scroll("profile-scroll")
      .pb(px(60.0))
      .child(content(
        self.app.profile.as_ref(),
        &self.app.achievements,
        form,
        next_rank,
        available,
        palette,
        panel_heading(palette, t!("profile.title").to_string(), back),
        ProfileActions {
          primary_action,
          generate_callsign,
          open_rename,
          copy_code,
          toggle_key,
          copy_key,
          open_leaderboard,
          toggle_restore,
        },
      ))
      .into_any_element()
  }

  pub(super) fn render_rename_modal(
    &self,
    palette: GuiPalette,
    cx: &mut Context<Self>,
  ) -> gpui::AnyElement {
    let Some(form) = &self.profile_form else {
      return div().into_any_element();
    };
    let generate_callsign = action_button(
      "profile-rename-generate",
      t!("profile.generate").to_string(),
      ActionButtonStyle::menu(palette),
    )
    .on_click(cx.listener(|this, _, window, cx| {
      if let Some(form) = &this.profile_form {
        let generated = skyshield_core::leaderboard::generate_callsign();
        form
          .callsign_input
          .update(cx, |input, cx| input.set_value(generated, window, cx));
      }
      cx.notify();
    }))
    .into_any_element();

    let save_rename = action_button(
      "profile-rename-save",
      t!("profile.save_callsign").to_string(),
      ActionButtonStyle::menu(palette),
    )
    .on_click(cx.listener(|this, _, window, cx| this.submit_rename(window, cx)))
    .into_any_element();

    let cancel_rename = action_button(
      "profile-rename-cancel",
      t!("common.cancel").to_string(),
      ActionButtonStyle::menu(palette),
    )
    .on_click(cx.listener(|this, _, _, cx| {
      if let Some(form) = &mut this.profile_form {
        form.show_rename_form = false;
      }
      cx.notify();
    }))
    .into_any_element();

    skyshield_components::screens::profile::rename_modal(
      form,
      palette,
      0.0,
      generate_callsign,
      save_rename,
      cancel_rename,
    )
  }

  pub(super) fn render_restore_modal(
    &self,
    palette: GuiPalette,
    cx: &mut Context<Self>,
  ) -> gpui::AnyElement {
    let Some(form) = &self.profile_form else {
      return div().into_any_element();
    };
    let busy = form.busy;
    let submit_restore = div()
      .id("profile-submit-restore")
      .flex_1()
      .min_h(px(44.0))
      .px(px(12.0))
      .rounded(px(12.0))
      .bg(rgb(palette.hot))
      .flex()
      .items_center()
      .justify_center()
      .text_sm()
      .font_weight(FontWeight::BOLD)
      .text_color(rgb(0xffffff))
      .cursor_pointer()
      .opacity(if busy { 0.6 } else { 1.0 })
      .child(t!("profile.restore_confirm").to_string())
      .on_click(cx.listener(|this, _, window, cx| this.submit_restore(window, cx)))
      .into_any_element();

    let cancel_restore = action_button(
      "profile-cancel-restore",
      t!("common.cancel").to_string(),
      ActionButtonStyle::menu(palette),
    )
    .on_click(cx.listener(|this, _, _, cx| {
      if let Some(form) = &mut this.profile_form {
        form.show_restore_form = false;
      }
      cx.notify();
    }))
    .into_any_element();

    skyshield_components::screens::profile::restore_modal(
      form,
      palette,
      0.0,
      submit_restore,
      cancel_restore,
    )
  }

  fn submit_register(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
    let Some(form) = &self.profile_form else {
      return;
    };
    if form.busy {
      return;
    }
    let raw = form.callsign_input.read(cx).value().to_string();
    let trimmed = raw.trim();
    if !trimmed.is_empty() && !skyshield_core::leaderboard::is_valid_callsign_len(trimmed) {
      let msg = skyshield_components::screens::profile::callsign_length_error();
      if let Some(form) = &mut self.profile_form {
        form.status_message = Some((msg.clone(), true));
      }
      self.show_toast(msg, skyshield_components::toast::ToastTone::Error, cx);
      return;
    }
    let callsign = (!trimmed.is_empty()).then(|| trimmed.to_owned());
    if let Some(form) = &mut self.profile_form {
      form.busy = true;
      form.status_message = None;
    }
    cx.notify();

    let task = cx
      .background_executor()
      .spawn(async move { leaderboard_client::register(callsign.as_deref()) });
    cx.spawn(async move |this, cx| {
      let result = task.await;
      let _ = this.update(cx, |this, cx| {
        if let Some(form) = &mut this.profile_form {
          form.busy = false;
          match result {
            Ok(resp) => {
              let profile = PlayerProfile {
                player_code: resp.player_code,
                callsign: resp.callsign,
                recovery_key: resp.recovery_key,
                rank_all: None,
                rank_week: None,
                hits_total: Some(resp.hits_total),
                submitted_missions: Vec::new(),
              };
              this.app.set_profile(profile);
              form.show_recovery_key = true;
              form.status_message = None;
              this.show_toast(
                t!("profile.created").to_string(),
                skyshield_components::toast::ToastTone::Success,
                cx,
              );
            }
            Err(err) => {
              this.show_toast(
                error_message(&err),
                skyshield_components::toast::ToastTone::Error,
                cx,
              );
            }
          }
        }
        cx.notify();
      });
    })
    .detach();
  }

  fn submit_rename(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
    let Some(profile) = &self.app.profile else {
      return;
    };
    let Some(form) = &mut self.profile_form else {
      return;
    };
    if form.busy {
      return;
    }
    let callsign = form.callsign_input.read(cx).value().trim().to_owned();
    if !skyshield_core::leaderboard::is_valid_callsign_len(&callsign) {
      form.status_message = Some((
        skyshield_components::screens::profile::callsign_length_error(),
        true,
      ));
      cx.notify();
      return;
    }
    let recovery_key = profile.recovery_key.clone();
    let player_code = profile.player_code.clone();
    form.busy = true;
    form.status_message = None;
    cx.notify();

    let task = cx.background_executor().spawn(async move {
      leaderboard_client::rename_callsign(&recovery_key, &player_code, &callsign)
    });
    cx.spawn(async move |this, cx| {
      let result = task.await;
      let _ = this.update(cx, |this, cx| {
        if let Some(form) = &mut this.profile_form {
          form.busy = false;
          match result {
            Ok(new_name) => {
              if let Some(profile) = &mut this.app.profile {
                profile.callsign = new_name;
              }
              this.app.save_profile();
              form.show_rename_form = false;
              form.status_message = None;
              this.show_toast(
                t!("profile.renamed").to_string(),
                skyshield_components::toast::ToastTone::Success,
                cx,
              );
            }
            Err(err) => {
              form.status_message = Some((error_message(&err), true));
            }
          }
        }
        cx.notify();
      });
    })
    .detach();
  }

  fn submit_restore(&mut self, window: &mut Window, cx: &mut Context<Self>) {
    let Some(form) = &mut self.profile_form else {
      return;
    };
    if form.busy {
      return;
    }
    let code = form.restore_code_input.read(cx).value().trim().to_owned();
    let key = form.restore_key_input.read(cx).value().trim().to_owned();
    if code.is_empty() || key.is_empty() {
      form.status_message = Some((t!("leaderboard.error_invalid").to_string(), true));
      cx.notify();
      return;
    }
    form.busy = true;
    form.status_message = None;
    cx.notify();

    let key_for_save = key.clone();
    let task = cx
      .background_executor()
      .spawn(async move { leaderboard_client::restore(&code, &key) });
    cx.spawn_in(window, async move |this, cx| {
      let result = task.await;
      let _ = this.update_in(cx, |this, window, cx| {
        if let Some(form) = &mut this.profile_form {
          form.busy = false;
          match result {
            Ok(snapshot) => {
              this.app.achievements.restore_from_server(
                snapshot.hits_total.max(0) as usize,
                snapshot.victories_total.max(0) as usize,
                snapshot.missions_completed.max(0) as usize,
                &snapshot.achievements,
              );
              let profile = PlayerProfile {
                player_code: snapshot.player_code,
                callsign: snapshot.callsign.clone(),
                recovery_key: key_for_save,
                rank_all: Some(snapshot.rank_all),
                rank_week: Some(snapshot.rank_week),
                hits_total: Some(snapshot.hits_total),
                submitted_missions: Vec::new(),
              };
              this.app.set_profile(profile);
              form.callsign_input.update(cx, |input, cx| {
                input.set_value(snapshot.callsign, window, cx)
              });
              form.show_restore_form = false;
              form.status_message = None;
              this.show_toast(
                t!("profile.restored").to_string(),
                skyshield_components::toast::ToastTone::Success,
                cx,
              );
              this.refresh_leaderboard(LeaderboardPeriod::All, cx);
            }
            Err(err) => {
              form.status_message = Some((error_message(&err), true));
            }
          }
        }
        cx.notify();
      });
    })
    .detach();
  }

  fn next_rank_hint(&self) -> Option<String> {
    let profile = self.app.profile.as_ref()?;
    let data = self.leaderboard.data.as_ref()?;
    let my_rank = data.me.as_ref().map(|me| me.rank).or(profile.rank_all)?;
    let my_hits = data
      .me
      .as_ref()
      .map(|me| me.hits)
      .or(profile.hits_total)
      .unwrap_or(0);
    if my_rank <= 1 {
      return Some(t!("profile.rank_leader").to_string());
    }
    let target = data
      .top
      .iter()
      .filter(|entry| !entry.is_me && entry.rank < my_rank)
      .max_by_key(|entry| entry.rank)?;
    let delta = (target.hits - my_hits).max(1);
    Some(
      t!(
        "profile.next_rank",
        rank = target.rank,
        name = target.callsign,
        hits = delta
      )
      .to_string(),
    )
  }

  pub(super) fn maybe_submit_mission(&mut self, cx: &mut Context<Self>) {
    let Some(mission) = self.app.mission() else {
      return;
    };
    if mission.is_tutorial() {
      return;
    }
    let Some(level) = mission.config().level else {
      return;
    };
    let Some(outcome) = mission.finished_outcome() else {
      return;
    };
    if outcome == Outcome::Abandoned {
      return;
    }
    let mission_id = mission.id().to_string();
    let hits = mission.hits() as u32;
    let achievements = self.app.achievements.unlocked_ids();
    let Some(profile) = &mut self.app.profile else {
      return;
    };
    if profile.has_submitted(&mission_id) {
      return;
    }
    let payload = skyshield_core::leaderboard::SubmitRequest {
      player_code: profile.player_code.clone(),
      level: skyshield_core::leaderboard::level_api_key(level).to_owned(),
      hits,
      won: outcome == Outcome::Won,
      achievements,
    };
    let recovery_key = profile.recovery_key.clone();
    profile.mark_submitted(&mission_id);
    self.app.save_profile();
    let idempotency_key = skyshield_core::leaderboard::new_idempotency_key();
    let task = cx
      .background_executor()
      .spawn(async move { leaderboard_client::submit(&recovery_key, &idempotency_key, &payload) });
    cx.spawn(async move |this, cx| {
      let result = task.await;
      let _ = this.update(cx, |this, cx| {
        match result {
          Ok(resp) => {
            if let Some(profile) = &mut this.app.profile {
              profile.apply_submit_result(&resp);
            }
            this.app.save_profile();
          }
          Err(err) => {
            if let Some(profile) = &mut this.app.profile {
              profile.submitted_missions.retain(|id| id != &mission_id);
            }
            this.app.save_profile();
            this.show_toast(
              error_message(&err),
              skyshield_components::toast::ToastTone::Error,
              cx,
            );
          }
        }
        cx.notify();
      });
    })
    .detach();
  }
}
