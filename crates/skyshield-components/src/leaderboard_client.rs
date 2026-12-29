use std::time::Duration;

use rust_i18n::t;
use skyshield_core::leaderboard::{
  LeaderboardPeriod, LeaderboardResponse, ProfileSnapshot, RegisterResponse, SubmitRequest,
  SubmitResponse, base_url,
};

const REQUEST_TIMEOUT: Duration = Duration::from_secs(12);
const MAX_BODY_BYTES: u64 = 128 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ApiError {
  Unconfigured,
  Offline,
  BadRequest,
  Unauthorized,
  NotFound,
  Conflict,
  RateLimited,
  Server,
}

fn agent() -> ureq::Agent {
  let config = ureq::Agent::config_builder()
    .https_only(true)
    .http_status_as_error(false)
    .max_redirects(0)
    .timeout_global(Some(REQUEST_TIMEOUT));
  #[cfg(target_os = "ios")]
  let config = config.tls_config(
    ureq::tls::TlsConfig::builder()
      .provider(ureq::tls::TlsProvider::NativeTls)
      .root_certs(ureq::tls::RootCerts::PlatformVerifier)
      .build(),
  );
  config.build().into()
}

fn endpoint(path: &str) -> Result<String, ApiError> {
  let base = base_url().ok_or(ApiError::Unconfigured)?;
  Ok(format!("{base}{path}"))
}

fn status_error(status: u16) -> ApiError {
  match status {
    400 => ApiError::BadRequest,
    401 | 403 => ApiError::Unauthorized,
    404 => ApiError::NotFound,
    409 => ApiError::Conflict,
    429 => ApiError::RateLimited,
    _ => ApiError::Server,
  }
}

fn read_bytes(response: &mut ureq::http::Response<ureq::Body>) -> Result<Vec<u8>, ApiError> {
  let status = response.status().as_u16();
  if !(200..300).contains(&status) {
    return Err(status_error(status));
  }
  response
    .body_mut()
    .with_config()
    .limit(MAX_BODY_BYTES)
    .read_to_vec()
    .map_err(|_| ApiError::Offline)
}

pub fn register(callsign: Option<&str>) -> Result<RegisterResponse, ApiError> {
  let url = endpoint("/leaderboard/register")?;
  let body = serde_json::json!({ "callsign": callsign }).to_string();
  let mut response = agent()
    .post(&url)
    .header("Content-Type", "application/json")
    .send(body.as_bytes())
    .map_err(|_| ApiError::Offline)?;
  let bytes = read_bytes(&mut response)?;
  serde_json::from_slice(&bytes).map_err(|_| ApiError::Server)
}

pub fn submit(
  recovery_key: &str,
  idempotency_key: &str,
  payload: &SubmitRequest,
) -> Result<SubmitResponse, ApiError> {
  let url = endpoint("/leaderboard/submit")?;
  let body = serde_json::to_vec(payload).map_err(|_| ApiError::BadRequest)?;
  let mut response = agent()
    .post(&url)
    .header("Content-Type", "application/json")
    .header("Authorization", &format!("Bearer {recovery_key}"))
    .header("Idempotency-Key", idempotency_key)
    .send(body.as_slice())
    .map_err(|_| ApiError::Offline)?;
  let bytes = read_bytes(&mut response)?;
  serde_json::from_slice(&bytes).map_err(|_| ApiError::Server)
}

pub fn fetch_leaderboard(
  period: LeaderboardPeriod,
  limit: usize,
  player_code: Option<&str>,
) -> Result<LeaderboardResponse, ApiError> {
  let path = format!("/leaderboard?period={}&limit={limit}", period.as_str());
  let url = endpoint(&path)?;
  let agent = agent();
  let mut request = agent.get(&url);
  if let Some(code) = player_code.filter(|c| !c.trim().is_empty()) {
    request = request.header("X-Player-Code", code.trim());
  }
  let mut response = request.call().map_err(|_| ApiError::Offline)?;
  let bytes = read_bytes(&mut response)?;
  serde_json::from_slice(&bytes).map_err(|_| ApiError::Server)
}

pub fn rename_callsign(
  recovery_key: &str,
  player_code: &str,
  callsign: &str,
) -> Result<String, ApiError> {
  let url = endpoint("/leaderboard/callsign")?;
  let body = serde_json::json!({
    "player_code": player_code,
    "callsign": callsign,
  })
  .to_string();
  let mut response = agent()
    .patch(&url)
    .header("Content-Type", "application/json")
    .header("Authorization", &format!("Bearer {recovery_key}"))
    .send(body.as_bytes())
    .map_err(|_| ApiError::Offline)?;
  let bytes = read_bytes(&mut response)?;
  let parsed: serde_json::Value = serde_json::from_slice(&bytes).map_err(|_| ApiError::Server)?;
  parsed
    .get("callsign")
    .and_then(|v| v.as_str())
    .map(str::to_owned)
    .ok_or(ApiError::Server)
}

pub fn restore(player_code: &str, recovery_key: &str) -> Result<ProfileSnapshot, ApiError> {
  let url = endpoint("/leaderboard/restore")?;
  let body = serde_json::json!({
    "player_code": player_code.trim(),
    "recovery_key": recovery_key.trim(),
  })
  .to_string();
  let mut response = agent()
    .post(&url)
    .header("Content-Type", "application/json")
    .send(body.as_bytes())
    .map_err(|_| ApiError::Offline)?;
  let bytes = read_bytes(&mut response)?;
  serde_json::from_slice(&bytes).map_err(|_| ApiError::Server)
}

pub fn error_message(error: &ApiError) -> String {
  match error {
    ApiError::Unconfigured | ApiError::Offline => t!("leaderboard.error_offline"),
    ApiError::BadRequest => t!("leaderboard.error_invalid"),
    ApiError::Unauthorized | ApiError::NotFound => t!("leaderboard.error_credentials"),
    ApiError::Conflict => t!("leaderboard.error_taken"),
    ApiError::RateLimited => t!("leaderboard.error_rate_limit"),
    ApiError::Server => t!("leaderboard.error_server"),
  }
  .to_string()
}
