use skyshield_core::{
  app::{AppState, Screen},
  game::{
    Level,
    mission::{MissionConfig, Movement},
  },
};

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
