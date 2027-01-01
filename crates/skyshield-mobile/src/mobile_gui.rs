use gpui::{
  AnimationExt, AssetSource, Bounds, Context, Entity, FontWeight, Pixels, Render, ScrollHandle,
  Window, div, prelude::*, px, rgb, rgba,
};
use gpui_kit::assets::{IconName, icon_assets};
use gpui_kit::component::Icon;
use gpui_kit::component::theme::Theme;
#[cfg(any(target_os = "ios", feature = "test-support"))]
use gpui_kit::component::theme::ThemeMode;
use rust_i18n::t;
use skyshield_components::gui_theme::{
  APPEARANCE_OPTIONS, GuiPalette, THEME_OPTIONS, accent_soft, appearance_override, border_strong,
  border_subtle,
};
use skyshield_core::app::{
  AppState, CustomField, MORPH_DURATION, Screen, ScreenFade, TRANSITION_DURATION, Transition,
};
use skyshield_core::game::mission::{MissionConfig, Outcome, Phase};
use skyshield_core::game::{GameState, Level, Step};
use skyshield_core::settings::{AppearancePref, OrientationPref, ThemePref};
use skyshield_core::tutorial::TutorialStep;
use skyshield_locales::Lang;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use skyshield_components::{mission_assets, volume};

mod custom_setup;
mod leaderboard;
mod menu;
mod modals;
mod playing;
mod profile;
mod settings;
mod shell;
mod stats;

icon_assets!(MobileIconAssets, [Settings, ChevronDown]);

// Android reports its real safe-area insets shortly after the window opens.
// Until then, pad by a typical status bar height so nothing sits under it.
#[cfg(target_os = "android")]
const ANDROID_STATUS_BAR_FALLBACK: f32 = 24.0;
#[cfg(target_os = "android")]
const ANDROID_INSET_GRACE: std::time::Duration = std::time::Duration::from_secs(2);
use skyshield_components::screens::gameplay::{FLIGHT_DURATION, GuessFlight};
const PALETTE_DURATION: std::time::Duration = std::time::Duration::from_millis(250);

// Space kept above the safe area for the floating version badge (8px offset + text_xs).
pub(super) const VERSION_BADGE_CLEARANCE: f32 = 20.0;
const PLAY_TOP_PAD: f32 = 12.0;
const CONTENT_GAP: f32 = 12.0;

struct PaletteTransition {
  from: GuiPalette,
  to: GuiPalette,
  started: Instant,
}

impl PaletteTransition {
  fn palette_at(&self, now: Instant) -> GuiPalette {
    let progress =
      now.saturating_duration_since(self.started).as_secs_f32() / PALETTE_DURATION.as_secs_f32();
    self
      .from
      .interpolate(self.to, ease_in_out(progress.clamp(0.0, 1.0)))
  }
}

pub struct MobileSkyShield {
  app: AppState,
  feedback: Option<Entity<skyshield_components::feedback::FeedbackScreen>>,
  loading: bool,
  splash_frame: Option<Instant>,
  menu_frame: Option<Instant>,
  toast_scheduled: Option<skyshield_core::achievements::AchievementId>,
  toasts: skyshield_components::toast::ToastQueue,
  dev_screen: skyshield_components::dev_screen::DevScreenState,
  palette_transition: Option<PaletteTransition>,
  language_picker: Entity<settings::LanguagePicker>,
  ambient_track_picker: Entity<settings::AmbientTrackPicker>,
  movement_picker: Entity<settings::MovementPicker>,
  time_slider: Entity<gpui_kit::base::slider::SliderState>,
  volume_sliders: [Entity<gpui_kit::base::slider::SliderState>; 2],
  confirm_stats_reset: bool,
  confirm_exit_mission: bool,
  profile_form: Option<skyshield_components::screens::profile::ProfileFormState>,
  leaderboard: skyshield_components::screens::leaderboard::LeaderboardViewState,
  code_input: Entity<gpui_kit::base::input::InputState>,
  code_error: Option<skyshield_core::game::daily::CodeError>,
  daily_done_modal: bool,
  copied_at: Option<Instant>,
  flight: Option<GuessFlight>,
  menu_scroll: ScrollHandle,
  playing_scroll: ScrollHandle,
  hint_trigger_focus: gpui::FocusHandle,
  hint_menu_focus: gpui::FocusHandle,
  candidate_numbers: Rc<RefCell<Vec<u8>>>,
  candidate_bounds: Rc<RefCell<Vec<Bounds<Pixels>>>>,
  chip_numbers: Rc<RefCell<Vec<Option<u8>>>>,
  chip_bounds: Rc<RefCell<Vec<Bounds<Pixels>>>>,
  radar_bounds: Rc<RefCell<Option<Bounds<Pixels>>>>,
  hint_bounds: Rc<RefCell<Option<Bounds<Pixels>>>>,
  back_bounds: Rc<RefCell<Option<Bounds<Pixels>>>>,
  attempt_bounds: Rc<RefCell<Option<Bounds<Pixels>>>>,
  countdown_bounds: Rc<RefCell<Option<Bounds<Pixels>>>>,
  numberline_bounds: Rc<RefCell<Option<Bounds<Pixels>>>>,
  candidates_bounds: Rc<RefCell<Option<Bounds<Pixels>>>>,
  #[cfg(target_os = "android")]
  created_at: std::time::Instant,
  #[cfg(target_os = "android")]
  status_bar_style: Option<(u32, bool)>,
  last_focus: Option<gpui::FocusHandle>,
  last_input_focused: bool,
}

