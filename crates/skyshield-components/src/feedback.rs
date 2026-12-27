use std::{io::Read, time::Duration};

use futures::future::{Either, select};
use gpui::prelude::FluentBuilder;
use gpui::{
  App, AppContext, Context, Entity, InteractiveElement, IntoElement, ParentElement,
  PathPromptOptions, Render, Styled, Task, Window, div,
};
use gpui_kit::component::{
  Disableable, WindowExt,
  button::{Button, ButtonVariants},
  input::{Input, InputState, Textarea, TextareaState},
};
use rust_i18n::t;
use skyshield_core::feedback::{
  FEEDBACK_ENDPOINT, Feedback, FeedbackError, FeedbackRequest, FeedbackType, MAX_SCREENSHOT_BYTES,
  configured_endpoint,
};

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[path = "feedback/capture/desktop.rs"]
mod capture;
#[cfg(any(target_os = "android", target_os = "ios"))]
#[path = "feedback/capture/mobile.rs"]
mod capture;

const FORM_FONT: &str = ".SystemUIFont";

// Do not evict an uncertain delivery: a reverted payload must keep its key.
const MAX_ATTEMPTED_PAYLOADS: usize = 8;

pub fn open(window: &mut Window, cx: &mut App) {
  open_with_endpoint(FEEDBACK_ENDPOINT, window, cx);
}

pub(crate) fn open_with_endpoint(endpoint: Option<&str>, window: &mut Window, cx: &mut App) {
  open_with_capture(endpoint, window, cx, |window, cx| {
    capture::capture(window, cx)
  });
}

fn open_with_capture(
  endpoint: Option<&str>,
  window: &mut Window,
  cx: &mut App,
  capture: impl FnOnce(&mut Window, &mut App) -> Task<Option<image::DynamicImage>>,
) {
  let Some(endpoint) = configured_endpoint(endpoint) else {
    cx.open_url(skyshield_core::app::BUG_REPORT_URL);
    return;
  };
  if window.has_active_dialog(cx) || cx.try_global::<FeedbackCapture>().is_some() {
    return;
  }
  if let Some(form) = cx.try_global::<FeedbackDraft>().map(|draft| &draft.0)
    && !form.read(cx).delivered()
    && form.read(cx).endpoint == endpoint
  {
    show_dialog(form.clone(), window, cx);
    return;
  }
  let endpoint = endpoint.to_owned();
  let pending = capture(window, cx);
  let timeout = cx.background_executor().timer(Duration::from_secs(3));
  let handle = window.window_handle();
  cx.set_global(FeedbackCapture);
  cx.spawn(async move |cx| {
    let screenshot = if let Either::Left((Some(image), _)) = select(pending, timeout).await {
      cx.background_executor()
        .spawn(async move { encode_screenshot(image) })
        .await
    } else {
      None
    };
    cx.update(|cx| {
      cx.remove_global::<FeedbackCapture>();
      let _ = handle.update(cx, |_, window, cx| {
        if !window.has_active_dialog(cx) {
          let form = cx.new(|cx| FeedbackForm::new(endpoint, screenshot, window, cx));
          cx.set_global(FeedbackDraft(form.clone()));
          show_dialog(form, window, cx);
        }
      });
    });
  })
  .detach();
}

fn show_dialog(form: Entity<FeedbackForm>, window: &mut Window, cx: &mut App) {
  window.open_dialog(cx, move |dialog, _, _| {
    let draft = form.clone();
    dialog
      .font_family(FORM_FONT)
      .title(
        div()
          .font_family(FORM_FONT)
          .child(t!("feedback.title").to_string()),
      )
      .on_cancel(move |_, _, cx| {
        draft.update(cx, |form, cx| {
          if form.confirm_new_draft {
            form.confirm_new_draft = false;
            cx.notify();
            false
          } else {
            !form.sending && !form.choosing
          }
        })
      })
      .on_ok(|_, _, _| false)
      .child(form.clone())
  });
}

struct FeedbackDraft(Entity<FeedbackForm>);
impl gpui::Global for FeedbackDraft {}

