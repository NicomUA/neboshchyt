use crate::gui_theme::{GuiPalette, with_alpha};
use gpui::{
  Anchor, Animation, AnimationExt, AnyElement, AvailableSpace, BorderStyle, Bounds, Edges, Element,
  ElementId, GlobalElementId, Hsla, InspectorElementId, InteractiveElement, IntoElement, LayoutId,
  ParentElement, PathBuilder, Pixels, StatefulInteractiveElement, Style, Styled, Window, anchored,
  div, fill, point, px, quad, rgb, rgba, size,
};
use rust_i18n::t;
use skyshield_core::tutorial::TutorialStep;
use std::time::Duration;

const SPOTLIGHT_DURATION: Duration = Duration::from_millis(170);
const TOOLTIP_MARGIN: f32 = 12.0;
const TOOLTIP_GAP: f32 = 14.0;
const TOOLTIP_MAX_WIDTH: f32 = 320.0;
const TOOLTIP_MIN_WIDTH: f32 = 200.0;

const GAMEPLAY_SCROLL_AREA: f32 = 44.0;
const ARROW_HALF_WIDTH: f32 = 7.0;
const ARROW_DEPTH: f32 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
  pub x: f32,
  pub y: f32,
  pub width: f32,
  pub height: f32,
}

impl Rect {
  pub fn right(self) -> f32 {
    self.x + self.width
  }

  pub fn bottom(self) -> f32 {
    self.y + self.height
  }