impl MobileSkyShield {
  pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
    #[cfg(target_os = "android")]
    {
      let dark = Theme::global(cx).is_dark();
      if let Some(window) =
        gpui_mobile::android::jni::platform().and_then(|platform| platform.primary_window())
      {
        window.set_appearance(if dark {
          gpui_mobile::android::window::WindowAppearance::Dark
        } else {
          gpui_mobile::android::window::WindowAppearance::Light
        });
      }
    }

    mission_assets::register_font(cx);
    let app = AppState::with_paths(Screen::Splash, None, None);
    let this = Self::build(app, true, window, cx);
    #[cfg(target_os = "android")]
    cx.spawn_in(window, async move |entity, cx| {
      while let Some(event) = crate::back::next().await {
        if entity
          .update_in(cx, |this, window, cx| {
            crate::back::handle(event, || !this.system_back(window, cx));
          })
          .is_err()
        {
          return;
        }
      }
    })
    .detach();
    #[cfg(target_os = "android")]
    cx.spawn_in(window, async move |entity, cx| {
      while crate::keyboard::next().await.is_some() {
        if entity.update(cx, |_, cx| cx.notify()).is_err() {
          return;
        }
      }
    })
    .detach();
    cx.spawn_in(window, async move |entity, cx| {
      let mut app = cx
        .background_executor()
        .spawn(async {
          let app = AppState::load();
          skyshield_components::gui_theme::prewarm_icons();
          skyshield_components::achievements::prewarm();
          skyshield_components::controls::select::prewarm_language_icons();
          mission_assets::prewarm();
          app
        })
        .await;
      let _ = entity.update_in(cx, |this, window, cx| {
        if let Some(mode) = appearance_override(app.settings.appearance) {
          Theme::change(mode, None, cx);
        }
        this.language_picker = Self::language_picker(app.settings.language, window, cx);
        this.ambient_track_picker =
          Self::ambient_track_picker(app.settings.ambient_track, window, cx);
        let custom_config = settings::custom_config(&app);
        this.movement_picker = Self::movement_picker(custom_config, window, cx);
        this.time_slider = Self::time_slider(
          custom_config.time_limit.map_or(0, |limit| limit.as_secs()),
          cx,
        );
        this.volume_sliders = Self::volume_sliders(&app, cx);
        app.set_window_active(window.is_window_active());
        crate::launch::record(&mut app.achievements);
        app.audio_active(window.is_window_active());
        app.set_haptic(crate::haptics::play);
        crate::orientation::apply(app.settings.orientation);
        crate::notifications::apply(app.settings.daily_notifications);
        this.app = app;
        this.loading = false;
        cx.notify();
      });
    })
    .detach();
    this
  }

  // Entry point for tests: run against an `AppState` built on explicit paths.
  #[cfg(test)]
  fn with_app(app: AppState, window: &mut Window, cx: &mut Context<Self>) -> Self {
    Self::build(app, false, window, cx)
  }

  fn build(app: AppState, loading: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
    if let Some(mode) = appearance_override(app.settings.appearance) {
      Theme::change(mode, None, cx);
    }
    let language_picker = Self::language_picker(app.settings.language, window, cx);
    let ambient_track_picker = Self::ambient_track_picker(app.settings.ambient_track, window, cx);
    let custom_config = settings::custom_config(&app);
    let movement_picker = Self::movement_picker(custom_config, window, cx);
    let time_slider = Self::time_slider(
      custom_config.time_limit.map_or(0, |limit| limit.as_secs()),
      cx,
    );
    let volume_sliders = Self::volume_sliders(&app, cx);
    let code_input =
      cx.new(|cx| gpui_kit::base::input::InputState::new(window, cx).placeholder("XXXX-XXXX-XXXX"));
    let mut this = Self {
      volume_sliders,
      app,
      feedback: None,
      loading,
      splash_frame: None,
      menu_frame: None,
      toast_scheduled: None,
      toasts: skyshield_components::toast::ToastQueue::new(),
      dev_screen: skyshield_components::dev_screen::DevScreenState::default(),
      palette_transition: None,
      language_picker,
      ambient_track_picker,
      movement_picker,
      time_slider,
      confirm_stats_reset: false,
      confirm_exit_mission: false,
      profile_form: None,
      leaderboard: Default::default(),
      code_input,
      code_error: None,
      daily_done_modal: false,
      copied_at: None,
      flight: None,
      menu_scroll: ScrollHandle::new(),
      playing_scroll: ScrollHandle::new(),
      hint_trigger_focus: cx.focus_handle().tab_stop(true),
      hint_menu_focus: cx.focus_handle().tab_stop(true),
      candidate_numbers: Rc::new(RefCell::new(Vec::new())),
      candidate_bounds: Rc::new(RefCell::new(Vec::new())),
      chip_numbers: Rc::new(RefCell::new(Vec::new())),
      chip_bounds: Rc::new(RefCell::new(Vec::new())),
      radar_bounds: Rc::new(RefCell::new(None)),
      hint_bounds: Rc::new(RefCell::new(None)),
      back_bounds: Rc::new(RefCell::new(None)),
      attempt_bounds: Rc::new(RefCell::new(None)),
      countdown_bounds: Rc::new(RefCell::new(None)),
      numberline_bounds: Rc::new(RefCell::new(None)),
      candidates_bounds: Rc::new(RefCell::new(None)),
      #[cfg(target_os = "android")]
      created_at: std::time::Instant::now(),
      #[cfg(target_os = "android")]
      status_bar_style: None,
      last_focus: None,
      last_input_focused: false,
    };
    #[cfg(target_os = "ios")]
    log::info!(
      target: "startup",
      "bounds={:?} viewport={:?} scale={}",
      window.bounds(),
      window.viewport_size(),
      window.scale_factor()
    );
    #[cfg(any(target_os = "ios", feature = "test-support"))]
    cx.observe_global::<crate::IosPreferences>(|this, cx| {
      if this.app.settings.appearance == AppearancePref::Auto {
        let preferences = *cx.global::<crate::IosPreferences>();
        this.palette_transition = None;
        Self::sync_ios_appearance(preferences.dark, cx);
      }
    })
    .detach();
    cx.observe_window_activation(window, |this, window, cx| {
      this.app.set_window_active(window.is_window_active());
      if !this.loading {
        this.app.audio_active(window.is_window_active());
      }
      cx.notify();
    })
    .detach();
    #[cfg(not(target_os = "ios"))]
    cx.observe_window_appearance(window, |this, window, cx| {
      if this.app.settings.appearance == AppearancePref::Auto {
        this.palette_transition = None;
        Theme::sync_system_appearance(Some(window), cx);
        cx.notify();
      }
    })
    .detach();
    if !loading {
      this.app.audio_active(window.is_window_active());
    }
    this.app.set_haptic(crate::haptics::play);
    this
  }

  #[cfg(any(target_os = "ios", feature = "test-support"))]
  fn sync_ios_appearance(dark: bool, cx: &mut Context<Self>) {
    Theme::change(
      if dark {
        ThemeMode::Dark
      } else {
        ThemeMode::Light
      },
      None,
      cx,
    );
    cx.notify();
  }

  fn start_game(&mut self, level: Level, cx: &mut Context<Self>) {
    if self.app.transition.is_some() {
      self.finish_transition(cx);
    }
    self.flight = None;
    self
      .playing_scroll
      .set_offset(gpui::point(px(0.0), px(0.0)));
    self.app.request_start_game(level, true);
    cx.notify();
  }

  fn start_daily(&mut self, cx: &mut Context<Self>) {
    if self.app.transition.is_some() {
      self.finish_transition(cx);
    }
    if self.app.daily_record_today().is_some() {
      self.daily_done_modal = true;
      cx.notify();
      return;
    }
    self.flight = None;
    self
      .playing_scroll
      .set_offset(gpui::point(px(0.0), px(0.0)));
    self.app.start_daily(true);
    cx.notify();
  }

  fn start_by_code(&mut self, cx: &mut Context<Self>) {
    let code = self.code_input.read(cx).value().to_string();
    match self.app.start_by_code(&code, true) {
      Ok(()) => {
        self.code_error = None;
        self.flight = None;
        self
          .playing_scroll
          .set_offset(gpui::point(px(0.0), px(0.0)));
      }
      Err(err) => {
        self.code_error = Some(err);
      }
    }
    cx.notify();
  }

  fn copy_share_text(&mut self, text: String, cx: &mut Context<Self>) {
    let _ = crate::clipboard::copy_text(&text);
    cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
    self.copied_at = Some(Instant::now());
    cx.notify();
  }

  fn report_copied(&self) -> bool {
    self
      .copied_at
      .is_some_and(|at| at.elapsed() < std::time::Duration::from_secs(2))
  }

  fn accept_tutorial(&mut self, cx: &mut Context<Self>) {
    if self.app.transition.is_some() {
      self.finish_transition(cx);
    }
    self.flight = None;
    self
      .playing_scroll
      .set_offset(gpui::point(px(0.0), px(0.0)));
    *self.back_bounds.borrow_mut() = None;
    self.app.accept_tutorial_offer(true);
    cx.notify();
  }

  pub(super) fn launch_tutorial(&mut self, cx: &mut Context<Self>) {
    if self.app.transition.is_some() {
      self.finish_transition(cx);
    }
    self.flight = None;
    self
      .playing_scroll
      .set_offset(gpui::point(px(0.0), px(0.0)));
    *self.back_bounds.borrow_mut() = None;
    self.app.start_tutorial(true);
    cx.notify();
  }

  fn skip_tutorial(&mut self, cx: &mut Context<Self>) {
    if self.app.transition.is_some() {
      self.finish_transition(cx);
    }
    self.flight = None;
    self
      .playing_scroll
      .set_offset(gpui::point(px(0.0), px(0.0)));
    self.app.skip_tutorial_offer(true);
    cx.notify();
  }

  fn finish_tutorial(&mut self, cx: &mut Context<Self>) {
    self.app.dismiss_tutorial();
    self.begin_transition(Screen::Menu { selected: 0 }, cx);
  }

  fn replay(&mut self, cx: &mut Context<Self>) {
    if self.app.transition.is_some() {
      self.finish_transition(cx);
    }
    self
      .playing_scroll
      .set_offset(gpui::point(px(0.0), px(0.0)));
    *self.back_bounds.borrow_mut() = None;
    self.app.replay();
    self.flight = None;
    cx.notify();
  }

  fn begin_transition(&mut self, target: Screen, cx: &mut Context<Self>) {
    self.finish_transition(cx);
    self.flight = None;
    self.app.begin_transition(
      target,
      !(cx.reduce_motion() || self.app.settings.reduced_motion),
    );
    cx.notify();
  }

  fn finish_transition(&mut self, cx: &mut Context<Self>) {
    if self.app.finish_transition() {
      cx.notify();
    }
  }

  pub(super) fn content_fade_duration(&self) -> std::time::Duration {
    if self
      .app
      .transition
      .as_ref()
      .is_some_and(|transition| transition.is_morph(&self.app.screen))
    {
      MORPH_DURATION
    } else {
      TRANSITION_DURATION
    }
  }

  fn open_feedback(&mut self, window: &mut Window, cx: &mut Context<Self>) {
    if self.feedback.is_some() {
      return;
    }
    let palette = self.current_palette(
      Theme::global(cx).is_dark(),
      Instant::now(),
      cx.reduce_motion() || self.app.settings.reduced_motion,
    );
    let Some(screen) = skyshield_components::feedback::FeedbackScreen::open(palette, window, cx)
    else {
      return;
    };
    cx.subscribe(
      &screen,
      |this, _, _: &skyshield_components::feedback::FeedbackScreenEvent, cx| {
        this.feedback = None;
        this.app.set_mission_overlay_active(false);
        cx.notify();
      },
    )
    .detach();
    cx.observe(&screen, |_, _, cx| cx.notify()).detach();
    self.app.set_mission_overlay_active(true);
    self.feedback = Some(screen);
    cx.notify();
  }

  fn on_version_tap(&mut self, window: &mut Window, cx: &mut Context<Self>) {
    if self.dev_screen.register_tap() {
      self.dev_screen.ensure_input(window, cx);
      cx.notify();
    }
  }

  #[cfg(any(target_os = "android", test))]
  fn system_back(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
    if self.dev_screen.popup_open {
      self.dev_screen.popup_open = false;
      cx.notify();
    } else if self.dev_screen.open {
      self.dev_screen.close();
      cx.notify();
    } else if self.app.hint_menu_open() {
      self.close_hint_menu(window, cx);
    } else if gpui_kit::base::GlobalState::is_in_deferred_context(cx) {
      if let Some(focus) = window.focused(cx) {
        focus.dispatch_action(&gpui_kit::base::actions::Cancel, window, cx);
      }
    } else if let Some(screen) = &self.feedback {
      screen.update(cx, |screen, cx| screen.request_close(cx));
    } else if self.daily_done_modal {
      self.daily_done_modal = false;
      cx.notify();
    } else if self.confirm_exit_mission {
      self.confirm_exit_mission = false;
      self.app.resume_gameplay(Instant::now());
      cx.notify();
    } else if self.confirm_stats_reset {
      self.confirm_stats_reset = false;
      cx.notify();
    } else if self
      .profile_form
      .as_ref()
      .is_some_and(|form| form.show_restore_form)
    {
      if let Some(form) = &mut self.profile_form {
        form.show_restore_form = false;
      }
      cx.notify();
    } else if self
      .profile_form
      .as_ref()
      .is_some_and(|form| form.show_rename_form)
    {
      if let Some(form) = &mut self.profile_form {
        form.show_rename_form = false;
      }
      cx.notify();
    } else if self.app.tutorial_offer_pending() {
      self.app.dismiss_tutorial_offer();
      cx.notify();
    } else if self
      .app
      .tutorial_step()
      .is_some_and(|step| step != TutorialStep::Completed)
    {
      self.show_menu(cx);
    } else {
      self.finish_transition(cx);
      match self.app.screen {
        Screen::Settings => self.close_settings(cx),
        Screen::Stats | Screen::Profile | Screen::Leaderboard | Screen::CustomSetup(_) => {
          self.show_menu(cx)
        }
        Screen::Playing if self.app.tutorial_step() == Some(TutorialStep::Completed) => {
          return false;
        }
        Screen::Playing => {
          if self
            .app
            .mission()
            .is_some_and(|mission| mission.attempts_spent() > 0)
          {
            self.confirm_exit_mission = true;
            self.app.pause_gameplay(Instant::now());
            cx.notify();
          } else {
            self.show_menu(cx);
          }
        }
        Screen::Splash | Screen::Menu { .. } => return false,
      }
    }
    true
  }

  fn show_menu(&mut self, cx: &mut Context<Self>) {
    self.begin_transition(Screen::Menu { selected: 0 }, cx);
  }

  fn guess(&mut self, number: u8, cx: &mut Context<Self>) -> bool {
    if self.app.transition.is_some() {
      self.finish_transition(cx);
    }
    let accepted = self.app.guess(number).is_some();
    if accepted {
      self.maybe_submit_mission(cx);
    }
    cx.notify();
    accepted
  }

  fn open_settings(&mut self, cx: &mut Context<Self>) {
    if matches!(self.app.tutorial_step(), Some(step) if step != TutorialStep::Completed) {
      return;
    }
    if self.app.transition.is_some() {
      self.finish_transition(cx);
    }
    if matches!(self.app.screen, Screen::Settings) {
      return;
    }
    self.app.remember_settings_return();
    self.begin_transition(Screen::Settings, cx);
  }

  fn close_settings(&mut self, cx: &mut Context<Self>) {
    if self.app.transition.is_some() {
      self.finish_transition(cx);
    }
    let target = self.app.take_settings_return(Screen::Menu { selected: 0 });
    self.begin_transition(target, cx);
  }

  fn set_language(&mut self, language: Option<Lang>, cx: &mut Context<Self>) {
    self.app.set_language(language);
    cx.notify();
  }

  fn set_orientation(&mut self, orientation: OrientationPref, cx: &mut Context<Self>) {
    self.app.settings.orientation = orientation;
    self.app.persist_settings();
    crate::orientation::apply(orientation);
    cx.notify();
  }

  fn set_appearance(
    &mut self,
    appearance: AppearancePref,
    window: &mut Window,
    cx: &mut Context<Self>,
  ) {
    if self.app.settings.appearance == appearance {
      return;
    }
    let now = Instant::now();
    let old_dark = Theme::global(cx).is_dark();
    let from = self.current_palette(
      old_dark,
      now,
      cx.reduce_motion() || self.app.settings.reduced_motion,
    );
    self.app.set_appearance(appearance);
    if let Some(mode) = appearance_override(appearance) {
      Theme::change(mode, None, cx);
    } else {
      #[cfg(any(target_os = "ios", feature = "test-support"))]
      if let Some(preferences) = cx.try_global::<crate::IosPreferences>().copied() {
        Self::sync_ios_appearance(preferences.dark, cx);
      } else {
        Theme::sync_system_appearance(Some(window), cx);
      }
      #[cfg(not(any(target_os = "ios", feature = "test-support")))]
      Theme::sync_system_appearance(Some(window), cx);
    }
    let dark = Theme::global(cx).is_dark();
    if dark != old_dark {
      self.transition_palette(
        from,
        dark,
        now,
        cx.reduce_motion() || self.app.settings.reduced_motion,
      );
    }
    cx.notify();
  }

  fn set_theme(&mut self, theme: ThemePref, cx: &mut Context<Self>) {
    if self.app.settings.theme.unwrap_or_default() == theme {
      self.app.set_theme(theme);
      cx.notify();
      return;
    }
    let now = Instant::now();
    let dark = Theme::global(cx).is_dark();
    let from = self.current_palette(
      dark,
      now,
      cx.reduce_motion() || self.app.settings.reduced_motion,
    );
    self.app.set_theme(theme);
    self.transition_palette(
      from,
      dark,
      now,
      cx.reduce_motion() || self.app.settings.reduced_motion,
    );
    cx.notify();
  }

  fn current_palette(&self, dark: bool, now: Instant, reduce_motion: bool) -> GuiPalette {
    if !reduce_motion && let Some(transition) = &self.palette_transition {
      return transition.palette_at(now);
    }
    GuiPalette::for_theme(self.app.settings.theme.unwrap_or_default(), dark)
  }

  fn transition_palette(
    &mut self,
    from: GuiPalette,
    dark: bool,
    now: Instant,
    reduce_motion: bool,
  ) {
    self.palette_transition = (!reduce_motion).then(|| PaletteTransition {
      from,
      to: GuiPalette::for_theme(self.app.settings.theme.unwrap_or_default(), dark),
      started: now,
    });
  }

  fn start_custom_game(&mut self, cx: &mut Context<Self>) {
    self.finish_transition(cx);
    self.flight = None;
    self
      .playing_scroll
      .set_offset(gpui::point(px(0.0), px(0.0)));
    self.app.request_custom_game(true);
    cx.notify();
  }
}