struct FeedbackCapture;
impl gpui::Global for FeedbackCapture {}

struct FeedbackForm {
  endpoint: String,
  message: Entity<TextareaState>,
  email: Entity<InputState>,
  kind: FeedbackType,
  sending: bool,
  result: Option<Result<Option<String>, SendError>>,
  fallback_opened: bool,
  invalid: Option<FeedbackError>,
  retry_limit: bool,
  confirm_new_draft: bool,
  previous: Vec<FeedbackRequest>,
  screenshot: Option<Vec<u8>>,

  screenshot_error: bool,
  choosing: bool,
}

impl FeedbackForm {
  fn new(
    endpoint: String,
    screenshot: Option<Vec<u8>>,
    window: &mut Window,
    cx: &mut Context<Self>,
  ) -> Self {
    Self {
      endpoint,
      message: cx.new(|cx| TextareaState::new(window, cx).rows(4)),
      email: cx.new(|cx| InputState::new(window, cx)),
      kind: FeedbackType::Problem,
      sending: false,
      result: None,
      fallback_opened: false,
      invalid: None,
      retry_limit: false,
      confirm_new_draft: false,
      previous: Vec::new(),
      screenshot,
      screenshot_error: false,
      choosing: false,
    }
  }

  fn delivered(&self) -> bool {
    self.result.as_ref().is_some_and(Result::is_ok)
  }

  fn start_new_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
    if !self.confirm_new_draft || self.sending || self.choosing {
      return;
    }
    self
      .message
      .update(cx, |message, cx| message.set_value("", window, cx));
    self
      .email
      .update(cx, |email, cx| email.set_value("", window, cx));
    self.kind = FeedbackType::Problem;
    self.result = None;
    self.fallback_opened = false;
    self.invalid = None;
    self.retry_limit = false;
    self.confirm_new_draft = false;
    self.previous.clear();
    self.screenshot = None;

    self.screenshot_error = false;
    cx.notify();
  }

  fn choose_screenshot(&mut self, window: &mut Window, cx: &mut Context<Self>) {
    self.choosing = true;
    let paths = cx.prompt_for_paths(PathPromptOptions {
      files: true,
      directories: false,
      multiple: false,
      prompt: None,
    });
    cx.notify();
    cx.spawn_in(window, async move |entity, cx| {
      let path = paths
        .await
        .ok()
        .and_then(Result::ok)
        .flatten()
        .and_then(|paths| paths.into_iter().next());
      let selected = if let Some(path) = path {
        Some(
          cx.background_executor()
            .spawn(async move { load_screenshot(&path) })
            .await,
        )
      } else {
        None
      };
      let _ = entity.update_in(cx, |this, _, cx| {
        this.choosing = false;
        if let Some(selected) = selected {
          this.screenshot_error = selected.is_none();
          if let Some(bytes) = selected {
            this.screenshot = Some(bytes);
          }
        }
        cx.notify();
      });
    })
    .detach();
  }

  fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
    if self.sending || self.choosing || self.delivered() {
      return;
    }
    let message = self.message.read(cx).value().to_string();
    let feedback = Feedback {
      kind: self.kind,
      message,
      email: Some(self.email.read(cx).value().to_string()),
      screenshot: if matches!(self.kind, FeedbackType::Problem) {
        self.screenshot.clone()
      } else {
        None
      },
      ..Default::default()
    };
    let prepared = match feedback.prepare() {
      Ok(request) => request,
      Err(error) => {
        self.retry_limit = false;
        self.invalid = Some(error);
        cx.notify();
        return;
      }
    };
    let Some(request) = retry_request(&mut self.previous, prepared) else {
      self.invalid = None;
      self.retry_limit = true;
      cx.notify();
      return;
    };
    self.retry_limit = false;
    self.invalid = None;
    self.result = None;
    self.sending = true;
    let endpoint = self.endpoint.clone();
    cx.notify();
    cx.spawn_in(window, async move |entity, cx| {
      let receipt = cx
        .background_executor()
        .spawn(async move { send(&endpoint, &request) })
        .await;
      let _ = entity.update_in(cx, |this, _, cx| {
        this.sending = false;
        if receipt == Err(SendError::Unavailable) && !this.fallback_opened {
          this.fallback_opened = true;
          cx.open_url(skyshield_core::app::BUG_REPORT_URL);
        }
        this.result = Some(receipt);
        cx.notify();
      });
    })
    .detach();
  }
}

