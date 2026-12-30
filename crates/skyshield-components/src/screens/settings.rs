use crate::controls::select::{LanguageIconStyle, LanguageOption, SelectOption, language_options};
use gpui::{AppContext as _, Context, Entity, Window};
use gpui_kit::base::slider::SliderState;
use gpui_kit::component::{
  IndexPath,
  select::{SelectEvent, SelectState},
};
use skyshield_core::{
  app::{AppState, CustomField, Screen},
  game::{
    Level, Step,
    mission::{MissionConfig, Movement},
  },
  settings::{AmbientTrack, ambient_track_label},
};
use skyshield_locales::Lang;

pub type LanguagePicker = SelectState<Vec<LanguageOption>>;
pub type AmbientTrackPicker = SelectState<Vec<SelectOption<AmbientTrack>>>;
pub type MovementPicker = SelectState<Vec<SelectOption<Movement>>>;

const MOVEMENT_CHOICES: [Movement; 4] = [
  Movement::Still,
  Movement::Slow,
  Movement::OnMiss,
  Movement::Continuous,
];

pub fn language_picker<V: 'static>(
  language: Option<Lang>,
  icon_style: LanguageIconStyle,
  window: &mut Window,
  cx: &mut Context<V>,
  on_change: impl Fn(&mut V, Option<Lang>, &mut Context<V>) + 'static,
) -> Entity<LanguagePicker> {
  let options = language_options(icon_style);
  let selected = options
    .iter()
    .position(|option| option.language() == language)
    .map(IndexPath::new);
  let picker = cx.new(|cx| SelectState::new(options, selected, window, cx));
  cx.subscribe(&picker, move |this, _, event, cx| {
    if let SelectEvent::Confirm(Some(language)) = event {
      on_change(this, *language, cx);
    }
  })
  .detach();
  picker
}

pub fn ambient_track_picker<V: 'static>(
  track: AmbientTrack,
  window: &mut Window,
  cx: &mut Context<V>,
  on_change: impl Fn(&mut V, AmbientTrack, &mut Context<V>) + 'static,
) -> Entity<AmbientTrackPicker> {
  let options: Vec<_> = AmbientTrack::ALL
    .into_iter()
    .map(|track| SelectOption::new(track, ambient_track_label(track)))
    .collect();
  let selected = AmbientTrack::ALL
    .iter()
    .position(|option| *option == track)
    .map(IndexPath::new);
  let picker = cx.new(|cx| SelectState::new(options, selected, window, cx));
  cx.subscribe(&picker, move |this, _, event, cx| {
    if let SelectEvent::Confirm(Some(track)) = event {
      on_change(this, *track, cx);
    }
  })
  .detach();
  picker
}

pub fn movement_picker<V: 'static>(
  config: MissionConfig,
  window: &mut Window,
  cx: &mut Context<V>,
  mut app_mut: impl FnMut(&mut V) -> &mut AppState + 'static,
) -> Entity<MovementPicker> {
  let options: Vec<_> = MOVEMENT_CHOICES
    .into_iter()
    .map(|movement| {
      let label = CustomField::Movement.value(MissionConfig { movement, ..config });
      SelectOption::new(movement, label)
    })
    .collect();
  let selected = MOVEMENT_CHOICES
    .iter()
    .position(|movement| *movement == config.movement)
    .map(IndexPath::new);
  let picker = cx.new(|cx| SelectState::new(options, selected, window, cx));
  cx.subscribe(&picker, move |this, _, event, cx| {
    if let SelectEvent::Confirm(Some(movement)) = event {
      let movement = *movement;
      let app = app_mut(this);
      for _ in 0..MOVEMENT_CHOICES.len() {
        if !matches!(app.screen, Screen::CustomSetup(current) if current.movement != movement) {
          break;
        }
        app.step_custom(CustomField::Movement, Step::Up);
      }
      cx.notify();
    }
  })
  .detach();
  picker
}

pub fn volume_sliders<V: 'static>(
  app: &AppState,
  cx: &mut Context<V>,
  on_change: impl Fn(&mut V, bool, u8, &mut Context<V>) + Copy + 'static,
) -> [Entity<SliderState>; 2] {
  [
    (true, app.settings.music_volume),
    (false, app.settings.effects_volume),
  ]
  .map(|(music, volume)| {
    let state = cx.new(|_| {
      SliderState::new()
        .step(10.0)
        .default_value(f32::from(volume.min(100)))
    });
    cx.observe(&state, move |this, state, cx| {
      let volume = state.read(cx).value().end() as u8;
      on_change(this, music, volume, cx);
    })
    .detach();
    state
  })
}

pub fn time_slider<V: 'static>(
  seconds: u64,
  cx: &mut Context<V>,
  on_change: impl Fn(&mut V, Option<u64>, &mut Context<V>) + 'static,
) -> Entity<SliderState> {
  let state = cx.new(|_| {
    SliderState::new()
      .max(600.0)
      .step(5.0)
      .default_value(seconds.min(600) as f32)
  });
  cx.observe(&state, move |this, state, cx| {
    let seconds = state.read(cx).value().end() as u64;
    on_change(this, (seconds > 0).then_some(seconds), cx);
  })
  .detach();
  state
}

pub fn custom_config(app: &AppState) -> MissionConfig {
  match &app.screen {
    Screen::CustomSetup(config) => *config,
    _ => match app.transition.as_ref().map(|transition| &transition.target) {
      Some(Screen::CustomSetup(config)) => *config,
      _ => MissionConfig {
        movement: Movement::Still,
        ..MissionConfig::preset(Level::Easy)
      },
    },
  }
}

#[cfg(test)]
mod tests;