// Top safe-area inset (status bar / notch) in logical pixels.
fn status_bar_inset() -> f32 {
  #[cfg(target_os = "android")]
  {
    // gpui-mobile derives these from the window's content rect, which only
    // excludes the system bars once the activity is edge-to-edge (see
    // MainActivity). Zero also means "not reported yet", so fall back.
    let reported = gpui_mobile::android::jni::platform()
      .and_then(|platform| platform.primary_window())
      .map(|window| window.safe_area_insets_logical().top)
      .unwrap_or(0.0);
    if reported > 0.0 {
      reported
    } else {
      ANDROID_STATUS_BAR_FALLBACK
    }
  }
  #[cfg(target_os = "ios")]
  {
    gpui_mobile::safe_area_insets().0
  }
  #[cfg(not(any(target_os = "android", target_os = "ios")))]
  {
    0.0
  }
}

fn resolve_bottom_inset(reported: f32, nav_bar: f32) -> f32 {
  reported.max(nav_bar).max(0.0)
}

fn bottom_inset() -> f32 {
  #[cfg(target_os = "android")]
  {
    let reported = gpui_mobile::android::jni::platform()
      .and_then(|platform| platform.primary_window())
      .map(|window| window.safe_area_insets_logical().bottom)
      .unwrap_or(0.0);
    resolve_bottom_inset(reported, crate::keyboard::nav_inset())
  }
  #[cfg(target_os = "ios")]
  {
    gpui_mobile::safe_area_insets().1
  }
  #[cfg(not(any(target_os = "android", target_os = "ios")))]
  {
    0.0
  }
}