impl Render for FeedbackForm {
  fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
    if let Some(Ok(ticket)) = &self.result {
      return div()
        .font_family(FORM_FONT)
        .flex()
        .flex_col()
        .gap_3()
        .child(div().debug_selector(|| "feedback-receipt".into()).child(
          ticket.as_ref().map_or_else(
            || t!("feedback.sent").to_string(),
            |ticket| t!("feedback.sent_ticket", ticket = ticket.as_str()).to_string(),
          ),
        ))
        .child(
          div().debug_selector(|| "feedback-cancel".into()).child(
            Button::new("feedback-cancel")
              .label(t!("feedback.close").to_string())
              .on_click(|_, window, cx| window.close_dialog(cx)),
          ),
        );
    }
    if self.confirm_new_draft {
      return div()
        .font_family(FORM_FONT)
        .flex()
        .flex_col()
        .gap_3()
        .child(t!("feedback.new_draft_warning").to_string())
        .child(
          div()
            .flex()
            .gap_2()
            .child(
              div()
                .debug_selector(|| "feedback-new-draft-cancel".into())
                .child(
                  Button::new("feedback-new-draft-cancel")
                    .label(t!("feedback.cancel").to_string())
                    .on_click(cx.listener(|this, _, _, cx| {
                      this.confirm_new_draft = false;
                      cx.notify();
                    })),
                ),
            )
            .child(
              div()
                .debug_selector(|| "feedback-new-draft-confirm".into())
                .child(
                  Button::new("feedback-new-draft-confirm")
                    .label(t!("feedback.new_draft_confirm").to_string())
                    .on_click(cx.listener(|this, _, window, cx| this.start_new_draft(window, cx))),
                ),
            ),
        );
    }
    let mut content = div()
      .font_family(FORM_FONT)
      .flex()
      .flex_col()
      .gap_3()
      .child(t!("feedback.type").to_string());
    let mut choices = div().flex().gap_2().flex_wrap();
    for (id, label, kind) in [
      (
        "feedback-problem",
        "feedback.problem",
        FeedbackType::Problem,
      ),
      ("feedback-idea", "feedback.idea", FeedbackType::Idea),
      ("feedback-other", "feedback.other", FeedbackType::Other),
    ] {
      let selected = std::mem::discriminant(&self.kind) == std::mem::discriminant(&kind);
      choices = choices.child(
        div().debug_selector(move || id.into()).child(
          Button::new(id)
            .label(t!(label).to_string())
            .disabled(self.sending || self.choosing)
            .when(selected, |button| button.primary())
            .on_click(cx.listener(move |this, _, _, cx| {
              this.kind = kind;
              cx.notify();
            })),
        ),
      );
    }
    content = content
      .child(choices)
      .child(t!("feedback.message").to_string())
      .child(
        div().debug_selector(|| "feedback-message".into()).child(
          Textarea::new(&self.message)
            .font_family(FORM_FONT)
            .aria_label(t!("feedback.message").to_string())
            .disabled(self.sending),
        ),
      )
      .child(
        div()
          .flex()
          .flex_col()
          .gap_1()
          .child(t!("feedback.email").to_string())
          .child(
            div().debug_selector(|| "feedback-email".into()).child(
              Input::new(&self.email)
                .font_family(FORM_FONT)
                .aria_label(t!("feedback.email").to_string())
                .disabled(self.sending),
            ),
          )
          .when(self.invalid == Some(FeedbackError::InvalidEmail), |field| {
            field.child(t!("feedback.invalid_email").to_string())
          }),
      );
    if matches!(self.kind, FeedbackType::Problem) {
      let mut actions = div().flex().flex_wrap().gap_2();
      if self.screenshot.is_some() {
        content = content.child(t!("feedback.screenshot_attached").to_string());
        actions = actions.child(
          div()
            .debug_selector(|| "feedback-remove-screenshot".into())
            .child(
              Button::new("feedback-remove-screenshot")
                .label(t!("feedback.remove_screenshot").to_string())
                .disabled(self.sending || self.choosing)
                .on_click(cx.listener(|this, _, _, cx| {
                  this.screenshot = None;
                  this.screenshot_error = false;
                  cx.notify();
                })),
            ),
        );
      }
      if self.screenshot_error {
        content = content.child(t!("feedback.screenshot_invalid").to_string());
      }
      content = content.child(
        actions.child(
          div()
            .debug_selector(|| "feedback-image-action".into())
            .child(
              Button::new("feedback-replace-screenshot")
                .label(if self.screenshot.is_some() {
                  t!("feedback.replace_screenshot").to_string()
                } else {
                  t!("feedback.choose_screenshot").to_string()
                })
                .disabled(self.sending || self.choosing)
                .on_click(cx.listener(|this, _, window, cx| this.choose_screenshot(window, cx))),
            ),
        ),
      );
    }
    content = content.child(t!("feedback.privacy").to_string());
    if self
      .invalid
      .as_ref()
      .is_some_and(|error| *error != FeedbackError::InvalidEmail)
    {
      content = content.child(t!("feedback.invalid_message").to_string());
    }
    if self.retry_limit {
      content = content.child(t!("feedback.retry_limit").to_string());
    }
    if self.previous.len() >= MAX_ATTEMPTED_PAYLOADS {
      content = content.child(
        div().debug_selector(|| "feedback-new-draft".into()).child(
          Button::new("feedback-new-draft")
            .label(t!("feedback.new_draft").to_string())
            .disabled(self.sending || self.choosing)
            .on_click(cx.listener(|this, _, _, cx| {
              this.confirm_new_draft = true;
              cx.notify();
            })),
        ),
      );
    }
    let failed = self.result.as_ref().is_some_and(Result::is_err);
    if failed {
      content = content.child(t!("feedback.failed").to_string());
    }
    if failed || self.retry_limit {
      content = content.child(
        div().debug_selector(|| "feedback-fallback".into()).child(
          Button::new("feedback-fallback")
            .label(t!("feedback.open_form").to_string())
            .on_click(|_, _, cx| cx.open_url(skyshield_core::app::BUG_REPORT_URL)),
        ),
      );
    }
    content.child(
      div()
        .flex()
        .gap_2()
        .child(
          div().debug_selector(|| "feedback-cancel".into()).child(
            Button::new("feedback-cancel")
              .label(t!("feedback.cancel").to_string())
              .disabled(self.sending || self.choosing)
              .on_click(|_, window, cx| window.close_dialog(cx)),
          ),
        )
        .child(
          div().debug_selector(|| "feedback-send".into()).child(
            Button::new("feedback-send")
              .primary()
              .label(if self.sending {
                t!("feedback.sending").to_string()
              } else {
                t!("feedback.send").to_string()
              })
              .disabled(self.sending || self.choosing)
              .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx))),
          ),
        ),
    )
  }
}

