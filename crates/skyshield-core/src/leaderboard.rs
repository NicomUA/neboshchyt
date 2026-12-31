use std::path::{Path, PathBuf};

use rand::RngExt;
use serde::{Deserialize, Serialize};

use crate::game::Level;

pub const DEFAULT_LEADERBOARD_BASE_URL: &str =
  "https://skyshield-leaderboard.nicom-aae.workers.dev";

/// Override the default HTTPS leaderboard Worker base URL at build time with
/// `SKYSHIELD_LEADERBOARD_URL` (without trailing slash).
pub const LEADERBOARD_BASE_URL: &str = match option_env!("SKYSHIELD_LEADERBOARD_URL") {
  Some(url) => {
    if url.is_empty() {
      DEFAULT_LEADERBOARD_BASE_URL
    } else {
      url
    }
  }
  None => DEFAULT_LEADERBOARD_BASE_URL,
};

const MAX_SUBMITTED_HISTORY: usize = 200;

pub const CALLSIGN_MIN_LEN: usize = 3;
pub const CALLSIGN_MAX_LEN: usize = 24;

const CALLSIGN_PREFIXES: &[&str] = &[
  "FALCON", "SHIELD", "RADAR", "KESTREL", "VECTOR", "APEX", "SONAR", "HAWK", "ORBIT", "PULSE",
  "VIPER", "COMET",
];