fn keyboard_inset() -> f32 {
  #[cfg(target_os = "android")]
  {
    crate::keyboard::inset()
  }
  #[cfg(not(target_os = "android"))]
  {
    0.0
  }
}

fn horizontal_insets() -> (f32, f32) {
  #[cfg(target_os = "android")]
  {
    gpui_mobile::android::jni::platform()
      .and_then(|platform| platform.primary_window())
      .map(|window| {
        let insets = window.safe_area_insets_logical();
        (insets.left, insets.right)
      })
      .unwrap_or((0.0, 0.0))
  }
  #[cfg(target_os = "ios")]
  {
    let (_, _, left, right) = gpui_mobile::safe_area_insets();
    (left, right)
  }
  #[cfg(not(any(target_os = "android", target_os = "ios")))]
  {
    (0.0, 0.0)
  }
}

fn safe_size(viewport: (f32, f32), insets: (f32, f32, f32, f32)) -> (f32, f32) {
  let (top, bottom, left, right) = insets;
  (
    (viewport.0 - left - right).max(0.0),
    (viewport.1 - top - bottom).max(0.0),
  )
}

impl MobileSkyShield {
  // Whether Android hasn't reported its status bar inset yet.
  fn waiting_for_insets(&self) -> bool {
    #[cfg(target_os = "android")]
    {
      self.created_at.elapsed() < ANDROID_INSET_GRACE
        && gpui_mobile::android::jni::platform()
          .and_then(|platform| platform.primary_window())
          .map(|window| window.safe_area_insets_logical().top <= 0.0)
          .unwrap_or(true)
    }
    #[cfg(not(target_os = "android"))]
    {
      false
    }
  }
}