fn retry_request(
  previous: &mut Vec<FeedbackRequest>,
  prepared: FeedbackRequest,
) -> Option<FeedbackRequest> {
  if let Some(request) = previous.iter().find(|old| old.body() == prepared.body()) {
    return Some(request.clone());
  }
  if previous.len() >= MAX_ATTEMPTED_PAYLOADS {
    return None;
  }
  previous.push(prepared.clone());
  Some(prepared)
}

fn encode_screenshot(image: image::DynamicImage) -> Option<Vec<u8>> {
  for (max_side, quality) in [(1920, 85), (1024, 75)] {
    let resized;
    let image = if image.width().max(image.height()) > max_side {
      resized = image.resize(max_side, max_side, image::imageops::FilterType::Triangle);
      &resized
    } else {
      &image
    };
    let rgb = image.to_rgb8();
    let mut bytes = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, quality)
      .encode_image(&rgb)
      .ok()?;
    if bytes.len() <= MAX_SCREENSHOT_BYTES {
      return Some(bytes);
    }
  }
  None
}

fn load_screenshot(path: &std::path::Path) -> Option<Vec<u8>> {
  let mut bytes = Vec::new();
  std::fs::File::open(path)
    .ok()?
    .take((MAX_SCREENSHOT_BYTES + 1) as u64)
    .read_to_end(&mut bytes)
    .ok()?;
  if bytes.len() > MAX_SCREENSHOT_BYTES
    || !(bytes.starts_with(b"\x89PNG\r\n\x1a\n") || bytes.starts_with(b"\xff\xd8\xff"))
  {
    return None;
  }
  let reader = image::ImageReader::new(std::io::Cursor::new(&bytes))
    .with_guessed_format()
    .ok()?;
  let mut limits = image::Limits::default();
  limits.max_image_width = Some(4096);
  limits.max_image_height = Some(4096);
  limits.max_alloc = Some(64 * 1024 * 1024);
  let mut reader = reader;
  reader.limits(limits);
  reader.decode().ok()?;
  Some(bytes)
}