pub fn is_valid_callsign_len(callsign: &str) -> bool {
  let len = callsign.trim().chars().count();
  (CALLSIGN_MIN_LEN..=CALLSIGN_MAX_LEN).contains(&len)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LeaderboardPeriod {
  #[default]
  All,
  Week,
}

impl LeaderboardPeriod {
  pub const fn as_str(self) -> &'static str {
    match self {
      Self::All => "all",
      Self::Week => "week",
    }
  }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerProfile {
  pub player_code: String,
  pub callsign: String,
  pub recovery_key: String,
  #[serde(default)]
  pub rank_all: Option<i64>,
  #[serde(default)]
  pub rank_week: Option<i64>,
  #[serde(default)]
  pub hits_total: Option<i64>,
  #[serde(default)]
  pub submitted_missions: Vec<String>,
}

impl PlayerProfile {
  pub fn mark_submitted(&mut self, mission_id: &str) {
    if self.submitted_missions.iter().any(|id| id == mission_id) {
      return;
    }
    self.submitted_missions.push(mission_id.to_owned());
    if self.submitted_missions.len() > MAX_SUBMITTED_HISTORY {
      let overflow = self.submitted_missions.len() - MAX_SUBMITTED_HISTORY;
      self.submitted_missions.drain(0..overflow);
    }
  }

  pub fn has_submitted(&self, mission_id: &str) -> bool {
    self.submitted_missions.iter().any(|id| id == mission_id)
  }

  pub fn apply_submit_result(&mut self, response: &SubmitResponse) {
    self.rank_all = Some(response.rank_all);
    self.rank_week = Some(response.rank_week);
    self.hits_total = Some(response.hits_total);
  }

  /// Updates the stored rank (and total hits for `All`) and returns the new
  /// rank when the player moved up.
  pub fn update_rank(&mut self, period: LeaderboardPeriod, rank: i64, hits: i64) -> Option<i64> {
    let prev = match period {
      LeaderboardPeriod::All => {
        let prev = self.rank_all;
        self.rank_all = Some(rank);
        self.hits_total = Some(hits);
        prev
      }
      LeaderboardPeriod::Week => {
        let prev = self.rank_week;
        self.rank_week = Some(rank);
        prev
      }
    };
    rank_improved(prev, rank)
  }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct RegisterResponse {
  pub player_code: String,
  pub callsign: String,
  pub recovery_key: String,
  pub hits_total: i64,
  pub victories_total: i64,
  pub missions_completed: i64,
  #[serde(default)]
  pub achievements: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SubmitRequest {
  pub player_code: String,
  pub level: String,
  pub hits: u32,
  pub won: bool,
  pub achievements: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct SubmitResponse {
  pub rank_all: i64,
  pub rank_week: i64,
  pub hits_total: i64,
  pub hits_week: i64,
  pub duplicate: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct ProfileSnapshot {
  pub player_code: String,
  pub callsign: String,
  pub hits_total: i64,
  pub victories_total: i64,
  pub missions_completed: i64,
  #[serde(default)]
  pub achievements: Vec<String>,
  pub rank_all: i64,
  pub rank_week: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct LeaderboardEntry {
  pub rank: i64,
  pub callsign: String,
  pub hits: i64,
  pub is_me: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct MyEntry {
  pub rank: i64,
  pub callsign: String,
  pub hits: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct LeaderboardResponse {
  pub period: String,
  pub top: Vec<LeaderboardEntry>,
  pub me: Option<MyEntry>,
}

pub fn base_url() -> Option<&'static str> {
  let trimmed = LEADERBOARD_BASE_URL.trim().trim_end_matches('/');
  (!trimmed.is_empty()).then_some(trimmed)
}

pub fn level_api_key(level: Level) -> &'static str {
  match level {
    Level::Easy => "easy",
    Level::Medium => "medium",
    Level::Hard => "hard",
    Level::Extreme => "extreme",
  }
}

/// Returns the new rank when the player moves up (lower numeric rank).
pub fn rank_improved(previous: Option<i64>, current: i64) -> Option<i64> {
  match previous {
    Some(prev) if current < prev => Some(current),
    _ => None,
  }
}

pub fn generate_callsign() -> String {
  let mut rng = rand::rng();
  let prefix = CALLSIGN_PREFIXES[rng.random_range(0..CALLSIGN_PREFIXES.len())];
  let suffix: u16 = rng.random_range(10..1000);
  format!("{prefix}-{suffix}")
}

pub fn new_idempotency_key() -> String {
  let mut bytes = [0u8; 16];
  rand::rng().fill(&mut bytes);
  bytes[6] = (bytes[6] & 0x0f) | 0x40;
  bytes[8] = (bytes[8] & 0x3f) | 0x80;
  format!(
    "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
    bytes[0],
    bytes[1],
    bytes[2],
    bytes[3],
    bytes[4],
    bytes[5],
    bytes[6],
    bytes[7],
    bytes[8],
    bytes[9],
    bytes[10],
    bytes[11],
    bytes[12],
    bytes[13],
    bytes[14],
    bytes[15]
  )
}

pub fn profile_path() -> Option<PathBuf> {
  Some(crate::settings::data_dir("skyshield-game")?.join("profile.json"))
}

pub fn path_for_stats(stats_path: &Path) -> PathBuf {
  stats_path.with_file_name("profile.json")
}

pub fn load_profile(path: &Path) -> Option<PlayerProfile> {
  std::fs::read_to_string(path)
    .ok()
    .and_then(|raw| serde_json::from_str(&raw).ok())
}

pub fn save_profile(path: &Path, profile: &PlayerProfile) {
  crate::settings::write_json_reset(path, profile);
}

pub fn delete_profile(path: &Path) {
  let _ = std::fs::remove_file(path);
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn generated_callsign_is_valid_format() {
    let name = generate_callsign();
    let (prefix, suffix) = name.split_once('-').expect("dash separator");
    assert!(CALLSIGN_PREFIXES.contains(&prefix));
    assert!((10..1000).contains(&suffix.parse::<u16>().expect("numeric suffix")));
    assert!(is_valid_callsign_len(&name));
  }

  #[test]
  fn callsign_length_validation_checks_trimmed_char_count() {
    assert!(!is_valid_callsign_len(""));
    assert!(!is_valid_callsign_len("  ab  "));
    assert!(is_valid_callsign_len("  abc  "));
    assert!(is_valid_callsign_len("абв"));
    assert!(is_valid_callsign_len(&"a".repeat(CALLSIGN_MAX_LEN)));
    assert!(!is_valid_callsign_len(&"a".repeat(CALLSIGN_MAX_LEN + 1)));
  }

  #[test]
  fn idempotency_key_is_uuid_v4() {
    let key = new_idempotency_key();
    assert_eq!(key.len(), 36);
    assert_eq!(key.as_bytes()[14], b'4');
    assert!(matches!(key.as_bytes()[19], b'8' | b'9' | b'a' | b'b'));
  }

  fn test_profile() -> PlayerProfile {
    PlayerProfile {
      player_code: "P-123456".into(),
      callsign: "FALCON-10".into(),
      recovery_key: "AAAA-BBBB-CCCC-DDDD".into(),
      rank_all: None,
      rank_week: None,
      hits_total: None,
      submitted_missions: Vec::new(),
    }
  }

  #[test]
  fn submitted_history_deduplicates_and_caps() {
    let mut profile = test_profile();
    profile.mark_submitted("m-1");
    profile.mark_submitted("m-1");
    assert_eq!(profile.submitted_missions.len(), 1);
    assert!(profile.has_submitted("m-1"));
    for i in 0..(MAX_SUBMITTED_HISTORY + 10) {
      profile.mark_submitted(&format!("extra-{i}"));
    }
    assert_eq!(profile.submitted_missions.len(), MAX_SUBMITTED_HISTORY);
    assert!(!profile.has_submitted("m-1"));
  }

  #[test]
  fn rank_improved_returns_new_rank_when_position_improves() {
    assert_eq!(rank_improved(Some(5), 3), Some(3));
  }

  #[test]
  fn rank_improved_returns_none_when_position_unchanged() {
    assert_eq!(rank_improved(Some(3), 3), None);
  }

  #[test]
  fn rank_improved_returns_none_when_position_worsens() {
    assert_eq!(rank_improved(Some(3), 5), None);
  }

  #[test]
  fn rank_improved_returns_none_without_previous_rank() {
    assert_eq!(rank_improved(None, 3), None);
  }

  #[test]
  fn update_rank_reports_improvement_for_all_and_updates_hits() {
    let mut profile = test_profile();
    profile.rank_all = Some(10);
    assert_eq!(profile.update_rank(LeaderboardPeriod::All, 4, 42), Some(4));
    assert_eq!(profile.rank_all, Some(4));
    assert_eq!(profile.hits_total, Some(42));
  }

  #[test]
  fn update_rank_reports_improvement_for_week_without_overwriting_hits_total() {
    let mut profile = test_profile();
    profile.rank_week = Some(8);
    profile.hits_total = Some(100);
    assert_eq!(profile.update_rank(LeaderboardPeriod::Week, 2, 15), Some(2));
    assert_eq!(profile.rank_week, Some(2));
    assert_eq!(profile.hits_total, Some(100));
  }

  #[test]
  fn update_rank_returns_none_when_unchanged_or_worsened() {
    let mut profile = test_profile();
    profile.rank_all = Some(5);
    assert_eq!(profile.update_rank(LeaderboardPeriod::All, 5, 20), None);
    assert_eq!(profile.rank_all, Some(5));
    assert_eq!(profile.update_rank(LeaderboardPeriod::All, 7, 20), None);
    assert_eq!(profile.rank_all, Some(7));
  }

  #[test]
  fn update_rank_sets_initial_rank_without_reporting_improvement() {
    let mut profile = test_profile();
    assert_eq!(profile.update_rank(LeaderboardPeriod::All, 3, 12), None);
    assert_eq!(profile.rank_all, Some(3));
    assert_eq!(profile.hits_total, Some(12));
  }
}
