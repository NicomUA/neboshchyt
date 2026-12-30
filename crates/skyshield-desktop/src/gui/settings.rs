use gpui_kit::base::slider::SliderState;
use gpui_kit::component::Disableable;
use gpui_kit::prelude::FluentBuilder;

use skyshield_components::controls::{
  button::{BackButtonVariant, back_button, tutorial_button},
  choice_card::radio_card,
  layout::{field_row, section_label, setting_row},
  segmented::{SegmentedControl, segment_button},
  select::{LanguageIconStyle, SelectStyle, select},
  slider::slider_control_layout,
  switch::switch_row,
};

use super::*;
use skyshield_components::screens::settings as shared_settings;
use skyshield_core::settings::ambient_track_label;

pub(super) use shared_settings::{
  AmbientTrackPicker, LanguagePicker, MovementPicker, custom_config,
};

impl SkyShieldApp {
  pub(super) fn language_picker(
    language: Option<Lang>,
    window: &mut Window,
    cx: &mut Context<Self>,
  ) -> Entity<LanguagePicker> {
    shared_settings::language_picker(
      language,
      LanguageIconStyle::Native,
      window,
      cx,
      |this, lang, cx| this.set_language(lang, cx),
    )
  }

  pub(super) fn ambient_track_picker(
    track: skyshield_core::settings::AmbientTrack,
    window: &mut Window,
    cx: &mut Context<Self>,
  ) -> Entity<AmbientTrackPicker> {
    shared_settings::ambient_track_picker(track, window, cx, |this, track, cx| {
      this.app.set_ambient_track(track);
      cx.notify();
    })
  }

  pub(super) fn movement_picker(
    config: MissionConfig,
    window: &mut Window,
    cx: &mut Context<Self>,
  ) -> Entity<MovementPicker> {
    shared_settings::movement_picker(config, window, cx, |this| &mut this.app)
  }

  pub(super) fn volume_sliders(app: &AppState, cx: &mut Context<Self>) -> [Entity<SliderState>; 2] {
    shared_settings::volume_sliders(app, cx, |this, music, volume, cx| {
      this.app.set_audio_volume(music, volume);
      cx.notify();
    })
  }

  pub(super) fn time_slider(seconds: u64, cx: &mut Context<Self>) -> Entity<SliderState> {
    shared_settings::time_slider(seconds, cx, |this, limit, cx| {
      this.app.set_custom_time_limit(limit);
      cx.notify();
    })
  }