impl Render for MobileSkyShield {
  fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
    let focused = window.focused(cx);
    if focused != self.last_focus {
      use gpui::Focusable as _;
      let was_input = self.last_input_focused;
      let input_focused = self.code_input.focus_handle(cx).is_focused(window)
        || self
          .feedback
          .as_ref()
          .is_some_and(|screen| screen.read(cx).has_focused_input(window, cx))
        || self
          .profile_form
          .as_ref()
          .is_some_and(|form| form.has_focused_input(window, cx));
      self.last_focus = focused;
      self.last_input_focused = input_focused;
      if was_input || input_focused {
        crate::sync_ime_focus(was_input, input_focused);
      }
    }
    if cx.reduce_motion() || self.app.settings.reduced_motion {
      self.finish_transition(cx);
    }
    let now = Instant::now();
    let reduced_motion = cx.reduce_motion() || self.app.settings.reduced_motion;
    if matches!(self.app.screen, Screen::Splash) && self.app.transition.is_none() {
      if skyshield_core::app::splash_ready(self.splash_frame, now, !self.loading, reduced_motion) {
        self
          .app
          .begin_transition(Screen::Menu { selected: 0 }, false);
      } else if self.splash_frame.is_none() || !reduced_motion {
        cx.on_next_frame(window, |this, _, cx| {
          this.splash_frame.get_or_insert_with(Instant::now);
          cx.notify();
        });
        window.request_animation_frame();
      }
    }
    let menu_on_screen = matches!(self.app.screen, Screen::Menu { .. });
    if menu_on_screen {
      self.menu_frame.get_or_insert(now);
    } else {
      self.menu_frame = None;
    }
    if menu_on_screen && !reduced_motion && self.app.transition.is_none() {
      cx.on_next_frame(window, |_, _, cx| cx.notify());
      window.request_animation_frame();
    }
    if self.app.mission_needs_start() {
      let mission_id = self.app.mission().map(|mission| mission.id());
      cx.on_next_frame(window, move |this, _, cx| {
        if mission_id == this.app.mission().map(|mission| mission.id()) {
          this.app.mark_playing_frame(Instant::now());
        }
        cx.notify();
      });
    }
    self.app.advance_mission(now, reduced_motion);
    let toast = self.app.achievements.notification(now);
    if toast != self.toast_scheduled {
      self.toast_scheduled = toast;
      if let Some(id) = toast {
        self.app.play_achievement_cue();
        self.toasts.push_achievement(id, now);
      }
    }
    if self.app.outcome().is_some() {
      self.maybe_submit_mission(cx);
    }
    self.toasts.tick(now, reduced_motion);
    if self.toasts.needs_frame(now, reduced_motion) {
      cx.on_next_frame(window, |_, _, cx| cx.notify());
    } else if let Some(delay) = self.toasts.next_wakeup(now, reduced_motion) {
      cx.spawn_in(window, async move |entity, cx| {
        cx.background_executor().timer(delay).await;
        let _ = entity.update_in(cx, |_, _, cx| cx.notify());
      })
      .detach();
    }
    let animate = matches!(self.app.screen, Screen::Playing)
      && !self.app.hint_menu_open()
      && self
        .app
        .mission()
        .is_some_and(|mission| mission.phase() == Phase::Playing)
      || self.app.result_progress().is_some();
    if self.app.mission_needs_frame() || self.waiting_for_insets() || (animate && !reduced_motion) {
      cx.on_next_frame(window, |_, _, cx| cx.notify());
    }
    if !self.app.hint_menu_open()
      && self
        .app
        .tutorial_step()
        .is_some_and(|step| step != TutorialStep::Completed)
    {
      cx.on_next_frame(window, |_, _, cx| cx.notify());
    }

