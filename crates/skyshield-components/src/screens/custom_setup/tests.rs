use super::*;
use skyshield_core::game::{Level, mission::Movement};
use std::time::Duration;

fn sample_config() -> MissionConfig {
  MissionConfig {
    level: None,
    min: 1,
    max: 50,
    target_count: 3,
    attempt_budget: Some(15),
    movement: Movement::Continuous,
    time_limit: Some(Duration::from_secs(37)),
    assault: false,
  }
}

#[test]
fn custom_mission_code_is_deterministic_and_round_trips() {
  let config = sample_config();
  let code_a = custom_mission_code(config);
  let code_b = custom_mission_code(config);
  assert_eq!(code_a, code_b);
  let (decoded, _) = skyshield_core::game::daily::decode_mission_code(&code_a).unwrap();
  assert_eq!(
    decoded.level.map(Level::stat_key),
    config.level.map(Level::stat_key)
  );
  assert_eq!(decoded.min, config.min);
  assert_eq!(decoded.max, config.max);
  assert_eq!(decoded.target_count, config.target_count);
  assert_eq!(decoded.attempt_budget, config.attempt_budget);
  assert_eq!(decoded.movement, config.movement);
  assert_eq!(decoded.time_limit, config.time_limit);
}

#[test]
fn custom_mission_code_changes_when_parameters_change() {
  let config = sample_config();
  let mut modified = config;
  modified.max = config.max.saturating_add(10);
  assert_ne!(custom_mission_code(config), custom_mission_code(modified));
}
