use ratatui::{
  Frame,
  crossterm::event::KeyCode,
  layout::{Alignment, Constraint, Layout, Rect},
  style::{Color, Modifier, Style},
  text::{Line, Span},
  widgets::{Block, Borders, Paragraph, Wrap},
};
use rust_i18n::t;
use skyshield_core::feedback::{
  FEEDBACK_ENDPOINT, Feedback, FeedbackError, FeedbackRequest, FeedbackType, configured_endpoint,
};
use std::sync::mpsc::Receiver;
use std::time::Duration;

use super::sprites::DisplayMode;

// Number of interactive form fields: type, message, contact.
const FIELD_COUNT: usize = 3;

pub(super) struct FeedbackForm {
  kind: FeedbackType,
  pub(super) message: String,
  contact: String,
  message_cursor: usize,
  contact_cursor: usize,
  pub(super) focused: usize,
  sending: bool,
  endpoint: Option<String>,
  receiver: Option<Receiver<Result<Option<String>, SendError>>>,
  result: Option<Result<Option<String>, SendError>>,
  invalid: Option<FeedbackError>,
}

#[derive(Debug, PartialEq, Eq)]
enum SendError {
  Unavailable,
  Rejected,
  RateLimited,
}

impl Default for FeedbackForm {
  fn default() -> Self {
    Self {
      kind: FeedbackType::Problem,
      message: String::new(),
      contact: String::new(),
      message_cursor: 0,
      contact_cursor: 0,
      focused: 0,
      sending: false,
      endpoint: configured_endpoint(Some(FEEDBACK_ENDPOINT)).map(str::to_owned),
      receiver: None,
      result: None,
      invalid: None,
    }
  }
}

impl FeedbackForm {
  fn kind_index(&self) -> usize {
    match self.kind {
      FeedbackType::Problem => 0,
      FeedbackType::Idea => 1,
      FeedbackType::Other => 2,
    }
  }

  // Polls a pending send; the form shows `feedback.sending` until a result lands.
  pub(super) fn poll(&mut self) {
    let Some(receiver) = &self.receiver else {
      return;
    };
    match receiver.try_recv() {
      Ok(result) => {
        self.sending = false;
        self.receiver = None;
        self.result = Some(result);
      }
      Err(std::sync::mpsc::TryRecvError::Disconnected) => {
        self.sending = false;
        self.receiver = None;
        self.result = Some(Err(SendError::Unavailable));
      }
      Err(std::sync::mpsc::TryRecvError::Empty) => {}
    }
  }
}

