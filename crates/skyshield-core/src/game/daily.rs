use super::{Level, mission::MissionConfig, mission::MissionLimits, mission::Movement};
use std::time::{SystemTime, UNIX_EPOCH};

const SECONDS_PER_DAY: u64 = 86_400;
const CODE_VERSION: u8 = 1;
const DAILY_SEED_SALT: u64 = 0x5EED_CAFE_B05C_117E;
// Omit 0, O, 1, and I so shared mission codes are easy to read and retype.
const BASE32_ALPHABET: &[u8; 32] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CivilDate {
  pub year: i32,
  pub month: u8,
  pub day: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodeError {
  Empty,
  InvalidChar,
  InvalidLength,
  UnsupportedVersion,
  ChecksumMismatch,
  InvalidConfig,
}

pub fn utc_day_now() -> u64 {
  SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .unwrap_or_default()
    .as_secs()
    / SECONDS_PER_DAY
}

/// Converts days since 1970-01-01 into a UTC Gregorian date.
pub fn civil_date_from_day(days: u64) -> CivilDate {
  // Howard Hinnant's civil_from_days algorithm.
  let z = days as i64 + 719_468;
  let era = z.div_euclid(146_097);
  let doe = z.rem_euclid(146_097) as u64;
  let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
  let y = yoe as i64 + era * 400;
  let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
  let mp = (5 * doy + 2) / 153;
  let d = doy - (153 * mp + 2) / 5 + 1;
  let m = if mp < 10 { mp + 3 } else { mp - 9 };
  let year = y + i64::from(m <= 2);
  CivilDate {
    year: year as i32,
    month: m as u8,
    day: d as u8,
  }
}

pub fn format_date(utc_day: u64) -> String {
  let date = civil_date_from_day(utc_day);
  format!("{:04}-{:02}-{:02}", date.year, date.month, date.day)
}

/// Returns weekday index where Monday = 0 and Sunday = 6 (UTC).
pub fn weekday_from_day(utc_day: u64) -> u8 {
  // 1970-01-01 was a Thursday (index 3).
  ((utc_day + 3) % 7) as u8
}

pub fn daily_level(utc_day: u64) -> Level {
  match weekday_from_day(utc_day) {
    0 | 1 => Level::Medium,
    2..=4 => Level::Hard,
    _ => Level::Extreme,
  }
}

pub fn daily_config(utc_day: u64) -> MissionConfig {
  MissionConfig::preset(daily_level(utc_day))
}

/// Deterministic 32-bit-wide seed (stored as u64) so daily codes stay short.
pub fn daily_seed(utc_day: u64) -> u64 {
  u64::from(splitmix64(utc_day ^ DAILY_SEED_SALT) as u32)
}

/// Truncates a random seed to 32 bits so every mission has a compact share code.
pub fn compact_seed(seed: u64) -> u64 {
  u64::from(seed as u32)
}

fn splitmix64(mut x: u64) -> u64 {
  x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
  x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
  x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
  x ^ (x >> 31)
}

fn crc8(bytes: &[u8]) -> u8 {
  let mut crc = 0xFFu8;
  for &byte in bytes {
    crc ^= byte;
    for _ in 0..8 {
      crc = if crc & 0x80 != 0 {
        (crc << 1) ^ 0x07
      } else {
        crc << 1
      };
    }
  }
  crc
}

fn encode_base32_grouped(bytes: &[u8]) -> String {
  let mut bits = 0u32;
  let mut bit_count = 0u32;
  let mut raw = Vec::with_capacity((bytes.len() * 8).div_ceil(5));
  for &b in bytes {
    bits = (bits << 8) | u32::from(b);
    bit_count += 8;
    while bit_count >= 5 {
      bit_count -= 5;
      raw.push(BASE32_ALPHABET[((bits >> bit_count) & 0x1F) as usize] as char);
    }
  }
  if bit_count > 0 {
    raw.push(BASE32_ALPHABET[((bits << (5 - bit_count)) & 0x1F) as usize] as char);
  }
  let mut out = String::with_capacity(raw.len() + raw.len() / 4);
  for (i, ch) in raw.into_iter().enumerate() {
    if i > 0 && i % 4 == 0 {
      out.push('-');
    }
    out.push(ch);
  }
  out
}

fn decode_base32(input: &str) -> Result<Vec<u8>, CodeError> {
  let cleaned: Vec<u8> = input
    .bytes()
    .filter(|b| !b.is_ascii_whitespace() && *b != b'-')
    .map(|b| b.to_ascii_uppercase())
    .collect();
  if cleaned.is_empty() {
    return Err(CodeError::Empty);
  }
  let mut bits = 0u32;
  let mut bit_count = 0u32;
  let mut out = Vec::with_capacity(cleaned.len() * 5 / 8);
  for b in cleaned {
    let val = BASE32_ALPHABET
      .iter()
      .position(|&ch| ch == b)
      .ok_or(CodeError::InvalidChar)? as u32;
    bits = (bits << 5) | val;
    bit_count += 5;
    if bit_count >= 8 {
      bit_count -= 8;
      out.push((bits >> bit_count) as u8);
    }
  }
  Ok(out)
}

fn movement_to_byte(movement: Movement) -> u8 {
  match movement {
    Movement::Still => 0,
    Movement::Slow => 1,
    Movement::OnMiss => 2,
    Movement::Continuous => 3,
  }
}

fn byte_to_movement(byte: u8) -> Result<Movement, CodeError> {
  match byte {
    0 => Ok(Movement::Still),
    1 => Ok(Movement::Slow),
    2 => Ok(Movement::OnMiss),
    3 => Ok(Movement::Continuous),
    _ => Err(CodeError::InvalidConfig),
  }
}

pub fn encode_mission_code(config: MissionConfig, seed: u64) -> String {
  let mut payload = Vec::with_capacity(15);
  payload.push(CODE_VERSION);
  match config.level {
    Some(Level::Easy) => payload.push(0),
    Some(Level::Medium) => payload.push(1),
    Some(Level::Hard) => payload.push(2),
    Some(Level::Extreme) => payload.push(3),
    None => {
      payload.push(4);
      payload.push(config.min);
      payload.push(config.max);
      payload.push(config.target_count.min(u8::MAX as usize) as u8);
      let budget = config.attempt_budget.unwrap_or(0).min(u16::MAX as usize) as u16;
      payload.extend_from_slice(&budget.to_be_bytes());
      payload.push(movement_to_byte(config.movement));
      let secs = config
        .time_limit
        .map_or(0, |d| d.as_secs().min(u16::MAX as u64) as u16);
      payload.extend_from_slice(&secs.to_be_bytes());
    }
  }
  payload.extend_from_slice(&(seed as u32).to_be_bytes());
  let check = crc8(&payload);
  payload.push(check);
  encode_base32_grouped(&payload)
}

pub fn decode_mission_code(input: &str) -> Result<(MissionConfig, u64), CodeError> {
  let bytes = decode_base32(input)?;
  if bytes.len() < 7 {
    return Err(CodeError::InvalidLength);
  }
  let (payload, check) = bytes.split_at(bytes.len() - 1);
  if crc8(payload) != check[0] {
    return Err(CodeError::ChecksumMismatch);
  }
  if payload[0] != CODE_VERSION {
    return Err(CodeError::UnsupportedVersion);
  }
  let kind = payload[1];
  if kind <= 3 {
    if payload.len() != 6 {
      return Err(CodeError::InvalidLength);
    }
    let level = match kind {
      0 => Level::Easy,
      1 => Level::Medium,
      2 => Level::Hard,
      _ => Level::Extreme,
    };
    let seed = u32::from_be_bytes([payload[2], payload[3], payload[4], payload[5]]);
    return Ok((MissionConfig::preset(level), u64::from(seed)));
  }
  if kind != 4 {
    return Err(CodeError::InvalidConfig);
  }
  if payload.len() != 14 {
    return Err(CodeError::InvalidLength);
  }
  let min = payload[2];
  let max = payload[3];
  let target_count = usize::from(payload[4]);
  let budget = u16::from_be_bytes([payload[5], payload[6]]);
  let movement = byte_to_movement(payload[7])?;
  let secs = u16::from_be_bytes([payload[8], payload[9]]);
  let seed = u32::from_be_bytes([payload[10], payload[11], payload[12], payload[13]]);
  if min < 1
    || min > max
    || target_count == 0
    || target_count > MissionLimits::bundled().target_capacity()
  {
    return Err(CodeError::InvalidConfig);
  }
  let config = MissionConfig {
    level: None,
    min,
    max,
    target_count,
    attempt_budget: (budget != 0).then_some(usize::from(budget)),
    movement,
    time_limit: (secs != 0).then(|| std::time::Duration::from_secs(u64::from(secs))),
    assault: false,
  };
  Ok((config, u64::from(seed)))
}

#[cfg(test)]
mod tests {
  use super::*;
  use std::time::Duration;

  #[test]
  fn civil_date_matches_known_epoch_and_modern_dates() {
    assert_eq!(format_date(0), "1970-01-01");
    assert_eq!(weekday_from_day(0), 3);
    // 2026-12-29 is Tuesday (weekday 1), day 20816 since 1970-01-01.
    assert_eq!(format_date(20_816), "2026-12-29");
    assert_eq!(weekday_from_day(20_816), 1);
  }

  #[test]
  fn daily_rotation_covers_medium_hard_and_extreme() {
    assert!(matches!(daily_level(20_815), Level::Medium)); // Mon
    assert!(matches!(daily_level(20_816), Level::Medium)); // Tue
    assert!(matches!(daily_level(20_817), Level::Hard)); // Wed
    assert!(matches!(daily_level(20_818), Level::Hard)); // Thu
    assert!(matches!(daily_level(20_819), Level::Hard)); // Fri
    assert!(matches!(daily_level(20_820), Level::Extreme)); // Sat
    assert!(matches!(daily_level(20_821), Level::Extreme)); // Sun
  }

  #[test]
  fn mission_code_roundtrips_presets_and_ignores_formatting() {
    for level in Level::ALL {
      let config = MissionConfig::preset(level);
      let seed = compact_seed(0xABCD_1234_5678_90EF);
      let code = encode_mission_code(config, seed);
      assert_eq!(code.replace('-', "").len(), 12);
      let noisy = format!("  {}  ", code.to_lowercase().replace('-', " "));
      let (decoded, decoded_seed) = decode_mission_code(&noisy).unwrap();
      assert_eq!(decoded.stat_key(), config.stat_key());
      assert_eq!(decoded.min, config.min);
      assert_eq!(decoded.max, config.max);
      assert_eq!(decoded.target_count, config.target_count);
      assert_eq!(decoded_seed, seed);
    }
  }

  #[test]
  fn mission_code_roundtrips_custom_configs() {
    let config = MissionConfig {
      level: None,
      min: 10,
      max: 180,
      target_count: 7,
      attempt_budget: Some(25),
      movement: Movement::OnMiss,
      time_limit: Some(Duration::from_secs(95)),
      assault: false,
    };
    let seed = daily_seed(20_816);
    let code = encode_mission_code(config, seed);
    let (decoded, decoded_seed) = decode_mission_code(&code).unwrap();
    assert!(decoded.level.is_none());
    assert_eq!(decoded.min, 10);
    assert_eq!(decoded.max, 180);
    assert_eq!(decoded.target_count, 7);
    assert_eq!(decoded.attempt_budget, Some(25));
    assert_eq!(decoded.movement, Movement::OnMiss);
    assert_eq!(decoded.time_limit, Some(Duration::from_secs(95)));
    assert_eq!(decoded_seed, seed);
  }

  #[test]
  fn mission_code_rejects_tampered_checksum_and_bad_chars() {
    let code = encode_mission_code(MissionConfig::preset(Level::Hard), 42);
    let mut chars: Vec<char> = code.chars().collect();
    // Mutate a non-padding character inside the CRC byte (the final char carries 4 padding bits).
    let idx = chars.len() - 2;
    chars[idx] = if chars[idx] == 'A' { 'B' } else { 'A' };
    let tampered: String = chars.into_iter().collect();
    assert_eq!(
      decode_mission_code(&tampered),
      Err(CodeError::ChecksumMismatch)
    );
    assert_eq!(decode_mission_code("0OI1"), Err(CodeError::InvalidChar));
    assert_eq!(decode_mission_code("   "), Err(CodeError::Empty));
  }
}
