use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Serialize;

pub const MAX_MESSAGE_CHARS: usize = 500;
pub const MAX_DETAIL_CHARS: usize = 200;
pub const MAX_SCREENSHOT_BYTES: usize = 2 * 1024 * 1024;
pub const FALLBACK_URL: &str = "https://github.com/NicomUA/neboshchyt/issues/new/choose";

pub const DEFAULT_FEEDBACK_ENDPOINT: &str =
  "https://skyshield-feedback.nicom-aae.workers.dev/feedback";

/// Override the default HTTPS `/feedback` URL at build time with `SKYSHIELD_FEEDBACK_URL`.
pub const FEEDBACK_ENDPOINT: &str = match option_env!("SKYSHIELD_FEEDBACK_URL") {
  Some(endpoint) => {
    if endpoint.is_empty() {
      DEFAULT_FEEDBACK_ENDPOINT
    } else {
      endpoint
    }
  }
  None => DEFAULT_FEEDBACK_ENDPOINT,
};

pub fn configured_endpoint(endpoint: Option<&str>) -> Option<&str> {
  endpoint.map(str::trim).filter(|value| !value.is_empty())
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FeedbackType {
  #[default]
  Problem,
  Idea,
  Other,
}

#[derive(Debug, Default)]
pub struct Feedback {
  pub kind: FeedbackType,
  pub message: String,
  pub contact: Option<String>,
  pub version: Option<String>,
  pub platform: Option<String>,
  pub os: Option<String>,
  pub device: Option<String>,
  pub screen: Option<String>,
  pub screenshot: Option<Vec<u8>>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum FeedbackError {
  InvalidMessage,
  InvalidContact,
  InvalidDetail,
  InvalidScreenshot,
}

#[derive(Serialize)]
struct Payload<'a> {
  #[serde(rename = "type")]
  kind: FeedbackType,
  message: &'a str,
  #[serde(skip_serializing_if = "Option::is_none")]
  contact: Option<&'a str>,
  #[serde(skip_serializing_if = "Option::is_none")]
  version: Option<&'a str>,
  #[serde(skip_serializing_if = "Option::is_none")]
  platform: Option<&'a str>,
  #[serde(skip_serializing_if = "Option::is_none")]
  os: Option<&'a str>,
  #[serde(skip_serializing_if = "Option::is_none")]
  device: Option<&'a str>,
  #[serde(skip_serializing_if = "Option::is_none")]
  screen: Option<&'a str>,
  #[serde(skip_serializing_if = "Option::is_none")]
  screenshot: Option<String>,
}

/// Immutable request bytes and UUIDv4 key must be reused together on retry.
#[derive(Debug, Clone)]
pub struct FeedbackRequest {
  key: String,
  body: Vec<u8>,
}

impl FeedbackRequest {
  pub fn key(&self) -> &str {
    &self.key
  }

  pub fn body(&self) -> &[u8] {
    &self.body
  }
}

// Match the Worker's JavaScript String.trim whitespace, which differs from Rust's.
fn is_js_whitespace(c: char) -> bool {
  matches!(
    c,
    '\u{0009}'..='\u{000d}'
      | '\u{0020}'
      | '\u{00a0}'
      | '\u{1680}'
      | '\u{2000}'..='\u{200a}'
      | '\u{2028}'
      | '\u{2029}'
      | '\u{202f}'
      | '\u{205f}'
      | '\u{3000}'
      | '\u{feff}'
  )
}

impl Feedback {
  pub fn prepare(&self) -> Result<FeedbackRequest, FeedbackError> {
    if self.message.trim_matches(is_js_whitespace).is_empty()
      || self.message.chars().count() > MAX_MESSAGE_CHARS
    {
      return Err(FeedbackError::InvalidMessage);
    }
    let contact = self
      .contact
      .as_deref()
      .map(str::trim)
      .filter(|s| !s.is_empty());
    if contact
      .is_some_and(|value| value.chars().count() > 254 || value.chars().any(char::is_control))
    {
      return Err(FeedbackError::InvalidContact);
    }
    let details = [
      &self.version,
      &self.platform,
      &self.os,
      &self.device,
      &self.screen,
    ];
    if details
      .into_iter()
      .flatten()
      .any(|value| value.chars().count() > MAX_DETAIL_CHARS)
    {
      return Err(FeedbackError::InvalidDetail);
    }
    let screenshot = match &self.screenshot {
      Some(bytes)
        if bytes.len() <= MAX_SCREENSHOT_BYTES
          && (matches!(self.kind, FeedbackType::Problem)
            && (bytes.starts_with(b"\x89PNG\r\n\x1a\n")
              || bytes.starts_with(b"\xff\xd8\xff")
              || bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP"))
            || matches!(self.kind, FeedbackType::Idea)) =>
      {
        Some(STANDARD.encode(bytes))
      }
      Some(_) => return Err(FeedbackError::InvalidScreenshot),
      None => None,
    };
    let body = serde_json::to_vec(&Payload {
      kind: self.kind,
      message: &self.message,
      contact,
      version: self.version.as_deref(),
      platform: self.platform.as_deref(),
      os: self.os.as_deref(),
      device: self.device.as_deref(),
      screen: self.screen.as_deref(),
      screenshot,
    })
    .expect("feedback serialization is infallible");
    let mut id: [u8; 16] = rand::random();
    id[6] = (id[6] & 0x0f) | 0x40;
    id[8] = (id[8] & 0x3f) | 0x80;
    let key = format!(
      "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
      id[0],
      id[1],
      id[2],
      id[3],
      id[4],
      id[5],
      id[6],
      id[7],
      id[8],
      id[9],
      id[10],
      id[11],
      id[12],
      id[13],
      id[14],
      id[15]
    );
    Ok(FeedbackRequest { key, body })
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn feedback_endpoint_defaults_to_the_worker_and_can_be_overridden() {
    assert_eq!(
      configured_endpoint(Some(DEFAULT_FEEDBACK_ENDPOINT)),
      Some("https://skyshield-feedback.nicom-aae.workers.dev/feedback")
    );
    let expected = option_env!("SKYSHIELD_FEEDBACK_URL")
      .map(str::trim)
      .filter(|value| !value.is_empty())
      .unwrap_or(DEFAULT_FEEDBACK_ENDPOINT);
    assert_eq!(configured_endpoint(Some(FEEDBACK_ENDPOINT)), Some(expected));
  }

  #[test]
  fn endpoint_ignores_missing_and_whitespace_values() {
    assert_eq!(configured_endpoint(None), None);
    assert_eq!(configured_endpoint(Some(" \n\t")), None);
    assert_eq!(
      configured_endpoint(Some(" https://example.com/feedback ")),
      Some("https://example.com/feedback")
    );
  }

  #[test]
  fn request_preserves_unicode_and_omits_unspecified_fields() {
    let feedback = Feedback {
      message: "привіт".into(),
      ..Default::default()
    };
    let request = feedback.prepare().unwrap();
    let body: serde_json::Value = serde_json::from_slice(&request.body).unwrap();
    assert_eq!(
      body,
      serde_json::json!({"type": "problem", "message": "привіт"})
    );
    assert_eq!(request.key.len(), 36);
    assert_eq!(&request.key[14..15], "4");
    assert!(matches!(&request.key[19..20], "8" | "9" | "a" | "b"));
    assert_eq!(request.clone().body, request.body);
    assert_eq!(request.clone().key, request.key);
  }

  #[test]
  fn request_serializes_optional_metadata_with_device_field() {
    let feedback = Feedback {
      message: "test".into(),
      version: Some("1.0".into()),
      platform: Some("Android".into()),
      os: Some("Android 15".into()),
      device: Some("Pixel".into()),
      screen: Some("1080x2400".into()),
      ..Default::default()
    };
    let body: serde_json::Value =
      serde_json::from_slice(feedback.prepare().unwrap().body()).unwrap();
    assert_eq!(
      body,
      serde_json::json!({
        "type": "problem", "message": "test", "version": "1.0", "platform": "Android",
        "os": "Android 15", "device": "Pixel", "screen": "1080x2400"
      })
    );
  }

  #[test]
  fn optional_contact_accepts_email_and_messenger_handles() {
    let mut feedback = Feedback {
      message: "report".into(),
      ..Default::default()
    };
    for (input, expected) in [
      ("  ", None),
      (" user+game@example.org ", Some("user+game@example.org")),
      (" Telegram: @player ", Some("Telegram: @player")),
      ("Signal: player.12", Some("Signal: player.12")),
    ] {
      feedback.contact = Some(input.into());
      let body: serde_json::Value =
        serde_json::from_slice(feedback.prepare().unwrap().body()).unwrap();
      assert_eq!(
        body.get("contact").and_then(serde_json::Value::as_str),
        expected
      );
    }
    for invalid in ["Telegram: @user\nSignal: user.12", &"x".repeat(255)] {
      feedback.contact = Some(invalid.into());
      assert_eq!(
        feedback.prepare().unwrap_err(),
        FeedbackError::InvalidContact
      );
    }
  }

  #[test]
  fn image_attachments_are_allowed_for_problems_and_ideas() {
    let mut feedback = Feedback {
      message: "test".into(),
      screenshot: Some(b"\x89PNG\r\n\x1a\n".to_vec()),
      ..Default::default()
    };
    assert!(feedback.prepare().is_ok());
    feedback.kind = FeedbackType::Idea;
    assert!(feedback.prepare().is_ok());
    feedback.kind = FeedbackType::Other;
    assert_eq!(
      feedback.prepare().unwrap_err(),
      FeedbackError::InvalidScreenshot
    );
    feedback.screenshot = None;
    assert!(feedback.prepare().is_ok());
  }

  #[test]
  fn webp_screenshots_are_allowed_for_problems() {
    let feedback = Feedback {
      message: "test".into(),
      screenshot: Some(b"RIFF\x10\x00\x00\x00WEBPVP8 ".to_vec()),
      ..Default::default()
    };
    assert!(feedback.prepare().is_ok());
  }

  #[test]
  fn all_metadata_fields_enforce_the_character_limit() {
    let mut feedback = Feedback {
      message: "test".into(),
      ..Default::default()
    };
    for field in 0..5 {
      let value = Some("🚀".repeat(MAX_DETAIL_CHARS + 1));
      match field {
        0 => feedback.version = value,
        1 => feedback.platform = value,
        2 => feedback.os = value,
        3 => feedback.device = value,
        _ => feedback.screen = value,
      }
      assert_eq!(
        feedback.prepare().unwrap_err(),
        FeedbackError::InvalidDetail
      );
      feedback = Feedback {
        message: "test".into(),
        ..Default::default()
      };
    }
  }

  #[test]
  fn blank_messages_follow_javascript_trim_rules() {
    let mut feedback = Feedback {
      message: "\u{feff} \n\u{feff}".into(),
      ..Default::default()
    };
    assert_eq!(
      feedback.prepare().unwrap_err(),
      FeedbackError::InvalidMessage
    );
    feedback.message = "\u{feff}report\u{feff}".into();
    assert!(feedback.prepare().is_ok());
    feedback.message = "\u{0085}".into();
    assert!(feedback.prepare().is_ok());
  }

  #[test]
  fn request_enforces_worker_limits() {
    let mut feedback = Feedback::default();
    assert_eq!(
      feedback.prepare().unwrap_err(),
      FeedbackError::InvalidMessage
    );
    assert_eq!(MAX_MESSAGE_CHARS, 500);
    feedback.message = "a".repeat(500);
    assert!(feedback.prepare().is_ok());
    feedback.message.push('a');
    assert_eq!(
      feedback.prepare().unwrap_err(),
      FeedbackError::InvalidMessage
    );
    feedback.message = "🚀".repeat(500);
    assert!(feedback.prepare().is_ok());
    feedback.message.push('x');
    assert_eq!(
      feedback.prepare().unwrap_err(),
      FeedbackError::InvalidMessage
    );
    feedback.message = "test".into();
    feedback.os = Some("x".repeat(MAX_DETAIL_CHARS + 1));
    assert_eq!(
      feedback.prepare().unwrap_err(),
      FeedbackError::InvalidDetail
    );
    feedback.os = None;
    feedback.screenshot = Some(vec![0; 10]);
    assert_eq!(
      feedback.prepare().unwrap_err(),
      FeedbackError::InvalidScreenshot
    );
    feedback.screenshot = Some(b"\x89PNG\r\n\x1a\n".to_vec());
    let body = feedback.prepare().unwrap().body;
    let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(value["screenshot"], "iVBORw0KGgo=");
    let mut large = vec![0; MAX_SCREENSHOT_BYTES + 1];
    large[..3].copy_from_slice(b"\xff\xd8\xff");
    feedback.screenshot = Some(large);
    assert_eq!(
      feedback.prepare().unwrap_err(),
      FeedbackError::InvalidScreenshot
    );
  }
}
