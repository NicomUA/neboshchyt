use std::{io::Read, time::Duration};

use crate::{
  controls::segmented::SegmentedControl,
  gui_theme::{GuiPalette, on_fill_color},
};

use futures::future::{Either, select};
use gpui::prelude::FluentBuilder;
use gpui::{
  App, AppContext, Context, Entity, Image, ImageFormat, InteractiveElement, IntoElement, ObjectFit,
  ParentElement, PathPromptOptions, Render, Styled, StyledImage, Task, Window, div, img, px, rgb,
  rgba,
};
use gpui_kit::component::{
  Disableable, WindowExt,
  button::{Button, ButtonCustomVariant, ButtonVariants},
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

pub fn open(palette: GuiPalette, window: &mut Window, cx: &mut App) {
  open_with_endpoint(FEEDBACK_ENDPOINT, palette, window, cx);
}

pub(crate) fn open_with_endpoint(
  endpoint: Option<&str>,
  palette: GuiPalette,
  window: &mut Window,
  cx: &mut App,
) {
  open_with_capture(endpoint, palette, window, cx, |window, cx| {
    capture::capture(window, cx)
  });
}

fn open_with_capture(
  endpoint: Option<&str>,
  palette: GuiPalette,
  window: &mut Window,
  cx: &mut App,
  capture: impl FnOnce(&mut Window, &mut App) -> Task<Option<image::DynamicImage>>,
) {
  let Some(endpoint) = configured_endpoint(endpoint) else {
    cx.open_url(skyshield_core::app::BUG_REPORT_URL);
    return;
  };
  if window.has_active_dialog(cx) {
    return;
  }
  if let Some(form) = cx.try_global::<FeedbackDraft>().map(|draft| &draft.0)
    && !form.read(cx).delivered()
    && form.read(cx).endpoint == endpoint
  {
    let form = form.clone();
    form.update(cx, |form, cx| {
      form.palette = palette;
      cx.notify();
    });
    show_dialog(form, palette, window, cx);
    return;
  }
  let endpoint = endpoint.to_owned();
  let pending = capture(window, cx);
  let timeout = cx.background_executor().timer(Duration::from_secs(3));
  let form = cx.new(|cx| FeedbackForm::new(endpoint, palette, None, window, cx));
  cx.set_global(FeedbackDraft(form.clone()));
  show_dialog(form.clone(), palette, window, cx);
  let form = form.downgrade();
  cx.spawn(async move |cx| {
    let screenshot = if let Either::Left((Some(image), _)) = select(pending, timeout).await {
      cx.background_executor()
        .spawn(async move { encode_screenshot(image) })
        .await
    } else {
      None
    };
    let _ = form.update(cx, |form, cx| {
      if form.capturing {
        form.screenshot = screenshot;
        form.capturing = false;
        cx.notify();
      }
    });
  })
  .detach();
}

fn show_dialog(form: Entity<FeedbackForm>, palette: GuiPalette, window: &mut Window, cx: &mut App) {
  window.open_dialog(cx, move |dialog, window, _| {
    let draft = form.clone();
    let viewport = window.viewport_size();
    let wide = f32::from(viewport.width) >= 720. && f32::from(viewport.height) >= 400.;
    dialog
      .width(px(if wide { 808. } else { 430. }))
      .centered()
      .rounded(px(18.))
      .bg(rgb(palette.surface))
      .border_color(rgb(palette.accent))
      .text_color(rgb(palette.foreground))
      .font_family(FORM_FONT)
      .title(
        div()
          .font_family("Neboshchyt Pixel")
          .text_size(px(23.))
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

struct FeedbackForm {
  endpoint: String,
  screen: Option<String>,
  palette: GuiPalette,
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
  capturing: bool,

  screenshot_error: bool,
  choosing: bool,
}

impl FeedbackForm {
  fn new(
    endpoint: String,
    palette: GuiPalette,
    screenshot: Option<Vec<u8>>,
    window: &mut Window,
    cx: &mut Context<Self>,
  ) -> Self {
    Self {
      endpoint,
      screen: window.display(cx).and_then(|display| {
        let size = display.bounds().size;
        let (width, height) = (f32::from(size.width), f32::from(size.height));
        (width.is_finite() && height.is_finite() && width > 0. && height > 0.)
          .then(|| format!("{width}x{height} logical pixels"))
      }),
      palette,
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
      capturing: true,
      screenshot_error: false,
      choosing: false,
    }
  }

  fn delivered(&self) -> bool {
    self.result.as_ref().is_some_and(Result::is_ok)
  }

  fn start_new_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
    if !self.confirm_new_draft || self.sending || self.choosing || self.capturing {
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
    if self.sending || self.choosing || self.capturing || self.delivered() {
      return;
    }
    let message = self.message.read(cx).value().to_string();
    let feedback = Feedback {
      kind: self.kind,
      message,
      email: Some(self.email.read(cx).value().to_string()),
      version: Some(env!("CARGO_PKG_VERSION").into()),
      platform: Some(
        if cfg!(any(target_os = "android", target_os = "ios")) {
          "mobile"
        } else {
          "desktop"
        }
        .into(),
      ),
      os: Some(std::env::consts::OS.into()),
      screen: self.screen.clone(),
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

fn feedback_button(id: &'static str, palette: GuiPalette, filled: bool, cx: &App) -> Button {
  let background = if filled {
    palette.accent
  } else {
    palette.surface
  };
  let foreground = if filled {
    on_fill_color(palette.accent)
  } else {
    palette.foreground
  };
  Button::new(id)
    .custom(
      ButtonCustomVariant::new(cx)
        .color(rgb(background).into())
        .foreground(rgb(foreground).into())
        .hover(
          rgb(if filled {
            background
          } else {
            palette.surface_elevated
          })
          .into(),
        )
        .active(
          rgb(if filled {
            background
          } else {
            palette.surface_elevated
          })
          .into(),
        ),
    )
    .min_h(px(44.))
    .rounded(px(12.))
    .border_1()
    .border_color(rgb(palette.accent))
}

impl Render for FeedbackForm {
  fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
    let palette = self.palette;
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
            feedback_button("feedback-cancel", palette, false, cx)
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
            .flex_wrap()
            .gap_2()
            .child(
              div()
                .debug_selector(|| "feedback-new-draft-cancel".into())
                .child(
                  feedback_button("feedback-new-draft-cancel", palette, false, cx)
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
                  feedback_button("feedback-new-draft-confirm", palette, false, cx)
                    .label(t!("feedback.new_draft_confirm").to_string())
                    .on_click(cx.listener(|this, _, window, cx| this.start_new_draft(window, cx))),
                ),
            ),
        );
    }
    let viewport = window.viewport_size();
    let wide = f32::from(viewport.width) >= 720. && f32::from(viewport.height) >= 400.;
    let mut fields = div()
      .debug_selector(|| "feedback-fields".into())
      .flex()
      .flex_col()
      .gap_3()
      .min_w_0();
    let mut screenshot_section = div()
      .debug_selector(|| "feedback-screenshot-section".into())
      .flex()
      .flex_col()
      .gap_3()
      .min_w_0();
    let options = [
      (
        "feedback-problem",
        "feedback.problem",
        FeedbackType::Problem,
      ),
      ("feedback-idea", "feedback.idea", FeedbackType::Idea),
      ("feedback-other", "feedback.other", FeedbackType::Other),
    ];
    let selected = options
      .iter()
      .position(|(_, _, kind)| std::mem::discriminant(&self.kind) == std::mem::discriminant(kind))
      .unwrap_or_default();
    let choices = SegmentedControl::new("feedback-type", selected, palette, cx.reduce_motion())
      .buttons(
        options
          .into_iter()
          .enumerate()
          .map(|(index, (id, label, kind))| {
            div()
              .debug_selector(move || id.into())
              .flex_1()
              .min_w_0()
              .child(
                Button::new(id)
                  .ghost()
                  .toggled(index == selected)
                  .label(t!(label).to_string())
                  .h(px(44.))
                  .w_full()
                  .min_w_0()
                  .px(px(2.))
                  .rounded(px(10.))
                  .text_sm()
                  .bg(rgba(0))
                  .text_color(rgb(palette.foreground))
                  .disabled(self.sending || self.choosing || self.capturing)
                  .on_click(cx.listener(move |this, _, _, cx| {
                    this.kind = kind;
                    cx.notify();
                  })),
              )
              .into_any_element()
          }),
      );
    fields = fields
      .child(
        div()
          .flex()
          .flex_col()
          .gap_1()
          .child(t!("feedback.type").to_string())
          .child(choices),
      )
      .child(
        div()
          .flex()
          .flex_col()
          .gap_1()
          .child(t!("feedback.message").to_string())
          .child(
            div().debug_selector(|| "feedback-message".into()).child(
              Textarea::new(&self.message)
                .font_family(FORM_FONT)
                .rounded(px(12.))
                .border_color(rgb(palette.accent))
                .aria_label(t!("feedback.message").to_string())
                .disabled(self.sending || self.capturing),
            ),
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
                .rounded(px(12.))
                .border_color(rgb(palette.accent))
                .aria_label(t!("feedback.email").to_string())
                .disabled(self.sending),
            ),
          )
          .when(self.invalid == Some(FeedbackError::InvalidEmail), |field| {
            field.child(t!("feedback.invalid_email").to_string())
          }),
      );
    if matches!(self.kind, FeedbackType::Problem) {
      if self.capturing {
        screenshot_section = screenshot_section.child(
          div()
            .debug_selector(|| "feedback-capture-loading".into())
            .child(format!(
              "{}: {}…",
              t!("feedback.screenshot"),
              t!("cli.loading")
            )),
        );
      }
      let mut actions = div().flex().flex_wrap().gap_2();
      if let Some(screenshot) = &self.screenshot {
        let format = if screenshot.starts_with(b"\x89PNG\r\n\x1a\n") {
          ImageFormat::Png
        } else {
          ImageFormat::Jpeg
        };
        let image = std::sync::Arc::new(Image::from_bytes(format, screenshot.clone()));
        screenshot_section = screenshot_section
          .child(t!("feedback.screenshot_attached").to_string())
          .child(
            div()
              .debug_selector(|| "feedback-screenshot-preview".into())
              .relative()
              .w_full()
              .h_32()
              .flex_shrink_0()
              .overflow_hidden()
              .child(
                img(image)
                  .debug_selector(|| "feedback-screenshot-image".into())
                  .absolute()
                  .inset_0()
                  .size_full()
                  .object_fit(ObjectFit::Contain),
              ),
          );
        actions = actions.child(
          div()
            .debug_selector(|| "feedback-remove-screenshot".into())
            .child(
              feedback_button("feedback-remove-screenshot", palette, false, cx)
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
        screenshot_section =
          screenshot_section.child(t!("feedback.screenshot_invalid").to_string());
      }
      screenshot_section = screenshot_section.child(
        actions.child(
          div()
            .debug_selector(|| "feedback-image-action".into())
            .child(
              feedback_button("feedback-replace-screenshot", palette, false, cx)
                .label(if self.screenshot.is_some() {
                  t!("feedback.replace_screenshot").to_string()
                } else {
                  t!("feedback.choose_screenshot").to_string()
                })
                .disabled(self.sending || self.choosing || self.capturing)
                .on_click(cx.listener(|this, _, window, cx| this.choose_screenshot(window, cx))),
            ),
        ),
      );
    }
    let mut content = div()
      .font_family(FORM_FONT)
      .flex()
      .flex_col()
      .gap_3()
      .child(
        div()
          .flex()
          .gap_3()
          .when(!wide, |layout| layout.flex_col())
          .child(fields.when(wide, |column| column.flex_1()))
          .when(matches!(self.kind, FeedbackType::Problem), |layout| {
            layout.child(screenshot_section.when(wide, |column| column.flex_1()))
          }),
      );
    content = content.child(
      div()
        .text_sm()
        .text_color(rgb(palette.muted))
        .child(t!("feedback.privacy").to_string()),
    );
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
          feedback_button("feedback-new-draft", palette, false, cx)
            .label(t!("feedback.new_draft").to_string())
            .disabled(self.sending || self.choosing || self.capturing)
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
          feedback_button("feedback-fallback", palette, false, cx)
            .label(t!("feedback.open_form").to_string())
            .on_click(|_, _, cx| cx.open_url(skyshield_core::app::BUG_REPORT_URL)),
        ),
      );
    }
    content.child(
      div()
        .flex()
        .flex_wrap()
        .gap_2()
        .child(
          div().debug_selector(|| "feedback-cancel".into()).child(
            feedback_button("feedback-cancel", palette, false, cx)
              .label(t!("feedback.cancel").to_string())
              .disabled(self.sending || self.choosing)
              .on_click(|_, window, cx| window.close_dialog(cx)),
          ),
        )
        .child(
          div().debug_selector(|| "feedback-send".into()).child(
            feedback_button("feedback-send", palette, true, cx)
              .label(if self.sending {
                t!("feedback.sending").to_string()
              } else {
                t!("feedback.send").to_string()
              })
              .disabled(self.sending || self.choosing || self.capturing)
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
  let config = ureq::Agent::config_builder()
    .https_only(true)
    .http_status_as_error(false)
    .max_redirects(0)
    .timeout_global(Some(Duration::from_secs(20)));
  #[cfg(target_os = "ios")]
  let config = config.tls_config(
    ureq::tls::TlsConfig::builder()
      .provider(ureq::tls::TlsProvider::NativeTls)
      .root_certs(ureq::tls::RootCerts::PlatformVerifier)
      .build(),
  );
  let agent: ureq::Agent = config.build().into();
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
                GuiPalette::new(false),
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
  fn screenshot_layout_adapts_without_overlapping_controls(cx: &mut TestAppContext) {
    cx.update(|cx| {
      gpui_kit::init(cx);
      cx.set_reduce_motion(true);
    });
    let (_, visual) = cx.add_window_view(|window, cx| {
      let view = cx.new(|_| Host(true));
      Root::new(view, window, cx)
    });
    visual.simulate_resize(size(px(1000.), px(900.)));
    click(visual, "open-feedback");
    let screenshot = encode_screenshot(image::DynamicImage::new_rgb8(1920, 1080)).unwrap();
    visual.update(|window, cx| {
      let form = cx.global::<FeedbackDraft>().0.clone();
      form.update(cx, |form, cx| {
        form.screenshot = Some(screenshot);
        cx.notify();
      });
      window.draw(cx).clear(cx);
    });
    visual.run_until_parked();
    visual.update(|window, cx| window.draw(cx).clear(cx));
    let fields = visual.debug_bounds("feedback-fields").unwrap();
    let preview = visual.debug_bounds("feedback-screenshot-preview").unwrap();
    let actions = visual.debug_bounds("feedback-remove-screenshot").unwrap();
    let image = visual.debug_bounds("feedback-screenshot-image").unwrap();
    assert_eq!(image, preview);
    assert!(preview.origin.x >= fields.origin.x + fields.size.width);
    assert!(actions.origin.y >= preview.origin.y + preview.size.height);

    visual.simulate_resize(size(px(430.), px(900.)));
    visual.update(|window, cx| window.draw(cx).clear(cx));
    let fields = visual.debug_bounds("feedback-fields").unwrap();
    let preview = visual.debug_bounds("feedback-screenshot-preview").unwrap();
    let actions = visual.debug_bounds("feedback-remove-screenshot").unwrap();
    let image = visual.debug_bounds("feedback-screenshot-image").unwrap();
    assert_eq!(image, preview);
    assert!(preview.origin.y >= fields.origin.y + fields.size.height);
    assert!(actions.origin.y >= preview.origin.y + preview.size.height);
  }

  #[gpui::test]
  fn feedback_opens_while_capture_is_pending_and_attaches_the_result(cx: &mut TestAppContext) {
    cx.update(|cx| {
      gpui_kit::init(cx);
      cx.set_reduce_motion(true);
    });
    let (_, visual) = cx.add_window_view(|window, cx| {
      let view = cx.new(|_| Host(false));
      Root::new(view, window, cx)
    });
    visual.simulate_resize(size(px(800.), px(900.)));
    let (sender, receiver) = futures::channel::oneshot::channel();
    visual.update(|window, cx| {
      open_with_capture(
        Some("https://example.com/feedback"),
        GuiPalette::new(false),
        window,
        cx,
        |window, cx| {
          assert!(!window.has_active_dialog(cx));
          cx.background_executor()
            .spawn(async move { receiver.await.ok() })
        },
      );
      assert!(window.has_active_dialog(cx));
      assert!(cx.global::<FeedbackDraft>().0.read(cx).capturing);
      window.draw(cx).clear(cx);
    });
    assert!(visual.debug_bounds("feedback-capture-loading").is_some());
    click(visual, "feedback-send");
    visual.update(|_, cx| assert!(cx.global::<FeedbackDraft>().0.read(cx).previous.is_empty()));
    sender.send(image::DynamicImage::new_rgb8(2, 2)).unwrap();
    visual.run_until_parked();
    visual.update(|window, cx| {
      let form = cx.global::<FeedbackDraft>().0.read(cx);
      assert!(!form.capturing);
      assert!(form.screenshot.is_some());
      window.draw(cx).clear(cx);
    });
    assert!(visual.debug_bounds("feedback-capture-loading").is_none());
    assert!(visual.debug_bounds("feedback-remove-screenshot").is_some());
  }

  #[gpui::test]
  fn failed_capture_preserves_closed_draft_and_allows_reopening(cx: &mut TestAppContext) {
    cx.update(|cx| {
      gpui_kit::init(cx);
      cx.set_reduce_motion(true);
    });
    let (_, visual) = cx.add_window_view(|window, cx| {
      let view = cx.new(|_| Host(false));
      Root::new(view, window, cx)
    });
    visual.simulate_resize(size(px(800.), px(900.)));
    let (sender, receiver) = futures::channel::oneshot::channel::<image::DynamicImage>();
    visual.update(|window, cx| {
      open_with_capture(
        Some("https://example.com/feedback"),
        GuiPalette::new(false),
        window,
        cx,
        |_, cx| {
          cx.background_executor()
            .spawn(async move { receiver.await.ok() })
        },
      );
    });
    click(visual, "feedback-email");
    visual.simulate_input("draft@example.com");
    click(visual, "feedback-cancel");
    drop(sender);
    visual.run_until_parked();
    visual.update(|window, cx| {
      let form = cx.global::<FeedbackDraft>().0.read(cx);
      assert!(!form.capturing);
      assert!(form.screenshot.is_none());
      assert!(!window.has_active_dialog(cx));
      open_with_capture(
        Some("https://example.com/feedback"),
        GuiPalette::new(true),
        window,
        cx,
        |_, _| panic!("reopening a draft must not capture again"),
      );
      assert!(window.has_active_dialog(cx));
      let form = cx.global::<FeedbackDraft>().0.read(cx);
      assert_eq!(form.palette, GuiPalette::new(true));
      assert_eq!(form.email.read(cx).value().as_ref(), "draft@example.com");
    });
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
    assert!(visual.debug_bounds("feedback-screenshot-preview").is_some());
    click(visual, "feedback-image-action");
    assert!(visual.did_prompt_for_paths());
    visual.dispatch_action(gpui_kit::base::actions::Cancel);
    visual.update(|window, cx| window.draw(cx).clear(cx));
    assert!(visual.debug_bounds("feedback-send").is_some());
    visual.simulate_path_prompt_response(|_| None);
    visual.run_until_parked();
    visual.update(|_, cx| assert!(cx.global::<FeedbackDraft>().0.read(cx).screenshot.is_some()));
    click(visual, "feedback-remove-screenshot");
    assert!(visual.debug_bounds("feedback-screenshot-preview").is_none());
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
    image::DynamicImage::new_rgb8(2, 2)
      .save_with_format(&path, image::ImageFormat::Png)
      .unwrap();
    click(visual, "feedback-image-action");
    visual.simulate_path_prompt_response(|_| Some(vec![path.clone()]));
    visual.run_until_parked();
    visual.update(|window, cx| window.draw(cx).clear(cx));
    assert!(visual.debug_bounds("feedback-screenshot-preview").is_some());
    click(visual, "feedback-remove-screenshot");
    assert!(visual.debug_bounds("feedback-screenshot-preview").is_none());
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