pub(super) fn draw_feedback(frame: &mut Frame, area: Rect, form: &FeedbackForm, mode: DisplayMode) {
  // Center a fixed-width card so the form reads as a panel, not a full-width wall.
  let card_width = area.width.min(64);
  let card = Rect {
    x: area.x + (area.width - card_width) / 2,
    y: area.y,
    width: card_width,
    height: area.height,
  };

  let chunks = Layout::vertical([
    Constraint::Length(1), // 0 blank
    Constraint::Length(1), // 1 title
    Constraint::Length(1), // 2 blank
    Constraint::Length(1), // 3 type label
    Constraint::Length(1), // 4 type selector
    Constraint::Length(1), // 5 blank
    Constraint::Length(1), // 6 message label
    Constraint::Length(5), // 7 message box
    Constraint::Length(1), // 8 contact label
    Constraint::Length(3), // 9 contact box
    Constraint::Length(1), // 10 blank
    Constraint::Min(2),    // 11 status
    Constraint::Length(1), // 12 help
  ])
  .split(card);

  frame.render_widget(
    Paragraph::new(t!("feedback.title").to_string())
      .alignment(Alignment::Center)
      .style(Style::default().add_modifier(Modifier::BOLD)),
    chunks[1],
  );

  // Type selector: three options; the active one is highlighted.
  frame.render_widget(
    Paragraph::new(t!("feedback.type").to_string())
      .style(Style::default().add_modifier(Modifier::BOLD)),
    chunks[3],
  );
  let type_labels = [
    t!("feedback.problem"),
    t!("feedback.idea"),
    t!("feedback.other"),
  ];
  let mut spans = Vec::new();
  for (index, label) in type_labels.iter().enumerate() {
    let selected = form.kind_index() == index;
    let style = if selected {
      Style::default()
        .fg(Color::Black)
        .bg(Color::Cyan)
        .add_modifier(Modifier::BOLD)
    } else {
      Style::default().fg(Color::DarkGray)
    };
    spans.push(Span::styled(format!(" {} ", label), style));
    spans.push(Span::raw("  "));
  }
  frame.render_widget(Paragraph::new(Line::from(spans)), chunks[4]);

  // Message field.
  frame.render_widget(
    Paragraph::new(t!("feedback.message").to_string())
      .style(Style::default().add_modifier(Modifier::BOLD)),
    chunks[6],
  );
  frame.render_widget(
    Paragraph::new(field_view(
      &form.message,
      form.message_cursor,
      form.focused == 1,
    ))
    .block(input_block(form.focused == 1, mode))
    .wrap(Wrap { trim: false }),
    chunks[7],
  );

  // Contact field.
  frame.render_widget(
    Paragraph::new(t!("feedback.contact").to_string())
      .style(Style::default().add_modifier(Modifier::BOLD)),
    chunks[8],
  );
  frame.render_widget(
    Paragraph::new(field_view(
      &form.contact,
      form.contact_cursor,
      form.focused == 2,
    ))
    .block(input_block(form.focused == 2, mode)),
    chunks[9],
  );

  // Status line: invalid, sending, result, or a hint.
  let (status, style) = if let Some(invalid) = &form.invalid {
    let text = match invalid {
      FeedbackError::InvalidMessage => t!("feedback.invalid_message").to_string(),
      FeedbackError::InvalidContact => t!("feedback.invalid_contact").to_string(),
      _ => t!("cli.feedback_failed").to_string(),
    };
    (text, Style::default().fg(Color::Red))
  } else if form.sending {
    (
      t!("feedback.sending").to_string(),
      Style::default().fg(Color::Yellow),
    )
  } else if let Some(result) = &form.result {
    match result {
      Ok(Some(ticket)) => (
        t!("feedback.sent_ticket", ticket = ticket.as_str()).to_string(),
        Style::default().fg(Color::Green),
      ),
      Ok(None) => (
        t!("feedback.sent").to_string(),
        Style::default().fg(Color::Green),
      ),
      Err(SendError::RateLimited) => (
        t!("feedback.rate_limited").to_string(),
        Style::default().fg(Color::Red),
      ),
      Err(_) => (
        t!("cli.feedback_failed").to_string(),
        Style::default().fg(Color::Red),
      ),
    }
  } else if form.focused == 2 {
    (
      t!("feedback.contact_hint").to_string(),
      Style::default().fg(Color::DarkGray),
    )
  } else {
    (String::new(), Style::default())
  };
  frame.render_widget(
    Paragraph::new(status)
      .style(style)
      .wrap(Wrap { trim: true }),
    chunks[11],
  );

  frame.render_widget(
    Paragraph::new(t!("cli.feedback_help").to_string())
      .style(Style::default().fg(Color::DarkGray))
      .alignment(Alignment::Center),
    chunks[12],
  );
}

// Shows a text field with a leading pad and a caret at the cursor when focused.
fn field_view(value: &str, cursor: usize, focused: bool) -> String {
  if !focused {
    return format!(" {value}");
  }
  let byte = value
    .char_indices()
    .nth(cursor)
    .map_or(value.len(), |(index, _)| index);
  let (before, after) = value.split_at(byte);
  format!(" {before}_{after}")
}

// One-line input block: accent border when focused, dim otherwise.
fn input_block(focused: bool, mode: DisplayMode) -> Block<'static> {
  let border_style = if focused {
    Style::default().fg(Color::Cyan)
  } else {
    Style::default().fg(Color::DarkGray)
  };
  Block::default()
    .borders(Borders::ALL)
    .border_set(mode.border_set())
    .border_style(border_style)
}

pub(super) fn handle_feedback_key(form: &mut FeedbackForm, code: KeyCode) -> Option<super::Screen> {
  form.poll();

  if form.sending {
    // Sending blocks navigation and ignores editing keys until the result lands.
    return None;
  }

  match code {
    KeyCode::Esc => {
      return Some(super::Screen::Splash {
        selected: 0,
        link: None,
      });
    }
    KeyCode::Up => form.focused = form.focused.saturating_sub(1),
    KeyCode::Down => form.focused = (form.focused + 1).min(FIELD_COUNT - 1),
    KeyCode::Tab => form.focused = (form.focused + 1) % FIELD_COUNT,
    KeyCode::Left => match form.focused {
      0 => cycle_kind(form, false),
      1 => form.message_cursor = form.message_cursor.saturating_sub(1),
      2 => form.contact_cursor = form.contact_cursor.saturating_sub(1),
      _ => {}
    },
    KeyCode::Right => match form.focused {
      0 => cycle_kind(form, true),
      1 => {
        let max = form.message.chars().count();
        form.message_cursor = (form.message_cursor + 1).min(max);
      }
      2 => {
        let max = form.contact.chars().count();
        form.contact_cursor = (form.contact_cursor + 1).min(max);
      }
      _ => {}
    },
    KeyCode::Enter => {
      let delivered = matches!(form.result, Some(Ok(_)));
      if delivered {
        return Some(super::Screen::Splash {
          selected: 0,
          link: None,
        });
      }
      submit(form);
    }
    KeyCode::Char(ch) => match form.focused {
      1 => insert_char(&mut form.message, &mut form.message_cursor, ch),
      2 => insert_char(&mut form.contact, &mut form.contact_cursor, ch),
      _ => {}
    },
    KeyCode::Backspace => match form.focused {
      1 => delete_char(&mut form.message, &mut form.message_cursor),
      2 => delete_char(&mut form.contact, &mut form.contact_cursor),
      _ => {}
    },
    _ => {}
  }
  None
}