    let dark = Theme::global(cx).is_dark();
    if (cx.reduce_motion() || self.app.settings.reduced_motion)
      || self.palette_transition.as_ref().is_some_and(|transition| {
        now.saturating_duration_since(transition.started) >= PALETTE_DURATION
      })
    {
      self.palette_transition = None;
    }
    let palette = self.current_palette(
      dark,
      now,
      cx.reduce_motion() || self.app.settings.reduced_motion,
    );
    if self.palette_transition.is_some() {
      cx.on_next_frame(window, |_, _, cx| cx.notify());
    }

    if let Some(flight) = &mut self.flight
      && flight.to.is_none()
      && !(cx.reduce_motion() || self.app.settings.reduced_motion)
    {
      let numbers = self.chip_numbers.borrow();
      let bounds = self.chip_bounds.borrow();
      if let Some(index) = numbers.iter().position(|n| *n == Some(flight.number))
        && let Some(bound) = bounds.get(index)
      {
        flight.to = Some(*bound);
      }
    }
    #[cfg(target_os = "android")]
    {
      let style = (palette.background, dark);
      if self.status_bar_style != Some(style) && crate::set_status_bar_style(style.0, style.1) {
        self.status_bar_style = Some(style);
      }
    }

    let top_pad = status_bar_inset() + 8.0;
    let viewport = window.viewport_size();
    let raw_viewport = (f32::from(viewport.width), f32::from(viewport.height));
    let bottom = bottom_inset();
    let keyboard = keyboard_inset();
    let effective_bottom = bottom.max(keyboard);
    let (left, right) = horizontal_insets();
    let available = safe_size(raw_viewport, (top_pad, effective_bottom, left, right));
    let body = if let Some(screen) = &self.feedback
      && !screen.read(cx).capturing()
    {
      div()
        .flex_1()
        .min_h_0()
        .child(screen.clone())
        .into_any_element()
    } else {
      match &self.app.transition {
        Some(trans) => self.render_transition(trans, available, palette, cx),
        None => self.render_screen(&self.app.screen, available, palette, cx, ScreenFade::None),
      }
    };