  pub fn center_x(self) -> f32 {
    self.x + self.width * 0.5
  }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArrowSide {
  Above,
  Below,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpotlightArrow {
  pub side: ArrowSide,
  pub tip: (f32, f32),
  pub left: (f32, f32),
  pub right: (f32, f32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpotlightLayout {
  pub tooltip: Rect,
  pub arrow: Option<SpotlightArrow>,
}

fn clamp(value: f32, min: f32, max: f32) -> f32 {
  if max < min {
    min
  } else {
    value.clamp(min, max)
  }
}

pub fn spotlight_layout(
  target: Option<Rect>,
  viewport: Rect,
  tooltip_height: f32,
) -> SpotlightLayout {
  let tooltip_height = tooltip_height.min(viewport.height.max(1.0));
  let width = TOOLTIP_MAX_WIDTH
    .min(viewport.width - TOOLTIP_MARGIN * 2.0)
    .max(1.0);
  let min_x = viewport.x + TOOLTIP_MARGIN;
  let max_x = viewport.right() - TOOLTIP_MARGIN - width;
  let max_y = (viewport.bottom() - tooltip_height).max(viewport.y);
  let Some(target) = target else {
    let tooltip = Rect {
      x: clamp(viewport.center_x() - width * 0.5, min_x, max_x),
      y: clamp(
        viewport.y + (viewport.height - tooltip_height) * 0.5,
        viewport.y,
        max_y,
      ),
      width,
      height: tooltip_height,
    };
    return SpotlightLayout {
      tooltip,
      arrow: None,
    };
  };
  let x = clamp(target.center_x() - width * 0.5, min_x, max_x);
  let below_y = target.bottom() + TOOLTIP_GAP;
  let above_y = target.y - TOOLTIP_GAP - tooltip_height;
  let (y, side) = if below_y + tooltip_height <= viewport.bottom() {
    (below_y, ArrowSide::Below)
  } else if above_y >= viewport.y {
    (above_y, ArrowSide::Above)
  } else if target.y + target.height * 0.5 < viewport.y + viewport.height * 0.5 {
    (clamp(below_y, viewport.y, max_y), ArrowSide::Below)
  } else {
    (clamp(above_y, viewport.y, max_y), ArrowSide::Above)
  };
  let arrow_x = clamp(target.center_x(), x + 18.0, x + width - 18.0);
  let arrow = match side {
    ArrowSide::Below => SpotlightArrow {
      side,
      tip: (arrow_x, target.bottom() + 1.0),
      left: (arrow_x - ARROW_HALF_WIDTH, y + ARROW_DEPTH),
      right: (arrow_x + ARROW_HALF_WIDTH, y + ARROW_DEPTH),
    },
    ArrowSide::Above => SpotlightArrow {
      side,
      tip: (arrow_x, target.y - 1.0),
      left: (arrow_x - ARROW_HALF_WIDTH, y + tooltip_height - ARROW_DEPTH),
      right: (arrow_x + ARROW_HALF_WIDTH, y + tooltip_height - ARROW_DEPTH),
    },
  };
  SpotlightLayout {
    tooltip: Rect {
      x,
      y,
      width,
      height: tooltip_height,
    },
    arrow: Some(arrow),
  }
}

fn practical_spotlight_layout(
  target: Option<Rect>,
  viewport: Rect,
  height: f32,
) -> SpotlightLayout {
  let Some(target) = target else {
    let available = Rect {
      height: viewport.height - GAMEPLAY_SCROLL_AREA.min(viewport.height * 0.5),
      ..viewport
    };
    return spotlight_layout(None, available, height);
  };
  let layout = spotlight_layout(Some(target), viewport, height);
  if layout.tooltip.bottom() <= target.y || layout.tooltip.y >= target.bottom() {
    return layout;
  }

  let above = (target.y - viewport.y).max(0.0);
  let below = (viewport.bottom() - target.bottom()).max(0.0);
  if above == 0.0 && below == 0.0 {
    return layout;
  }
  let available = if above >= below {
    Rect {
      height: above,
      ..viewport
    }
  } else {
    Rect {
      y: target.bottom(),
      height: below,
      ..viewport
    }
  };
  spotlight_layout(None, available, height)
}

fn avoid_spotlight_controls(
  layout: SpotlightLayout,
  viewport: Rect,
  target: Option<Rect>,
  back: Option<Rect>,
  practical: bool,
) -> Option<SpotlightLayout> {
  let overlaps =
    |a: Rect, b: Rect| a.x < b.right() && a.right() > b.x && a.y < b.bottom() && a.bottom() > b.y;
  for target in [target, None] {
    let obstacles: Vec<Rect> = [target, back].into_iter().flatten().collect();
    if !obstacles.iter().any(|&rect| overlaps(layout.tooltip, rect)) {
      return Some(layout);
    }
    let min_width = TOOLTIP_MIN_WIDTH.min((viewport.width - TOOLTIP_MARGIN * 2.0).max(1.0));
    let mut xs = vec![viewport.x, viewport.right()];
    let mut ys = vec![viewport.y, viewport.bottom()];
    for rect in &obstacles {
      xs.extend([rect.x, rect.right()]);
      ys.extend([rect.y, rect.bottom()]);
    }
    let mut best = None;
    let mut best_area = 0.0;
    for &left in &xs {
      for &right in &xs {
        for &top in &ys {
          for &bottom in &ys {
            let width = (right - left).min(TOOLTIP_MAX_WIDTH);
            let height = (bottom - top).min(layout.tooltip.height);
            if width < min_width || height <= 0.0 {
              continue;
            }
            let rect = Rect {
              x: left,
              y: top,
              width,
              height,
            };
            let area = width * height;
            if area > best_area && !obstacles.iter().any(|&obstacle| overlaps(rect, obstacle)) {
              best = Some(rect);
              best_area = area;
            }
          }
        }
      }
    }
    if let Some(tooltip) = best {
      return Some(SpotlightLayout {
        tooltip,
        arrow: None,
      });
    }
    if practical {
      break;
    }
  }
  None
}

pub fn step_copy(step: TutorialStep) -> (String, String) {
  match step {
    TutorialStep::Objective => (
      t!("tutorial.objective_title").to_string(),
      t!("tutorial.objective_body").to_string(),
    ),
    TutorialStep::Radar => (
      t!("tutorial.radar_title").to_string(),
      t!("tutorial.radar_body").to_string(),
    ),
    TutorialStep::Help => (
      t!("tutorial.help_title").to_string(),
      t!("tutorial.help_body").to_string(),
    ),
    TutorialStep::Attempts => (
      t!("tutorial.attempts_title").to_string(),
      t!("tutorial.attempts_body").to_string(),
    ),
    TutorialStep::Countdown => (
      t!("tutorial.countdown_title").to_string(),
      t!("tutorial.countdown_body").to_string(),
    ),
    TutorialStep::Range => (
      t!("tutorial.range_title").to_string(),
      t!("tutorial.range_body").to_string(),
    ),
    TutorialStep::Options => (
      t!("tutorial.options_title").to_string(),
      t!("tutorial.options_body").to_string(),
    ),

    TutorialStep::SecondTarget => (t!("tutorial.second_target").to_string(), String::new()),
    TutorialStep::Independent => (String::new(), String::new()),
    TutorialStep::Destroy => (
      t!("tutorial.destroy_title").to_string(),
      t!("tutorial.destroy_body").to_string(),
    ),
    TutorialStep::Completed => (
      t!("tutorial.complete_title").to_string(),
      t!("tutorial.complete_body").to_string(),
    ),
  }
}

fn clamp_to_viewport(bounds: Bounds<Pixels>, viewport: Rect) -> Option<Rect> {
  let x0 = f32::from(bounds.origin.x).max(viewport.x);
  let y0 = f32::from(bounds.origin.y).max(viewport.y);
  let x1 = (f32::from(bounds.origin.x) + f32::from(bounds.size.width)).min(viewport.right());
  let y1 = (f32::from(bounds.origin.y) + f32::from(bounds.size.height)).min(viewport.bottom());
  (x1 > x0 && y1 > y0).then_some(Rect {
    x: x0,
    y: y0,
    width: x1 - x0,
    height: y1 - y0,
  })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SafeViewport {
  pub width: f32,
  pub height: f32,
  pub safe_top: f32,
  pub safe_bottom: f32,
}

pub fn spotlight_overlay(
  palette: GuiPalette,
  step: TutorialStep,
  safe: SafeViewport,
  target: Option<Bounds<Pixels>>,
  back: Option<Bounds<Pixels>>,
  action: Option<AnyElement>,
) -> AnyElement {
  let viewport = Rect {
    x: 0.0,
    y: safe.safe_top,
    width: safe.width,
    height: (safe.height - safe.safe_top - safe.safe_bottom).max(1.0),
  };
  render_spotlight(palette, step, viewport, target, back, action, false)
}

pub fn desktop_spotlight_overlay(
  palette: GuiPalette,
  step: TutorialStep,
  viewport: Rect,
  target: Option<Bounds<Pixels>>,
  back: Option<Bounds<Pixels>>,
  action: Option<AnyElement>,
) -> AnyElement {
  render_spotlight(palette, step, viewport, target, back, action, true)
}

fn render_spotlight(
  palette: GuiPalette,
  step: TutorialStep,
  viewport: Rect,
  target: Option<Bounds<Pixels>>,
  back: Option<Bounds<Pixels>>,
  action: Option<AnyElement>,
  window_coordinates: bool,
) -> AnyElement {
  let target_rect = target.and_then(|bounds| clamp_to_viewport(bounds, viewport));
  let back_rect = back.and_then(|bounds| clamp_to_viewport(bounds, viewport));
  let (title, body) = step_copy(step);
  let dim: Hsla = rgba(with_alpha(palette.background, 0xC4)).into();
  let accent: Hsla = rgb(palette.accent).into();
  let area = viewport;
  let hole = target_rect;

  let tooltip = div()
    .id("tutorial-tooltip")
    .debug_selector(|| "tutorial-tooltip".into())
    .w_full()
    .max_h_full()
    .overflow_y_scroll()
    .rounded(px(14.0))
    .bg(rgb(palette.surface))
    .border_1()
    .border_color(rgb(palette.accent))
    .px(px(14.0))
    .py(px(12.0))
    .child(
      div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(
          div()
            .flex_none()
            .font_family("Neboshchyt Pixel")
            .text_size(px(16.0))
            .text_color(rgb(palette.accent))
            .child(title),
        )
        .children((!body.is_empty()).then(|| {
          div()
            .flex_1()
            .min_h(px(0.0))
            .text_size(px(13.0))
            .text_color(rgb(palette.foreground))
            .child(body)
        }))
        .children(action.map(|action| div().flex_none().w_full().child(action))),
    )
    .into_any_element();

  let layer = div().id(("tutorial-overlay", step as usize)).absolute();
  let mut layer = if window_coordinates {
    layer.inset_0()
  } else {
    layer
      .top(px(viewport.y))
      .left(px(viewport.x))
      .w(px(viewport.width))
      .h(px(viewport.height))
  };
  if !step.is_practical() {
    if let Some(back) = back_rect {
      let blockers = [
        Rect {
          height: back.y - area.y,
          ..area
        },
        Rect {
          y: back.bottom(),
          height: area.bottom() - back.bottom(),
          ..area
        },
        Rect {
          y: back.y,
          width: back.x - area.x,
          height: back.height,
          ..area
        },
        Rect {
          x: back.right(),
          y: back.y,
          width: area.right() - back.right(),
          height: back.height,
        },
      ];
      for rect in blockers
        .into_iter()
        .filter(|rect| rect.width > 0.0 && rect.height > 0.0)
      {
        let blocker = div().w(px(rect.width)).h(px(rect.height)).occlude();
        let blocker = if window_coordinates {
          anchored()
            .anchor(Anchor::TopLeft)
            .position(point(px(rect.x), px(rect.y)))
            .child(blocker)
            .into_any_element()
        } else {
          blocker
            .absolute()
            .left(px(rect.x - area.x))
            .top(px(rect.y - area.y))
            .into_any_element()
        };
        layer = layer.child(blocker);
      }
    } else {
      layer = layer.block_mouse_except_scroll();
    }
  }
  layer
    .child(SpotlightCanvas {
      area,
      hole,
      step,
      back: back_rect,
      tooltip,
      dim,
      accent,
      window_coordinates,
    })
    .with_animation(
      ("tutorial-spotlight", step as usize),
      Animation::new(SPOTLIGHT_DURATION),
      |el, progress| el.opacity(progress),
    )
    .into_any_element()
}

// The overlay layer is positioned at the safe-area origin, so canvas paints
// need the window-coordinate offset of the canvas bounds relative to it.
fn window_offset(bounds: Bounds<Pixels>, area: Rect) -> (f32, f32) {
  (
    f32::from(bounds.origin.x) - area.x,
    f32::from(bounds.origin.y) - area.y,
  )
}

struct SpotlightCanvas {
  area: Rect,
  hole: Option<Rect>,
  step: TutorialStep,
  back: Option<Rect>,
  tooltip: AnyElement,
  dim: Hsla,
  accent: Hsla,
  window_coordinates: bool,
}

impl IntoElement for SpotlightCanvas {
  type Element = Self;

  fn into_element(self) -> Self::Element {
    self
  }
}

impl Element for SpotlightCanvas {
  type RequestLayoutState = ();
  type PrepaintState = Option<Option<SpotlightArrow>>;

  fn id(&self) -> Option<ElementId> {
    None
  }

  fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
    None
  }

  fn request_layout(
    &mut self,
    _: Option<&GlobalElementId>,
    _: Option<&InspectorElementId>,
    window: &mut Window,
    cx: &mut gpui::App,
  ) -> (LayoutId, Self::RequestLayoutState) {
    (window.request_layout(Style::default(), [], cx), ())
  }

  fn prepaint(
    &mut self,
    _: Option<&GlobalElementId>,
    _: Option<&InspectorElementId>,
    bounds: Bounds<Pixels>,
    _: &mut Self::RequestLayoutState,
    window: &mut Window,
    cx: &mut gpui::App,
  ) -> Self::PrepaintState {
    let width = TOOLTIP_MAX_WIDTH
      .min(self.area.width - TOOLTIP_MARGIN * 2.0)
      .max(1.0);
    let available = |width: f32, height: f32| {
      size(
        AvailableSpace::Definite(px(width)),
        AvailableSpace::Definite(px(height.max(1.0))),
      )
    };
    let measured = self
      .tooltip
      .layout_as_root(available(width, self.area.height), window, cx);
    let height = f32::from(measured.height);
    let layout = if self.step.is_practical() {
      practical_spotlight_layout(self.hole, self.area, height)
    } else if self.back.is_none() {
      practical_spotlight_layout(None, self.area, height)
    } else {
      spotlight_layout(self.hole, self.area, height)
    };
    let mut layout = avoid_spotlight_controls(
      layout,
      self.area,
      self.hole,
      self.back,
      self.step.is_practical(),
    )
    .unwrap_or(layout);
    let fitted = self.tooltip.layout_as_root(
      available(layout.tooltip.width, layout.tooltip.height),
      window,
      cx,
    );
    if f32::from(fitted.height) < layout.tooltip.height {
      if layout
        .arrow
        .is_some_and(|arrow| arrow.side == ArrowSide::Above)
      {
        layout.tooltip.y += layout.tooltip.height - f32::from(fitted.height);
      }
      layout.tooltip.height = f32::from(fitted.height);
    }
    let (offset_x, offset_y) = if self.window_coordinates {
      (0.0, 0.0)
    } else {
      window_offset(bounds, self.area)
    };
    self.tooltip.prepaint_at(
      point(
        px(layout.tooltip.x + offset_x),
        px(layout.tooltip.y + offset_y),
      ),
      window,
      cx,
    );
    Some(layout.arrow)
  }

  fn paint(
    &mut self,
    _: Option<&GlobalElementId>,
    _: Option<&InspectorElementId>,
    bounds: Bounds<Pixels>,
    _: &mut Self::RequestLayoutState,
    arrow: &mut Self::PrepaintState,
    window: &mut Window,
    cx: &mut gpui::App,
  ) {
    let (offset_x, offset_y) = if self.window_coordinates {
      (0.0, 0.0)
    } else {
      window_offset(bounds, self.area)
    };
    let area = self.area;
    let mut paint = |x: f32, y: f32, w: f32, h: f32| {
      if w > 0.0 && h > 0.0 {
        window.paint_quad(fill(
          Bounds {
            origin: point(px(offset_x + x), px(offset_y + y)),
            size: size(px(w), px(h)),
          },
          self.dim,
        ));
      }
    };
    match self.hole {
      Some(hole) => {
        paint(area.x, area.y, area.width, hole.y - area.y);
        paint(
          area.x,
          hole.bottom(),
          area.width,
          area.bottom() - hole.bottom(),
        );
        paint(area.x, hole.y, hole.x - area.x, hole.height);
        paint(
          hole.right(),
          hole.y,
          area.right() - hole.right(),
          hole.height,
        );
        let outline = Bounds {
          origin: point(px(offset_x + hole.x), px(offset_y + hole.y)),
          size: size(px(hole.width), px(hole.height)),
        };
        window.paint_quad(quad(
          outline,
          px(10.0),
          rgba(0x00000000),
          Edges::all(px(2.0)),
          self.accent,
          BorderStyle::Solid,
        ));
      }
      None => paint(area.x, area.y, area.width, area.height),
    }
    if let Some(Some(arrow)) = *arrow {
      let mut path = PathBuilder::fill();
      path.move_to(point(
        px(offset_x + arrow.tip.0),
        px(offset_y + arrow.tip.1),
      ));
      path.line_to(point(
        px(offset_x + arrow.left.0),
        px(offset_y + arrow.left.1),
      ));
      path.line_to(point(
        px(offset_x + arrow.right.0),
        px(offset_y + arrow.right.1),
      ));
      path.close();
      if let Ok(path) = path.build() {
        window.paint_path(path, self.accent);
      }
    }
    if arrow.is_some() {
      self.tooltip.paint(window, cx);
    }
  }
}

pub fn offer_modal(
  palette: GuiPalette,
  start_button: AnyElement,
  skip_button: AnyElement,
) -> AnyElement {
  div()
    .id("tutorial-offer-overlay")
    .occlude()
    .absolute()
    .inset_0()
    .bg(rgba(with_alpha(palette.background, 0xCC)))
    .flex()
    .items_center()
    .justify_center()
    .px(px(18.0))
    .child(
      div()
        .w_full()
        .max_w(px(360.0))
        .rounded(px(20.0))
        .bg(rgb(palette.surface))
        .border_1()
        .border_color(rgb(palette.accent))
        .p(px(22.0))
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(
          div()
            .font_family("Neboshchyt Pixel")
            .text_size(px(22.0))
            .text_color(rgb(palette.accent))
            .child(t!("tutorial.title").to_string()),
        )
        .child(
          div()
            .text_size(px(14.0))
            .text_color(rgb(palette.muted))
            .child(t!("tutorial.offer_body").to_string()),
        )
        .child(
          div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(start_button)
            .child(skip_button),
        ),
    )
    .into_any_element()
}

pub fn completion_modal(palette: GuiPalette, action: AnyElement) -> AnyElement {
  div()
    .id("tutorial-complete-overlay")
    .occlude()
    .absolute()
    .inset_0()
    .bg(rgba(with_alpha(palette.background, 0xCC)))
    .flex()
    .items_center()
    .justify_center()
    .px(px(18.0))
    .child(
      div()
        .w_full()
        .max_w(px(360.0))
        .rounded(px(20.0))
        .bg(rgb(palette.surface))
        .border_1()
        .border_color(rgb(palette.accent))
        .p(px(22.0))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(12.0))
        .child(
          div()
            .font_family("Neboshchyt Pixel")
            .text_size(px(24.0))
            .text_center()
            .text_color(rgb(palette.win))
            .child(t!("tutorial.complete_title").to_string()),
        )
        .child(
          div()
            .text_size(px(14.0))
            .text_center()
            .text_color(rgb(palette.muted))
            .child(t!("tutorial.complete_body").to_string()),
        )
        .child(div().w_full().flex().justify_center().child(action)),
    )
    .into_any_element()
}

#[cfg(test)]
mod tests;