#[derive(Debug, PartialEq, Eq)]
enum SendError {
  Unavailable,
  Rejected,
}

/// Send exactly one prepared request. Any result other than HTTP 200 is unconfirmed.
fn send(endpoint: &str, request: &FeedbackRequest) -> Result<Option<String>, SendError> {
  let agent: ureq::Agent = ureq::Agent::config_builder()
    .https_only(true)
    .http_status_as_error(false)
    .max_redirects(0)
    .timeout_global(Some(Duration::from_secs(20)))
    .build()
    .into();
  let mut response = agent
    .post(endpoint)
    .header("Content-Type", "application/json")
    .header("Idempotency-Key", request.key())
    .send(request.body())
    .map_err(|_| SendError::Unavailable)?;
  let status = response.status();
  if status != 200 {
    return Err(if status.is_server_error() {
      SendError::Unavailable
    } else {
      SendError::Rejected
    });
  }
  // Older Workers returned plain text. HTTP 200 still confirms delivery.
  let body = response
    .body_mut()
    .with_config()
    .limit(512)
    .read_to_vec()
    .ok();
  Ok(body.as_deref().and_then(ticket_from_response))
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
  use gpui::{Modifiers, TestAppContext, VisualTestContext, px, size};
  use gpui_kit::component::Root;
  use skyshield_core::feedback::Feedback;

  struct Host(bool);

  impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
      let capture = self.0;
      div().size_full().child(
        div().debug_selector(|| "open-feedback".into()).child(
          Button::new("open-feedback")
            .label("Feedback")
            .on_click(move |_, window, cx| {
              open_with_capture(
                Some("http://127.0.0.1:1/feedback"),
                window,
                cx,
                |window, cx| {
                  assert!(!window.has_active_dialog(cx));
                  Task::ready(capture.then(|| image::DynamicImage::new_rgb8(2, 2)))
                },
              );
            }),
        ),
      )
    }
  }

  fn click(visual: &mut VisualTestContext, selector: &'static str) {
    visual.update(|window, cx| window.draw(cx).clear(cx));
    let bounds = visual
      .debug_bounds(selector)
      .unwrap_or_else(|| panic!("{selector} must be laid out"));
    visual.simulate_click(bounds.center(), Modifiers::default());
    visual.run_until_parked();
    visual.update(|window, cx| window.draw(cx).clear(cx));
  }

  #[gpui::test]
  fn configured_feedback_dialog_handles_interactions_and_fallback(cx: &mut TestAppContext) {
    cx.update(|cx| {
      gpui_kit::init(cx);
      cx.set_reduce_motion(true);
    });
    let (_, visual) = cx.add_window_view(|window, cx| {
      let view = cx.new(|_| Host(true));
      Root::new(view, window, cx)
    });
    visual.simulate_resize(size(px(800.), px(900.)));
    click(visual, "open-feedback");
    assert!(visual.debug_bounds("feedback-image-action").is_some());
    visual.update(|_, cx| {
      let form = cx.global::<FeedbackDraft>().0.read(cx);
      let bytes = form.screenshot.as_deref().unwrap();
      assert_eq!(image::load_from_memory(bytes).unwrap().width(), 2);
    });
    visual.update(|window, cx| window.draw(cx).clear(cx));
    assert!(visual.debug_bounds("feedback-remove-screenshot").is_some());
    click(visual, "feedback-image-action");
    assert!(visual.did_prompt_for_paths());
    visual.dispatch_action(gpui_kit::base::actions::Cancel);
    visual.update(|window, cx| window.draw(cx).clear(cx));
    assert!(visual.debug_bounds("feedback-send").is_some());
    visual.simulate_path_prompt_response(|_| None);
    visual.run_until_parked();
    visual.update(|_, cx| assert!(cx.global::<FeedbackDraft>().0.read(cx).screenshot.is_some()));
    click(visual, "feedback-remove-screenshot");
    click(visual, "feedback-cancel");
    click(visual, "open-feedback");
    assert!(visual.debug_bounds("feedback-remove-screenshot").is_none());
    let path = std::env::temp_dir().join(format!(
      "skyshield-game-feedback-replace-{}",
      std::process::id()
    ));
    std::fs::write(&path, b"invalid image").unwrap();
    click(visual, "feedback-image-action");
    visual.simulate_path_prompt_response(|_| Some(vec![path.clone()]));
    visual.run_until_parked();
    visual.update(|_, cx| {
      let form = cx.global::<FeedbackDraft>().0.read(cx);
      assert!(form.screenshot.is_none());
      assert!(form.screenshot_error);
    });
    let _ = std::fs::remove_file(path);
    click(visual, "feedback-send");
    visual.update(|_, cx| {
      assert_eq!(
        cx.global::<FeedbackDraft>().0.read(cx).invalid,
        Some(FeedbackError::InvalidMessage)
      )
    });
    click(visual, "feedback-idea");
    visual.update(|_, cx| {
      assert!(matches!(
        cx.global::<FeedbackDraft>().0.read(cx).kind,
        FeedbackType::Idea
      ))
    });
    assert!(visual.debug_bounds("feedback-image-action").is_none());
    click(visual, "feedback-problem");
    assert!(visual.debug_bounds("feedback-image-action").is_some());
    click(visual, "feedback-message");
    visual.simulate_input("test report");
    click(visual, "feedback-email");
    visual.simulate_input("user@example.org");
    visual.update(|_, cx| {
      let form = cx.global::<FeedbackDraft>().0.clone();
      form.update(cx, |form, cx| {
        form.sending = true;
        cx.notify();
      });
    });
    click(visual, "feedback-cancel");
    visual.simulate_keystrokes("escape");
    visual.dispatch_action(gpui_kit::base::actions::Cancel);
    visual.dispatch_action(gpui_kit::base::actions::Confirm { secondary: false });
    visual.simulate_click(gpui::point(px(5.), px(300.)), Modifiers::default());
    visual.update(|window, cx| window.draw(cx).clear(cx));
    assert!(visual.debug_bounds("feedback-send").is_some());
    visual.update(|_, cx| {
      let form = cx.global::<FeedbackDraft>().0.clone();
      form.update(cx, |form, cx| {
        form.sending = false;
        cx.notify();
      });
    });
    click(visual, "feedback-send");
    visual.run_until_parked();
    visual.update(|_, cx| {
      let form = cx.global::<FeedbackDraft>().0.read(cx);
      assert_eq!(form.result, Some(Err(SendError::Unavailable)));
      assert_eq!(form.previous.len(), 1);
      let body: serde_json::Value = serde_json::from_slice(form.previous[0].body()).unwrap();
      assert!(body.get("screenshot").is_none());
      assert_eq!(body["email"], "user@example.org");
    });
    click(visual, "feedback-send");
    visual.run_until_parked();
    visual.update(|_, cx| assert_eq!(cx.global::<FeedbackDraft>().0.read(cx).previous.len(), 1));
    assert_eq!(
      visual.opened_url().as_deref(),
      Some(skyshield_core::app::BUG_REPORT_URL)
    );
    click(visual, "feedback-cancel");
    click(visual, "open-feedback");
    visual.update(|_, cx| {
      let form = cx.global::<FeedbackDraft>().0.read(cx);
      assert!(matches!(form.kind, FeedbackType::Problem));
      assert_eq!(form.message.read(cx).value().as_ref(), "test report");
      assert_eq!(form.previous.len(), 1);
    });
    visual.update(|_, cx| {
      let form = cx.global::<FeedbackDraft>().0.clone();
      form.update(cx, |form, cx| {
        form.result = Some(Ok(Some("SS-000001".into())));
        cx.notify();
      });
    });
    visual.update(|window, cx| window.draw(cx).clear(cx));
    assert!(visual.debug_bounds("feedback-receipt").is_some());
    assert!(visual.debug_bounds("feedback-send").is_none());
    click(visual, "feedback-cancel");
    click(visual, "open-feedback");
    visual.update(|_, cx| {
      let form = cx.global::<FeedbackDraft>().0.read(cx);
      assert!(form.message.read(cx).value().is_empty());
      assert!(form.previous.is_empty());
    });
  }

  #[gpui::test]
  fn new_draft_requires_confirmation_and_preserves_retries_until_confirmed(
    cx: &mut TestAppContext,
  ) {
    cx.update(|cx| {
      gpui_kit::init(cx);
      cx.set_reduce_motion(true);
    });
    let (_, visual) = cx.add_window_view(|window, cx| {
      let view = cx.new(|_| Host(false));
      Root::new(view, window, cx)
    });
    visual.simulate_resize(size(px(800.), px(1200.)));
    click(visual, "open-feedback");
    visual.update(|window, cx| {
      let form = cx.global::<FeedbackDraft>().0.clone();
      form.update(cx, |form, cx| {
        form
          .message
          .update(cx, |message, cx| message.set_value("report 0", window, cx));
        for index in 0..MAX_ATTEMPTED_PAYLOADS {
          let feedback = Feedback {
            message: format!("report {index}"),
            ..Default::default()
          };
          retry_request(&mut form.previous, feedback.prepare().unwrap()).unwrap();
        }
        form.retry_limit = true;
        assert!(form.screenshot.is_none());
        form.result = Some(Err(SendError::Rejected));
        form.screenshot = Some(b"\x89PNG\r\n\x1a\n".to_vec());
        cx.notify();
      });
    });
    let key = visual.update(|_, cx| {
      cx.global::<FeedbackDraft>().0.read(cx).previous[0]
        .key()
        .to_owned()
    });
    click(visual, "feedback-send");
    visual.update(|_, cx| {
      let form = cx.global::<FeedbackDraft>().0.read(cx);
      assert!(form.retry_limit);
      assert_eq!(form.previous.len(), MAX_ATTEMPTED_PAYLOADS);
    });
    visual.dispatch_action(gpui_kit::base::actions::Cancel);
    visual.run_until_parked();
    click(visual, "open-feedback");
    click(visual, "feedback-new-draft");
    visual.update(|_, cx| {
      assert_eq!(
        cx.global::<FeedbackDraft>().0.read(cx).previous[0].key(),
        key
      )
    });
    click(visual, "feedback-new-draft-cancel");
    visual.update(|_, cx| {
      assert_eq!(
        cx.global::<FeedbackDraft>().0.read(cx).previous[0].key(),
        key
      )
    });
    click(visual, "feedback-new-draft");
    visual.dispatch_action(gpui_kit::base::actions::Cancel);
    visual.update(|window, cx| window.draw(cx).clear(cx));
    assert!(visual.debug_bounds("feedback-new-draft").is_some());
    visual.update(|_, cx| {
      assert_eq!(
        cx.global::<FeedbackDraft>().0.read(cx).previous[0].key(),
        key
      )
    });
    click(visual, "feedback-new-draft");
    click(visual, "feedback-new-draft-confirm");
    visual.update(|_, cx| {
      let form = cx.global::<FeedbackDraft>().0.read(cx);
      assert!(form.message.read(cx).value().is_empty());
      assert!(form.previous.is_empty());
      assert!(form.screenshot.is_none());
      assert!(!form.retry_limit);
      assert_eq!(form.result, None);
    });
    click(visual, "feedback-message");
    visual.simulate_input("report 0");
    click(visual, "feedback-send");
    visual.run_until_parked();
    visual.update(|_, cx| {
      let form = cx.global::<FeedbackDraft>().0.read(cx);
      assert_eq!(form.previous.len(), 1);
      assert_ne!(form.previous[0].key(), key);
    });
  }

  #[test]
  fn retry_identity_tracks_the_entire_payload() {
    let mut feedback = Feedback {
      message: "test".into(),
      ..Default::default()
    };
    let first = feedback.prepare().unwrap();
    let mut previous = vec![first.clone()];
    let retry = retry_request(&mut previous, feedback.prepare().unwrap()).unwrap();
    assert_eq!(retry.key(), first.key());
    feedback.kind = FeedbackType::Idea;
    let changed = retry_request(&mut previous, feedback.prepare().unwrap()).unwrap();
    assert_ne!(changed.key(), first.key());
    feedback.kind = FeedbackType::Problem;
    feedback.screenshot = Some(b"\x89PNG\r\n\x1a\n".to_vec());
    let attached = retry_request(&mut previous, feedback.prepare().unwrap()).unwrap();
    assert_ne!(attached.key(), first.key());
    feedback.screenshot = None;
    let reverted = retry_request(&mut previous, feedback.prepare().unwrap()).unwrap();
    assert_eq!(reverted.key(), first.key());
    feedback.kind = FeedbackType::Idea;
    assert_eq!(
      retry_request(&mut previous, feedback.prepare().unwrap())
        .unwrap()
        .key(),
      changed.key()
    );
    assert_eq!(previous.len(), 3);
  }

  #[test]
  fn retry_history_refuses_new_payloads_at_its_limit_but_keeps_old_keys() {
    let mut previous = Vec::new();
    for index in 0..MAX_ATTEMPTED_PAYLOADS {
      let feedback = Feedback {
        message: format!("report {index}"),
        ..Default::default()
      };
      assert!(retry_request(&mut previous, feedback.prepare().unwrap()).is_some());
    }
    let first_key = previous[0].key().to_owned();
    let extra = Feedback {
      message: "extra".into(),
      ..Default::default()
    };
    assert!(retry_request(&mut previous, extra.prepare().unwrap()).is_none());
    let first = Feedback {
      message: "report 0".into(),
      ..Default::default()
    };
    assert_eq!(
      retry_request(&mut previous, first.prepare().unwrap())
        .unwrap()
        .key(),
      first_key
    );
    assert_eq!(previous.len(), MAX_ATTEMPTED_PAYLOADS);
  }

  #[test]
  fn receipts_accept_short_tickets_and_ignore_legacy_plain_text() {
    assert_eq!(
      ticket_from_response(br#"{"ticket":"SS-000001"}"#).as_deref(),
      Some("SS-000001")
    );
    assert_eq!(ticket_from_response(b"Delivered"), None);
    assert_eq!(ticket_from_response(br#"{"ticket":"bad ticket"}"#), None);
  }

  #[test]
  fn invalid_image_files_are_rejected() {
    let path =
      std::env::temp_dir().join(format!("skyshield-feedback-invalid-{}", std::process::id()));
    std::fs::write(&path, b"\x89PNG\r\n\x1a\ninvalid").unwrap();
    assert!(load_screenshot(&path).is_none());
    let _ = std::fs::remove_file(path);
  }

  #[test]
  fn unencrypted_endpoints_are_not_sent() {
    let request = Feedback {
      message: "test".into(),
      ..Default::default()
    }
    .prepare()
    .unwrap();
    assert!(send("http://127.0.0.1:1/feedback", &request).is_err());
  }
}