  pub(super) fn render_settings(
    &self,
    available: (f32, f32),
    palette: GuiPalette,
    cx: &mut Context<Self>,
  ) -> AnyElement {
    let wide = mission_assets::wide_layout(available.0, available.1);
    let control_height = 46.0;
    let language_label = t!("settings.language").to_string();
    let language_row = div()
      .flex()
      .flex_col()
      .gap(px(6.0))
      .child(section_label(language_label.clone(), palette))
      .child(
        div()
          .w_full()
          .min_w(px(0.0))
          .h(px(control_height))
          .child(select(
            &self.language_picker,
            "language-picker",
            language_label,
            SelectStyle::new(palette, control_height),
          )),
      );

    let theme_grid = div()
      .flex()
      .flex_col()
      .gap(px(10.0))
      .pt(px(12.0))
      .border_t_1()
      .border_color(rgba(border_subtle(palette.muted)))
      .child(section_label(t!("settings.theme").to_string(), palette))
      .children(THEME_OPTIONS.chunks(2).map(|row| {
        div()
          .flex()
          .gap(px(8.0))
          .children(row.iter().copied().map(|(theme, key)| {
            let selected = self.app.settings.theme.unwrap_or_default() == theme;
            radio_card(
              key.to_owned(),
              theme,
              t!(key).to_string(),
              selected,
              palette,
              true,
            )
            .on_click(cx.listener(move |this, _, _, cx| this.set_theme(theme, cx)))
          }))
      }));

    let appearance_index = APPEARANCE_OPTIONS
      .iter()
      .position(|(appearance, _)| self.app.settings.appearance == *appearance)
      .unwrap_or_default();
    let appearance_switcher = SegmentedControl::new(
      "appearance-switcher",
      appearance_index,
      palette,
      self.app.settings.reduced_motion,
    )
    .buttons(APPEARANCE_OPTIONS.map(|(appearance, key)| {
      let selected = self.app.settings.appearance == appearance;
      segment_button(key, t!(key).to_string(), selected, palette)
        .on_click(
          cx.listener(move |this, _, window, cx| this.set_appearance(appearance, window, cx)),
        )
        .into_any_element()
    }));

    let current_track = self.app.settings.ambient_track;
    let ambient_track_row = field_row(palette)
      .child(
        div()
          .flex_1()
          .min_w(px(0.0))
          .text_size(px(15.0))
          .text_color(rgb(palette.foreground))
          .child(t!("settings.ambient_track").to_string()),
      )
      .child(div().w(px(170.0)).flex_none().child(select(
        &self.ambient_track_picker,
        "settings-ambient-track",
        format!(
          "{}: {}",
          t!("settings.ambient_track"),
          ambient_track_label(current_track)
        ),
        SelectStyle::new(palette, 44.0).disabled(
          self.app.audio_availability() == skyshield_core::audio::Availability::Unavailable,
        ),
      )));
    let mut ambient_track_row = Some(ambient_track_row);

    let back = back_button(
      "settings-back",
      t!("common.back").to_string(),
      palette,
      BackButtonVariant::Icon,
      cx,
    )
    .cursor_pointer()
    .on_click(cx.listener(|this, _, window, cx| {
      this.close_settings(window, cx);
    }));

    let tutorial = tutorial_button(
      "settings-restart-tutorial",
      t!("settings.start_tutorial").to_string(),
      palette,
    )
    .cursor_pointer()
    .on_click(cx.listener(|this, _, window, cx| this.launch_tutorial(window, cx)));

    panel_scroll("settings-scroll")
      .child(
        panel_column()
          .when(wide, |column| {
            column.max_w(px(mission_assets::WIDE_CONTENT_WIDTH))
          })
          .child(panel_heading(palette, t!("settings.title").to_string(), back).child(tutorial))
          .child(
            div()
              .w_full()
              .flex()
              .when(!wide, |layout| layout.flex_col())
              .gap(px(mission_assets::WIDE_GAP))
              .child(
                div()
                  .id("settings-left-column")
                  .when(wide, |column| column.flex_1().min_w_0())
                  .flex()
                  .flex_col()
                  .gap(px(12.0))
                  .child(language_row)
                  .child(appearance_switcher)
                  .child(theme_grid),
              )
              .child(
                div()
                  .id("settings-right-column")
                  .when(wide, |column| column.flex_1().min_w_0())
                  .flex()
                  .flex_col()
                  .gap(px(12.0))
                  .child(
                    div()
                      .flex()
                      .flex_col()
                      .gap(px(6.0))
                      .child(section_label(t!("settings.sound").to_string(), palette))
                      .child(div().flex().flex_col().children({
                        let mut rows = Vec::new();
                        for (id, enabled) in [
                          ("settings.ambient_sound", self.app.settings.ambient_sound),
                          ("settings.sound_effects", self.app.settings.audio_enabled),
                        ] {
                          use skyshield_core::audio::Availability;

                          let music = id == "settings.ambient_sound";
                          let label = t!(id).to_string();
                          let suffix = match self.app.audio_availability() {
                            Availability::Checking => Some("settings.audio_checking"),
                            Availability::Unavailable => Some("settings.audio_unavailable"),
                            _ => None,
                          };
                          let switch_label = suffix
                            .map_or_else(|| label.clone(), |key| format!("{label} · {}", t!(key)));
                          let toggle = switch_row(
                            id,
                            String::new(),
                            enabled && suffix.is_none(),
                            palette,
                            self.app.settings.reduced_motion,
                            cx,
                          )
                          .accessibility_label(switch_label.clone())
                          .disabled(suffix.is_some())
                          .when(suffix.is_none(), |toggle| toggle.cursor_pointer())
                          .on_click(cx.listener(
                            move |this, _, _, cx| {
                              this.app.toggle_audio_setting(music);
                              cx.notify();
                            },
                          ));

                          rows.push(
                            setting_row(palette)
                              .py(px(6.0))
                              .child(slider_control_layout(
                                super::volume::volume_control(
                                  &self.volume_sliders[usize::from(!music)],
                                  switch_label,
                                  enabled,
                                  suffix.is_none(),
                                  palette,
                                  cx,
                                ),
                                toggle.w(px(48.0)).flex_none(),
                                40.0,
                              )),
                          );
                          if music && let Some(picker) = ambient_track_row.take() {
                            rows.push(picker);
                          }
                        }
                        rows
                      })),
                  )
                  .child({
                    let label = t!("settings.reduced_motion").to_string();
                    let enabled = self.app.settings.reduced_motion;
                    let toggle = switch_row(
                      "settings.reduced_motion",
                      label.clone(),
                      enabled,
                      palette,
                      enabled,
                      cx,
                    )
                    .accessibility_label(label)
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                      this.app.settings.reduced_motion = !enabled;
                      this.app.persist_settings();
                      cx.notify();
                    }));
                    setting_row(palette).child(toggle)
                  }),
              ),
          ),
      )
      .into_any_element()
  }
}

pub(super) fn panel_scroll(id: &'static str) -> gpui::Stateful<gpui::Div> {
  div()
    .id(id)
    .w_full()
    .flex_1()
    .min_h(px(0.0))
    .overflow_y_scroll()
    .flex()
    .flex_col()
    .items_center()
    .px(px(12.0))
    .pt(px(16.0))
    .pb(px(16.0))
}

pub(super) use skyshield_components::screens::panels::{panel_column, panel_heading};