    if self.app.transition.is_some() && !(cx.reduce_motion() || self.app.settings.reduced_motion) {
      cx.on_next_frame(window, |this, _, cx| {
        if let Some(t) = this.app.transition.as_mut() {
          t.mark_rendered(Instant::now());
        }
        let done = this
          .app
          .transition
          .as_ref()
          .is_none_or(|t| t.is_finished(&this.app.screen));
        if done {
          this.finish_transition(cx);
        }
        cx.notify();
      });
      window.request_animation_frame();
    }

    if self.flight.is_some() && !(cx.reduce_motion() || self.app.settings.reduced_motion) {
      cx.on_next_frame(window, |this, _, cx| {
        let done = this
          .flight
          .as_ref()
          .is_some_and(|f| f.started.is_some_and(|s| s.elapsed() >= FLIGHT_DURATION));
        if done {
          this.flight = None;
        }
        cx.notify();
      });
    }

    let chrome_screen = self
      .app
      .transition
      .as_ref()
      .map_or(&self.app.screen, |transition| &transition.target);
    let show_bottom_chrome = keyboard <= 0.0
      && !self.app.hint_menu_open()
      && !matches!(chrome_screen, Screen::Splash | Screen::Playing);
    let mut app = div()
      .relative()
      .size_full()
      .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
        if event.keystroke.key == "escape" && this.app.hint_menu_open() {
          this.close_hint_menu(window, cx);
        } else if event.keystroke.key == "escape"
          && let Some(screen) = &this.feedback
        {
          screen.update(cx, |screen, cx| screen.request_close(cx));
        }
      }))
      .flex()
      .flex_col()
      .bg(rgb(palette.background))
      .text_color(rgb(palette.foreground))
      .child(
        div()
          .flex_1()
          .min_h_0()
          .w_full()
          .flex()
          .flex_col()
          .pt(px(top_pad))
          .pb(px(if show_bottom_chrome {
            0.0
          } else {
            effective_bottom
          }))
          .pl(px(left))
          .pr(px(right))
          .child(body),
      );

    // Persistent bottom chrome (links strip + 4-tab nav / wide floating dock) on every
    // screen except Splash and Playing (which covers both active Gameplay and Result).
    if show_bottom_chrome {
      let wide = mission_assets::wide_layout(available.0, available.1);
      let active_tab = match self.app.screen {
        Screen::Menu { .. } | Screen::CustomSetup(_) => {
          Some(skyshield_components::controls::bottom_nav::NavTab::Play)
        }
        Screen::Stats => Some(skyshield_components::controls::bottom_nav::NavTab::Progress),
        Screen::Leaderboard => {
          Some(skyshield_components::controls::bottom_nav::NavTab::Leaderboard)
        }
        Screen::Settings => Some(skyshield_components::controls::bottom_nav::NavTab::Settings),
        Screen::Profile | Screen::Splash | Screen::Playing => None,
      };
      let view = cx.entity();
      app = app.child(
        div()
          .flex_none()
          .w_full()
          .flex()
          .flex_col()
          .pl(px(left))
          .pr(px(right))
          .pb(px(if cfg!(target_os = "ios") {
            (bottom - 20.0).max(0.0)
          } else {
            bottom
          }))
          .bg(if wide {
            rgb(palette.background)
          } else {
            rgb(palette.surface)
          })
          .child(skyshield_components::corner_links::links_strip(
            wide,
            palette,
            cx.listener(|this, _, window, cx| this.open_feedback(window, cx)),
            cx.listener(|this, _, window, cx| this.on_version_tap(window, cx)),
          ))
          .child(skyshield_components::controls::bottom_nav::bottom_nav(
            active_tab,
            wide,
            palette,
            self.app.settings.reduced_motion,
            move |tab, _, cx| {
              view.update(cx, |this, cx| {
                if let Some(screen) = &this.feedback {
                  screen.update(cx, |screen, cx| screen.request_close(cx));
                  return;
                }
                match tab {
                  skyshield_components::controls::bottom_nav::NavTab::Play => {
                    if !matches!(this.app.screen, Screen::Menu { .. }) {
                      this.show_menu(cx);
                    }
                  }
                  skyshield_components::controls::bottom_nav::NavTab::Progress => {
                    if !matches!(this.app.screen, Screen::Stats) {
                      this.begin_transition(Screen::Stats, cx);
                    }
                  }
                  skyshield_components::controls::bottom_nav::NavTab::Leaderboard => {
                    if !matches!(this.app.screen, Screen::Leaderboard) {
                      this.open_leaderboard(cx);
                    }
                  }
                  skyshield_components::controls::bottom_nav::NavTab::Settings => {
                    if !matches!(this.app.screen, Screen::Settings) {
                      this.open_settings(cx);
                    }
                  }
                }
              });
            },
          )),
      );
    } else if self.feedback.is_none()
      && !self.app.hint_menu_open()
      && self.app.transition.is_none()
      && matches!(self.app.screen, Screen::Playing)
    {
      app = app.child(
        div()
          .absolute()
          .right(px(8.0 + right))
          .bottom(px(8.0 + bottom))
          .child(skyshield_components::version_badge::version_badge(
            palette,
            cx.listener(|this, _, window, cx| this.open_feedback(window, cx)),
            cx.listener(|this, _, window, cx| this.on_version_tap(window, cx)),
          )),
      );
    }

    if self.feedback.is_some() {
      return app;
    }

    if !self.app.hint_menu_open()
      && let Some(flight) = &self.flight
      && let Some(to) = &flight.to
    {
      app = app.child(self.render_guess_flight(palette, flight, to));
    }

    if self.app.tutorial_offer_pending() {
      app = app.child(self.render_tutorial_offer_modal(palette, cx));
    } else if self.app.tutorial_step() == Some(TutorialStep::Completed) {
      app = app.child(self.render_tutorial_completion_modal(palette, cx));
    } else if let Some(step) = self.app.tutorial_step()
      && step != TutorialStep::Independent
      && !self.app.hint_menu_open()
      && self.app.transition.is_none()
      && matches!(self.app.screen, Screen::Playing)
    {
      app = app.child(self.render_tutorial_overlay(
        palette,
        step,
        raw_viewport,
        top_pad,
        bottom_inset() + 8.0,
        cx,
      ));
    }

    if self.confirm_exit_mission {
      app = app.child(self.render_exit_mission_modal(palette, cx));
    } else if self.confirm_stats_reset {
      app = app.child(self.render_stats_reset_modal(palette, cx));
    } else if self
      .profile_form
      .as_ref()
      .is_some_and(|form| form.show_restore_form)
    {
      app = app.child(self.render_restore_modal(palette, effective_bottom, cx));
    } else if self
      .profile_form
      .as_ref()
      .is_some_and(|form| form.show_rename_form)
    {
      app = app.child(self.render_rename_modal(palette, effective_bottom, cx));
    } else if self.daily_done_modal {
      app = app.child(self.render_daily_done_modal(palette, cx));
    }

    if self.dev_screen.open {
      app = app.child(skyshield_components::dev_screen::render_dev_screen(
        &self.dev_screen,
        palette,
        top_pad,
        bottom + 16.0,
        left,
        right,
        cx,
        |this, _, cx| {
          this.dev_screen.close();
          cx.notify();
        },
        |this, _, cx| {
          this.dev_screen.close();
          this.daily_done_modal = false;
          this.app.transition = None;
          this.app.screen = Screen::Splash;
          this.splash_frame = None;
          cx.notify();
        },
        |this| &mut this.toasts,
        |this| &mut this.dev_screen,
      ));
    }

    let visible_toasts = self.toasts.visible();
    if !visible_toasts.is_empty() {
      let mut stack = div()
        .w_full()
        .max_w(px(340.0))
        .flex()
        .flex_col()
        .gap(px(8.0));
      for item in visible_toasts {
        let id = item.id;
        let card = skyshield_components::toast::toast_card(
          item,
          palette,
          now,
          reduced_motion,
          cx.listener(move |this, _, _, cx| {
            let now = Instant::now();
            this
              .toasts
              .dismiss(id, now, this.app.settings.reduced_motion);
            cx.notify();
          }),
        );
        stack = stack.child(card);
      }
      app = app.child(
        div()
          .absolute()
          .top(px(top_pad + 48.0))
          .left(px(12.0 + left))
          .right(px(12.0 + right))
          .flex()
          .flex_col()
          .items_center()
          .child(stack),
      );
    }

    app
  }
}