fn cycle_kind(form: &mut FeedbackForm, forward: bool) {
  let count = 3;
  let index = form.kind_index();
  let next = if forward {
    (index + 1) % count
  } else {
    (index + count - 1) % count
  };
  form.kind = match next {
    1 => FeedbackType::Idea,
    2 => FeedbackType::Other,
    _ => FeedbackType::Problem,
  };
}

// Inserts a char at the cursor and advances it; chars are indexed, not bytes.
fn insert_char(text: &mut String, cursor: &mut usize, ch: char) {
  let byte = text
    .char_indices()
    .nth(*cursor)
    .map_or(text.len(), |(index, _)| index);
  text.insert(byte, ch);
  *cursor += 1;
}

// Removes the char before the cursor and moves the cursor back.
fn delete_char(text: &mut String, cursor: &mut usize) {
  if *cursor == 0 {
    return;
  }
  *cursor -= 1;
  let byte = text
    .char_indices()
    .nth(*cursor)
    .map_or(text.len(), |(index, _)| index);
  if let Some(ch) = text[byte..].chars().next() {
    let end = byte + ch.len_utf8();
    text.replace_range(byte..end, "");
  }
}

fn submit(form: &mut FeedbackForm) {
  let feedback = Feedback {
    kind: form.kind,
    message: form.message.clone(),
    contact: (!form.contact.trim().is_empty()).then(|| form.contact.trim().to_string()),
    version: Some(env!("CARGO_PKG_VERSION").into()),
    platform: Some("cli".into()),
    os: Some(std::env::consts::OS.into()),
    ..Default::default()
  };
  let prepared = match feedback.prepare() {
    Ok(request) => request,
    Err(error) => {
      form.invalid = Some(error);
      form.result = None;
      return;
    }
  };
  let Some(endpoint) = form.endpoint.clone() else {
    form.invalid = None;
    form.result = Some(Err(SendError::Unavailable));
    return;
  };
  form.invalid = None;
  form.result = None;
  form.sending = true;
  let (tx, rx) = std::sync::mpsc::channel();
  let _ = std::thread::spawn(move || {
    let _ = tx.send(send(&endpoint, &prepared));
  });
  form.receiver = Some(rx);
}

// Send exactly one prepared request. Any result other than HTTP 200 is unconfirmed.
fn send(endpoint: &str, request: &FeedbackRequest) -> Result<Option<String>, SendError> {
  let config = ureq::Agent::config_builder()
    .https_only(true)
    .http_status_as_error(false)
    .max_redirects(0)
    .timeout_global(Some(Duration::from_secs(20)));
  let agent: ureq::Agent = config.build().into();
  let mut response = agent
    .post(endpoint)
    .header("Content-Type", "application/json")
    .header("Idempotency-Key", request.key())
    .send(request.body())
    .map_err(|_| SendError::Unavailable)?;
  let status = response.status().as_u16();
  if status != 200 {
    return Err(status_error(status));
  }
  let body = response
    .body_mut()
    .with_config()
    .limit(512)
    .read_to_vec()
    .ok();
  Ok(body.as_deref().and_then(ticket_from_response))
}

// Any result other than HTTP 200 is unconfirmed; 429 is a distinct rate limit.
fn status_error(status: u16) -> SendError {
  match status {
    429 => SendError::RateLimited,
    status if status >= 500 => SendError::Unavailable,
    _ => SendError::Rejected,
  }
}

fn ticket_from_response(body: &[u8]) -> Option<String> {
  let value: serde_json::Value = serde_json::from_slice(body).ok()?;
  let ticket = value.get("ticket")?.as_str()?;
  (!ticket.is_empty()
    && ticket.len() <= 40
    && ticket
      .bytes()
      .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-'))
  .then(|| ticket.to_owned())
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn status_error_maps_rate_limit_and_server_failures() {
    assert_eq!(status_error(429), SendError::RateLimited);
    assert_eq!(status_error(500), SendError::Unavailable);
    assert_eq!(status_error(400), SendError::Rejected);
  }

  #[test]
  fn sending_ignores_esc_and_editing_keys() {
    let mut form = FeedbackForm {
      sending: true,
      focused: 1,
      ..Default::default()
    };
    assert!(handle_feedback_key(&mut form, KeyCode::Esc).is_none());
    handle_feedback_key(&mut form, KeyCode::Char('x'));
    assert!(form.message.is_empty());
  }
}
