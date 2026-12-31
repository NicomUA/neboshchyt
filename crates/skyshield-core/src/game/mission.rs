use super::{CUSTOM_KEY, GameState, GuessResult, Level};
use rand::{RngExt, SeedableRng, rngs::StdRng, seq::index::sample};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const TARGET_MODELS: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShareDot {
  Hit,
  Hot,
  Warm,
  Cold,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Movement {
  Still,
  Slow,
  OnMiss,
  Continuous,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MissionConfig {
  pub level: Option<Level>,
  pub min: u8,
  pub max: u8,
  pub target_count: usize,
  pub attempt_budget: Option<usize>,
  pub movement: Movement,
  pub time_limit: Option<Duration>,
  pub assault: bool,
}

impl MissionConfig {
  pub fn preset(level: Level) -> Self {
    let (target_count, attempt_budget, movement, time_limit) = match level {
      Level::Easy => (1, None, Movement::Still, None),
      Level::Medium => (3, Some(24), Movement::Slow, Some(Duration::from_secs(180))),
      Level::Hard => (
        5,
        Some(15),
        Movement::OnMiss,
        Some(Duration::from_secs(120)),
      ),
      Level::Extreme => (
        10,
        Some(30),
        Movement::Continuous,
        Some(Duration::from_secs(120)),
      ),
    };
    Self {
      level: Some(level),
      min: level.min(),
      max: level.max(),
      target_count,
      attempt_budget,
      movement,
      time_limit,
      assault: false,
    }
  }

  pub fn assault() -> Self {
    Self {
      level: None,
      min: 1,
      max: 100,
      target_count: 3,
      attempt_budget: None,
      movement: Movement::OnMiss,
      time_limit: None,
      assault: true,
    }
  }

  pub fn stat_key(self) -> &'static str {
    if self.assault {
      "Assault"
    } else {
      self.level.map_or(CUSTOM_KEY, Level::stat_key)
    }
  }
}

#[derive(Clone, Copy)]
pub struct MissionLimits {
  pub max_targets: usize,
  pub damage_variants: usize,
}

impl Default for MissionLimits {
  fn default() -> Self {
    Self::bundled()
  }
}

impl MissionLimits {
  pub fn bundled() -> Self {
    static LIMITS: std::sync::OnceLock<MissionLimits> = std::sync::OnceLock::new();
    *LIMITS.get_or_init(|| {
      let manifest: serde_json::Value =
        serde_json::from_str(include_str!("../../assets/neboshchyt/manifest.json"))
          .unwrap_or_default();
      let damage_variants = manifest["targets"]["damage"].as_array().map_or(0, Vec::len);
      let max_targets = manifest["max_custom_targets"]
        .as_u64()
        .and_then(|limit| usize::try_from(limit).ok())
        .unwrap_or(damage_variants);
      Self {
        max_targets,
        damage_variants,
      }
    })
  }

  pub fn target_capacity(self) -> usize {
    self.max_targets.min(self.damage_variants)
  }
}

#[derive(Debug, PartialEq, Eq)]
pub enum ConfigError {
  Range,
  TargetCount,
  AttemptBudget,
  TimeLimit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Outcome {
  Won,
  AttemptsExhausted,
  TimeExpired,
  Impact,
  Abandoned,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
  Playing,
  HitFeedback,
  Finished(Outcome),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Feedback {
  Higher,
  Lower,
  Hit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MissionGuess {
  pub target_index: usize,
  pub number: u8,
  pub feedback: Feedback,
  pub penalty: bool,
}

#[derive(Clone)]
struct Target {
  secret: u8,
  model: usize,
  damage: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hint {
  Scan,
  Time,
  Shots,
  DeepScan,
  Resupply,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HintUnlocks {
  pub deep_scan: bool,
  pub resupply: bool,
  pub veteran_kit: bool,
}

impl HintUnlocks {
  pub fn from_achievements(achievements: &crate::achievements::Achievements) -> Self {
    use crate::achievements::AchievementId;
    Self {
      deep_scan: achievements.is_unlocked(AchievementId::TargetsDestroyed100),
      resupply: achievements.is_unlocked(AchievementId::VictoryStreak10),
      veteran_kit: achievements.is_unlocked(AchievementId::Victories100),
    }
  }
}

pub struct MissionState {
  id: u128,
  config: MissionConfig,
  targets: Vec<Target>,
  damage_deck: Vec<usize>,
  target_index: usize,
  round: GameState,
  history: Vec<MissionGuess>,
  attempts_spent: usize,
  phase: Phase,
  rng: StdRng,
  seed: u64,
  daily_day: Option<u64>,
  running_since: Option<Instant>,
  elapsed: Duration,
  tutorial: bool,
  hints_used: Vec<Hint>,
  deep_scan_active: bool,
  resupply_refund: usize,
  scanned_target: Option<usize>,
  boost_started: Option<Duration>,
  sector: Option<u8>,
}

pub fn assault_sector_range(sector: u8) -> (u8, u8) {
  match sector {
    4 => (76, 100),
    3 => (51, 75),
    2 => (26, 50),
    _ => (1, 25),
  }
}

impl MissionState {
  pub fn new(config: MissionConfig, limits: MissionLimits) -> Result<Self, ConfigError> {
    Self::seeded(
      config,
      limits,
      rand::random(),
      super::daily::compact_seed(rand::random()),
    )
  }

  /// Creates today's (or a given UTC day's) deterministic Daily Watch mission.
  pub fn daily(utc_day: u64, limits: MissionLimits) -> Result<Self, ConfigError> {
    let config = super::daily::daily_config(utc_day);
    let seed = super::daily::daily_seed(utc_day);
    let mut mission = Self::seeded(config, limits, rand::random(), seed)?;
    mission.daily_day = Some(utc_day);
    Ok(mission)
  }

  /// Decodes a shareable mission code and builds the corresponding mission state.
  pub fn from_code(code: &str, limits: MissionLimits) -> Result<Self, super::daily::CodeError> {
    let (config, seed) = super::daily::decode_mission_code(code)?;
    Self::seeded(config, limits, rand::random(), seed)
      .map_err(|_| super::daily::CodeError::InvalidConfig)
  }

  pub fn tutorial(config: MissionConfig, limits: MissionLimits) -> Result<Self, ConfigError> {
    let mut mission = Self::new(config, limits)?;
    mission.tutorial = true;
    mission.refresh_choices();
    Ok(mission)
  }

  pub fn seeded(
    config: MissionConfig,
    limits: MissionLimits,
    id: u128,
    seed: u64,
  ) -> Result<Self, ConfigError> {
    let seed = super::daily::compact_seed(seed);
    if config.min > config.max {
      return Err(ConfigError::Range);
    }
    if config.target_count == 0 || config.target_count > limits.target_capacity() {
      return Err(ConfigError::TargetCount);
    }
    if config.attempt_budget == Some(0) {
      return Err(ConfigError::AttemptBudget);
    }
    if config.time_limit == Some(Duration::ZERO) {
      return Err(ConfigError::TimeLimit);
    }
    let mut rng = StdRng::seed_from_u64(seed);
    let sector = config.assault.then_some(4u8);
    let (spawn_min, spawn_max) = sector.map_or((config.min, config.max), assault_sector_range);
    let secrets: Vec<u8> = (0..config.target_count)
      .map(|_| rng.random_range(spawn_min..=spawn_max))
      .collect();
    let mut round = GameState::with_secret(config.min, config.max, secrets[0], None);
    round.min_bound = spawn_min;
    round.max_bound = spawn_max;
    // The visual pool must not change candidate numbers for the same gameplay seed.
    let damage_deck = sample(
      &mut StdRng::seed_from_u64(seed ^ 1),
      limits.damage_variants,
      config.target_count,
    )
    .into_vec();
    let variants_per_model = limits.damage_variants.div_ceil(TARGET_MODELS).max(1);
    let targets: Vec<_> = secrets
      .into_iter()
      .zip(damage_deck.iter().rev())
      .map(|(secret, &id)| Target {
        secret,
        model: (id / variants_per_model).min(TARGET_MODELS - 1),
        damage: None,
      })
      .collect();
    let mut mission = Self {
      id,
      config,
      targets,
      damage_deck,
      target_index: 0,
      round,
      history: Vec::new(),
      attempts_spent: 0,
      phase: Phase::Playing,
      rng,
      seed,
      daily_day: None,
      running_since: None,
      elapsed: Duration::ZERO,
      tutorial: false,
      hints_used: Vec::new(),
      deep_scan_active: false,
      resupply_refund: 0,
      scanned_target: None,
      boost_started: None,
      sector,
    };
    mission.refresh_choices();
    Ok(mission)
  }

  pub fn sector(&self) -> Option<u8> {
    self.sector
  }

  pub fn sector_range(&self) -> Option<(u8, u8)> {
    self.sector.map(assault_sector_range)
  }

  pub fn id(&self) -> u128 {
    self.id
  }

  pub fn seed(&self) -> u64 {
    self.seed
  }

  pub fn daily_day(&self) -> Option<u64> {
    self.daily_day
  }

  pub fn is_daily(&self) -> bool {
    self.daily_day.is_some()
  }

  pub fn code(&self) -> String {
    super::daily::encode_mission_code(self.config, self.seed)
  }

  /// Spoiler-free proximity dot rows, one per target with its guess markers in order.
  pub fn share_dot_rows(&self) -> Vec<Vec<ShareDot>> {
    let span = f32::from(self.config.max.saturating_sub(self.config.min).max(1));
    let mut rows: Vec<Vec<ShareDot>> = Vec::new();
    let mut current_target = None;
    for guess in &self.history {
      if current_target != Some(guess.target_index) {
        rows.push(Vec::new());
        current_target = Some(guess.target_index);
      }
      let dot = if guess.feedback == Feedback::Hit {
        ShareDot::Hit
      } else {
        let secret = self
          .targets
          .get(guess.target_index)
          .map_or(guess.number, |target| target.secret);
        let diff = secret.abs_diff(guess.number);
        let ratio = f32::from(diff) / span;
        if diff <= 2 || ratio <= 0.05 {
          ShareDot::Hot
        } else if ratio <= 0.18 {
          ShareDot::Warm
        } else {
          ShareDot::Cold
        }
      };
      if let Some(row) = rows.last_mut() {
        row.push(dot);
      }
    }
    rows
  }

  /// Spoiler-free shareable report with proximity dots per target and mission code.
  pub fn share_report(&self, elapsed: Duration) -> String {
    use rust_i18n::t;
    let level_label = if self.config.assault {
      t!("level.assault").to_string()
    } else {
      self
        .config
        .level
        .map_or_else(|| t!("custom.title").to_string(), Level::label)
    };
    let header = match self.daily_day {
      Some(day) => t!(
        "share.daily_header",
        date = super::daily::format_date(day),
        level = level_label
      )
      .to_string(),
      None => t!("share.header", level = level_label).to_string(),
    };
    let secs = elapsed.as_secs();
    let time = format!("{}:{:02}", secs / 60, secs % 60);
    let attempts = self.attempt_budget().map_or_else(
      || self.attempts_spent.to_string(),
      |b| format!("{}/{}", self.attempts_spent, b),
    );
    let mut lines = Vec::new();
    lines.push(header);
    lines.push(
      t!(
        "share.summary",
        hits = self.hits(),
        total = self.config.target_count,
        attempts = attempts,
        time = time
      )
      .to_string(),
    );
    for row in self.share_dot_rows() {
      let line: String = row
        .into_iter()
        .map(|dot| match dot {
          ShareDot::Hit => '🟢',
          ShareDot::Hot => '🔴',
          ShareDot::Warm => '🟡',
          ShareDot::Cold => '🔵',
        })
        .collect();
      lines.push(line);
    }
    lines.push(t!("share.code_line", code = self.code()).to_string());
    lines.join("\n")
  }

  pub fn config(&self) -> MissionConfig {
    self.config
  }

  pub fn is_tutorial(&self) -> bool {
    self.tutorial
  }

  pub fn hint(&self) -> Option<Hint> {
    self.hints_used.first().copied()
  }

  pub fn hints_used(&self) -> &[Hint] {
    &self.hints_used
  }

  pub fn hints_remaining(&self, unlocks: HintUnlocks) -> usize {
    let limit: usize = if unlocks.veteran_kit { 2 } else { 1 };
    limit.saturating_sub(self.hints_used.len())
  }

  pub fn hint_available(&self, hint: Hint) -> bool {
    self.hint_available_with(hint, HintUnlocks::default())
  }

  pub fn hint_available_with(&self, hint: Hint, unlocks: HintUnlocks) -> bool {
    if self.hints_remaining(unlocks) == 0
      || self.hints_used.contains(&hint)
      || self.phase != Phase::Playing
    {
      return false;
    }
    if self.config.assault || (!self.tutorial && matches!(self.config.level, Some(Level::Easy))) {
      return false;
    }
    match hint {
      Hint::Scan => !self.deep_scan_active,
      Hint::Time => !self.tutorial && self.config.time_limit.is_some(),
      Hint::Shots => !self.tutorial && self.config.attempt_budget.is_some(),
      Hint::DeepScan => !self.tutorial && unlocks.deep_scan,
      Hint::Resupply => {
        !self.tutorial
          && unlocks.resupply
          && self.config.attempt_budget.is_some()
          && self.attempts_spent > 0
      }
    }
  }

  pub fn use_hint(&mut self, hint: Hint, now: Instant) -> bool {
    self.use_hint_with(hint, HintUnlocks::default(), now)
  }

  pub fn use_hint_with(&mut self, hint: Hint, unlocks: HintUnlocks, now: Instant) -> bool {
    if !self.hint_available_with(hint, unlocks) {
      return false;
    }
    self.hints_used.push(hint);
    match hint {
      Hint::Scan => {
        self.scanned_target = Some(self.target_index);
        self.boost_started = Some(self.elapsed(now));
      }
      Hint::DeepScan => {
        self.deep_scan_active = true;
        self.boost_started = Some(self.elapsed(now));
      }
      Hint::Resupply => {
        self.resupply_refund = self.attempts_spent;
      }
      Hint::Time | Hint::Shots => {}
    }
    true
  }

  pub fn radar_boosted(&self) -> bool {
    self.phase == Phase::Playing
      && (self.deep_scan_active || self.scanned_target == Some(self.target_index))
  }

  pub fn boost_started(&self) -> Option<Duration> {
    self.boost_started
  }

  pub fn phase(&self) -> Phase {
    self.phase
  }

  pub fn round(&self) -> &GameState {
    &self.round
  }

  pub fn target_index(&self) -> usize {
    self.target_index
  }

  pub fn damage_ids(&self) -> impl ExactSizeIterator<Item = Option<usize>> + '_ {
    self.targets.iter().map(|target| target.damage)
  }

  pub fn target_models(&self) -> impl ExactSizeIterator<Item = usize> + '_ {
    self.targets.iter().map(|target| target.model)
  }

  pub fn hits(&self) -> usize {
    self.damage_ids().flatten().count()
  }

  pub fn history(&self) -> &[MissionGuess] {
    &self.history
  }

  pub fn is_running(&self) -> bool {
    self.running_since.is_some()
  }

  pub fn attempts_spent(&self) -> usize {
    self.attempts_spent
  }

  pub fn attempt_budget(&self) -> Option<usize> {
    self.config.attempt_budget.map(|budget| {
      budget
        .saturating_add(usize::from(self.hints_used.contains(&Hint::Shots)) * 5)
        .saturating_add(self.resupply_refund)
    })
  }

  pub fn attempts_remaining(&self) -> Option<usize> {
    self
      .attempt_budget()
      .map(|budget| budget.saturating_sub(self.attempts_spent))
  }

  pub fn start(&mut self, now: Instant) {
    self.resume(now);
  }

  pub fn elapsed(&self, now: Instant) -> Duration {
    let running = self
      .running_since
      .map_or(Duration::ZERO, |start| now.saturating_duration_since(start));
    self.elapsed.saturating_add(running)
  }

  pub fn time_remaining(&self, now: Instant) -> Option<Duration> {
    self.config.time_limit.map(|limit| {
      limit
        .saturating_add(if self.hints_used.contains(&Hint::Time) {
          Duration::from_secs(30)
        } else {
          Duration::ZERO
        })
        .saturating_sub(self.elapsed(now))
    })
  }

  pub fn clock_seconds(&self, now: Instant) -> Option<u64> {
    if let Some(remaining) = self.time_remaining(now) {
      Some(remaining.as_secs() + u64::from(remaining.subsec_nanos() != 0))
    } else if matches!(self.config.level, Some(Level::Easy)) {
      Some(self.elapsed(now).as_secs())
    } else {
      None
    }
  }

  pub fn pause(&mut self, now: Instant) {
    self.tick(now);
    self.stop_clock(now);
  }

  pub fn resume(&mut self, now: Instant) {
    if matches!(self.phase, Phase::Playing | Phase::HitFeedback)
      && self.running_since.is_none()
      && self.hit_outcome().is_none()
    {
      self.running_since = Some(now);
    }
  }

  pub fn abandon(&mut self, now: Instant) {
    self.tick(now);
    if !matches!(self.phase, Phase::Finished(_)) {
      let outcome = self.hit_outcome().unwrap_or(Outcome::Abandoned);
      self.finish(outcome, now);
    }
  }

  pub fn tick(&mut self, now: Instant) {
    if matches!(self.phase, Phase::Playing | Phase::HitFeedback)
      && self.hit_outcome().is_none()
      && self.time_remaining(now) == Some(Duration::ZERO)
    {
      self.finish(Outcome::TimeExpired, now);
    }
  }

  pub fn guess(&mut self, number: u8, now: Instant) -> Option<Feedback> {
    self.tick(now);
    if self.phase != Phase::Playing
      || self.running_since.is_none()
      || !(self.config.min..=self.config.max).contains(&number)
    {
      return None;
    }
    let repeated = self.round.guesses.contains(&number);
    let feedback = match self.round.record_guess(number) {
      GuessResult::TooLow => Feedback::Higher,
      GuessResult::TooHigh => Feedback::Lower,
      GuessResult::Won { .. } => Feedback::Hit,
      GuessResult::OutOfRange | GuessResult::Lost { .. } => return None,
    };
    if repeated {
      self.round.attempts += 1;
      self.round.guesses.insert(0, number);
    }
    let penalty = repeated
      && feedback != Feedback::Hit
      && matches!(self.config.level, Some(Level::Hard | Level::Extreme));
    self.attempts_spent = self.attempts_spent.saturating_add(1 + usize::from(penalty));
    self.history.push(MissionGuess {
      target_index: self.target_index,
      number,
      feedback,
      penalty,
    });
    if feedback == Feedback::Hit {
      self.targets[self.target_index].damage = self.damage_deck.pop();
      self.phase = Phase::HitFeedback;
      // A terminal hit is committed before the effect, even if the timer would expire during it.
      if self.hit_outcome().is_some() {
        self.stop_clock(now);
      }
    } else if self.config.assault {
      match self.sector {
        Some(1) | None => self.finish(Outcome::Impact, now),
        Some(s) => {
          let next_sector = s - 1;
          self.sector = Some(next_sector);
          let (lo, hi) = assault_sector_range(next_sector);
          let new_secret = self.rng.random_range(lo..=hi);
          self.targets[self.target_index].secret = new_secret;
          let mut round =
            GameState::with_secret(self.config.min, self.config.max, new_secret, None);
          round.min_bound = lo;
          round.max_bound = hi;
          self.round = round;
          self.refresh_choices();
        }
      }
    } else if self.attempts_remaining() == Some(0) {
      self.finish(Outcome::AttemptsExhausted, now);
    } else {
      self.refresh_choices();
    }
    Some(feedback)
  }

  pub fn complete_hit(&mut self, now: Instant) {
    self.tick(now);
    if self.phase != Phase::HitFeedback {
      return;
    }
    if let Some(outcome) = self.hit_outcome() {
      self.finish(outcome, now);
    } else if self.running_since.is_some() {
      self.target_index += 1;
      let mut round = GameState::with_secret(
        self.config.min,
        self.config.max,
        self.targets[self.target_index].secret,
        None,
      );
      if self.config.assault {
        self.sector = Some(4);
        let (lo, hi) = assault_sector_range(4);
        round.min_bound = lo;
        round.max_bound = hi;
      }
      self.round = round;
      self.refresh_choices();
      self.phase = Phase::Playing;
    }
  }

  fn refresh_choices(&mut self) {
    let count = if self.tutorial {
      20
    } else {
      match self.config.level {
        Some(Level::Easy) => 10,
        Some(_) => 20,
        None => self.round.button_count(),
      }
    };
    self.round.buttons = self.round.build_buttons_with(count, &mut self.rng);
  }

  pub fn finished_outcome(&self) -> Option<Outcome> {
    match self.phase {
      Phase::Finished(outcome) => Some(outcome),
      Phase::HitFeedback => self.hit_outcome(),
      Phase::Playing => None,
    }
  }

  pub(crate) fn hit_outcome(&self) -> Option<Outcome> {
    if self.phase != Phase::HitFeedback {
      return None;
    }
    if self.target_index + 1 == self.targets.len() {
      Some(Outcome::Won)
    } else if self.attempts_remaining() == Some(0) {
      Some(Outcome::AttemptsExhausted)
    } else {
      None
    }
  }

  fn stop_clock(&mut self, now: Instant) {
    if let Some(start) = self.running_since.take() {
      self.elapsed = self
        .elapsed
        .saturating_add(now.saturating_duration_since(start));
    }
  }

  fn finish(&mut self, outcome: Outcome, now: Instant) {
    self.stop_clock(now);
    self.phase = Phase::Finished(outcome);
  }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MissionRecord {
  pub level_key: String,
  pub hits: usize,
  pub targets: usize,
  pub attempts: usize,
  pub outcome: Outcome,
  #[serde(default)]
  pub daily_day: Option<u64>,
  #[serde(default)]
  pub mission_code: Option<String>,
  #[serde(default)]
  pub report: Option<String>,
}

#[derive(Default, Serialize, Deserialize)]
pub struct MissionStats {
  records: HashMap<String, MissionRecord>,
}

#[derive(Default)]
pub struct MissionTotals {
  pub hits: usize,
  pub won: usize,
  pub lost: usize,
  pub best_attempts: Option<usize>,
  pub best_hits: Option<(usize, usize)>,
}

impl MissionTotals {
  pub fn completed(&self) -> usize {
    self.won + self.lost
  }

  pub fn win_rate(&self) -> f64 {
    if self.completed() == 0 {
      0.0
    } else {
      100.0 * self.won as f64 / self.completed() as f64
    }
  }
}

impl MissionStats {
  pub fn recorded_ids(&self) -> impl Iterator<Item = &str> {
    self.records.keys().map(String::as_str)
  }

  pub(crate) fn achievement_records(&self) -> impl Iterator<Item = (&str, usize, Outcome)> + '_ {
    self
      .records
      .iter()
      .map(|(id, record)| (id.as_str(), record.hits, record.outcome))
  }

  /// Returns the saved record for a given UTC day's Daily Watch, if already played.
  pub fn daily_record(&self, utc_day: u64) -> Option<&MissionRecord> {
    self
      .records
      .values()
      .find(|record| record.daily_day == Some(utc_day))
  }

  /// Counts consecutive won Daily Watch missions ending at `today` (or yesterday if not played today yet).
  pub fn daily_streak(&self, today: u64) -> usize {
    let mut day = if self
      .daily_record(today)
      .is_some_and(|record| record.outcome == Outcome::Won)
    {
      today
    } else if self.daily_record(today).is_some() {
      return 0;
    } else if let Some(prev) = today.checked_sub(1) {
      prev
    } else {
      return 0;
    };
    let mut streak = 0usize;
    loop {
      match self.daily_record(day) {
        Some(record) if record.outcome == Outcome::Won => {
          streak += 1;
          match day.checked_sub(1) {
            Some(prev) => day = prev,
            None => break,
          }
        }
        _ => break,
      }
    }
    streak
  }

  pub fn record(&mut self, mission: &MissionState) -> bool {
    let Phase::Finished(outcome) = mission.phase() else {
      return false;
    };
    // Daily missions forfeit the single daily attempt if abandoned.
    if (outcome == Outcome::Abandoned && !mission.is_daily()) || mission.is_tutorial() {
      return false;
    }
    let id = mission.id().to_string();
    if self.records.contains_key(&id) {
      return false;
    }
    let daily_day = mission.daily_day();
    let mission_code = daily_day.map(|_| mission.code());
    let report = daily_day.map(|_| mission.share_report(mission.elapsed));
    self.records.insert(
      id,
      MissionRecord {
        level_key: mission.config().stat_key().to_owned(),
        hits: mission.hits(),
        targets: mission.config().target_count,
        attempts: mission.attempts_spent(),
        outcome,
        daily_day,
        mission_code,
        report,
      },
    );
    true
  }

  pub fn totals(&self, level_key: Option<&str>) -> MissionTotals {
    let mut totals = MissionTotals::default();
    for record in self
      .records
      .values()
      .filter(|record| level_key.is_none_or(|key| key == record.level_key))
    {
      totals.hits += record.hits;
      if record.outcome == Outcome::Won {
        totals.won += 1;
        totals.best_attempts = Some(
          totals
            .best_attempts
            .map_or(record.attempts, |best| best.min(record.attempts)),
        );
      } else {
        totals.lost += 1;
      }
      if totals
        .best_hits
        .is_none_or(|(hits, targets)| (record.hits, targets) > (hits, record.targets))
      {
        totals.best_hits = Some((record.hits, record.targets));
      }
    }
    totals
  }

  pub fn load(path: &Path) -> Self {
    crate::settings::read_json(path)
  }

  pub fn save(&self, path: &Path) {
    crate::settings::write_json(path, self);
  }
}

pub fn mission_stats_path() -> Option<PathBuf> {
  let dir = crate::settings::data_dir("skyshield-game")?;
  crate::settings::migrate_legacy_file("missions.json");
  Some(dir.join("missions.json"))
}

#[cfg(test)]
#[path = "mission_tests.rs"]
mod tests;