fn mobile_icon(name: IconName) -> Icon {
  // The mobile hosts don't register GPUI Kit's icon asset source.
  let svg = MobileIconAssets
    .load(&name.path())
    .expect("embedded icon loads")
    .expect("embedded icon exists");
  Icon::default().data(&svg)
}

// Content leaves during the first 60% of the transition.
fn content_out_anim() -> gpui::Animation {
  content_out_anim_for(TRANSITION_DURATION)
}

fn content_out_anim_for(duration: std::time::Duration) -> gpui::Animation {
  gpui::Animation::new(duration).with_easing(skyshield_components::gui_theme::content_out_progress)
}

fn content_in_anim() -> gpui::Animation {
  content_in_anim_for(TRANSITION_DURATION)
}

fn content_in_anim_for(duration: std::time::Duration) -> gpui::Animation {
  gpui::Animation::new(duration).with_easing(skyshield_components::gui_theme::content_in_progress)
}

fn ease_in_out(d: f32) -> f32 {
  if d < 0.5 {
    2.0 * d * d
  } else {
    let x = -2.0 * d + 2.0;
    1.0 - x * x * 0.5
  }
}

#[cfg(all(test, feature = "test-support"))]
#[gpui::test]
fn reduced_motion_displays_splash_then_starts_gameplay(cx: &mut gpui::TestAppContext) {
  cx.update(|cx| {
    gpui_kit::init(cx);
    Theme::change(ThemeMode::Light, None, cx);
    cx.set_reduce_motion(true);
  });
  let (game, cx) = cx.add_window_view(|window, cx| {
    let mut app = AppState::with_paths(Screen::Splash, None, None);
    app.settings.tutorial_completed = true;
    MobileSkyShield::with_app(app, window, cx)
  });
  cx.update(|window, cx| {
    let _ = window.draw(cx);
    assert!(matches!(game.read(cx).app.screen, Screen::Splash));
    assert!(window.simulate_next_frame(cx) > 0);
    let _ = window.draw(cx);
    assert!(matches!(game.read(cx).app.screen, Screen::Menu { .. }));

    game.update(cx, |game, cx| game.start_game(Level::Medium, cx));
    let _ = window.draw(cx);
    assert!(matches!(game.read(cx).app.screen, Screen::Playing));
    assert!(!game.read(cx).app.accepts_guesses());
    assert!(window.simulate_next_frame(cx) > 0);
    let _ = window.draw(cx);
    assert!(matches!(game.read(cx).app.screen, Screen::Playing));
    assert!(game.read(cx).app.accepts_guesses());

    for target in 0..3 {
      game.update(cx, |game, cx| {
        let mission = game.app.mission().unwrap();
        assert_eq!(mission.target_index(), target);
        assert!(game.guess(mission.round().secret, cx));
      });
      let _ = window.draw(cx);
    }
    assert_eq!(game.read(cx).app.outcome(), Some(Outcome::Won));
  });
}

#[cfg(all(test, feature = "test-support"))]
mod tests;
