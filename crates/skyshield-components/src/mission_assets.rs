use gpui_kit::{Image, ImageFormat, Img, RenderImage, Styled, SvgRenderer, img, px};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

pub const TARGET_SIZE: f32 = 32.0;

macro_rules! frames {
  ($prefix:literal, $($index:literal),+ $(,)?) => {
    [$(include_bytes!(concat!("../assets/neboshchyt/", $prefix, $index, ".png"))),+]
  };
}

const DAMAGE: [&[u8]; 48] = frames!(
  "sprites/target_hit_",
  "01",
  "02",
  "03",
  "04",
  "05",
  "06",
  "07",
  "08",
  "09",
  "10",
  "11",
  "12",
  "13",
  "14",
  "15",
  "16",
  "17",
  "18",
  "19",
  "20",
  "21",
  "22",
  "23",
  "24",
  "25",
  "26",
  "27",
  "28",
  "29",
  "30",
  "31",
  "32",
  "33",
  "34",
  "35",
  "36",
  "37",
  "38",
  "39",
  "40",
  "41",
  "42",
  "43",
  "44",
  "45",
  "46",
  "47",
  "48",
);
const HIT: [&[u8]; 12] = frames!(
  "fx/hit_", "00", "01", "02", "03", "04", "05", "06", "07", "08", "09", "10", "11",
);
const ACTIVE: [&[u8]; 3] = frames!("sprites/target_active_", "01", "02", "03");
const DIM: [&[u8]; 3] = frames!("sprites/target_dim_", "01", "02", "03");

type Sprite = OnceLock<Option<Arc<RenderImage>>>;

fn sprite(cache: &Sprite, bytes: &[u8]) -> Option<Img> {
  let image = cache.get_or_init(|| {
    Image::from_bytes(ImageFormat::Png, bytes.to_vec())
      .to_image_data(SvgRenderer::new(Arc::new(())))
      .ok()
  });
  image
    .as_ref()
    .map(|image| img(image.clone()).size(px(TARGET_SIZE)))
}

pub fn target_png_bytes(
  damage: Option<usize>,
  model: usize,
  active: bool,
) -> Option<&'static [u8]> {
  let model = model.min(ACTIVE.len() - 1);
  if let Some(index) = damage
    && let Some(bytes) = DAMAGE.get(index)
  {
    Some(bytes)
  } else if active {
    Some(ACTIVE[model])
  } else {
    Some(DIM[model])
  }
}

pub fn target(damage: Option<usize>, model: usize, active: bool) -> Option<Img> {
  static DAMAGED: [Sprite; DAMAGE.len()] = [const { OnceLock::new() }; DAMAGE.len()];
  static ACTIVE_FRAMES: [Sprite; ACTIVE.len()] = [const { OnceLock::new() }; ACTIVE.len()];
  static DIM_FRAMES: [Sprite; DIM.len()] = [const { OnceLock::new() }; DIM.len()];
  let model = model.min(ACTIVE.len() - 1);

  if let Some(index) = damage
    && let Some(bytes) = DAMAGE.get(index)
  {
    sprite(&DAMAGED[index], bytes)
  } else if active {
    sprite(&ACTIVE_FRAMES[model], ACTIVE[model])
  } else {
    sprite(&DIM_FRAMES[model], DIM[model])
  }
}

pub fn hit_frame(progress: f32) -> Option<Img> {
  static HIT_FRAMES: [Sprite; HIT.len()] = [const { OnceLock::new() }; HIT.len()];
  let index = ((progress * HIT.len() as f32) as usize).min(HIT.len() - 1);
  sprite(&HIT_FRAMES[index], HIT[index]).map(|frame| frame.absolute().top_0().left_0())
}

pub fn prewarm() {
  for model in 0..ACTIVE.len() {
    let _ = target(None, model, true);
    let _ = target(None, model, false);
  }
  for step in 0..HIT.len() {
    let _ = hit_frame(step as f32 / HIT.len() as f32);
  }
}

use crate::gui_theme::{GuiPalette, ease_out_cubic, guess_echo, with_alpha};
use gpui_kit::{
  Animation, AnimationExt, AnyElement, Bounds, Hsla, IntoElement, ParentElement, PathBuilder,
  Window, canvas, div, fill, point, rgb, rgba, size,
};
use rust_i18n::t;
use skyshield_core::app::MORPH_DURATION;
use skyshield_core::game::mission::{MissionState, Movement, Outcome, Phase};

pub fn page_padding(width: f32) -> f32 {
  if width < 360.0 { 12.0 } else { 16.0 }
}

pub fn radar_size(width: f32) -> f32 {
  (width - 2.0 * page_padding(width)).clamp(1.0, 340.0)
}

// Mirrors the gameplay header row: 44 px back button + 5 px padding + 1 px border.
pub const PLAY_MODE_ROW_HEIGHT: f32 = 50.0;

fn mission_title(mission: &MissionState) -> String {
  if mission.is_tutorial() {
    return t!("tutorial.title").to_string();
  }
  if mission.config().assault {
    return t!("level.assault").to_string();
  }
  mission.config().level.map_or_else(
    || t!("custom.title").to_string(),
    skyshield_core::game::Level::label,
  )
}

pub fn clock(time: Duration, palette: GuiPalette) -> AnyElement {
  let seconds = time.as_secs() + u64::from(time.subsec_nanos() > 0);
  div()
    .text_center()
    .text_sm()
    .text_color(rgb(palette.muted))
    .child(
      t!(
        "mission.time_remaining",
        time = format!("{}:{:02}", seconds / 60, seconds % 60)
      )
      .to_string(),
    )
    .into_any_element()
}

fn clock_compact(time: Duration, palette: GuiPalette) -> AnyElement {
  let seconds = time.as_secs() + u64::from(time.subsec_nanos() > 0);
  div()
    .flex_none()
    .text_sm()
    .text_color(rgb(palette.foreground))
    .child(
      t!(
        "mission.time_remaining",
        time = format!("{}:{:02}", seconds / 60, seconds % 60)
      )
      .to_string(),
    )
    .into_any_element()
}

pub fn mission_heading(mission: &MissionState, palette: GuiPalette) -> impl IntoElement {
  div()
    .font_family("Neboshchyt Pixel")
    .text_size(px(23.0))
    .text_center()
    .text_color(rgb(palette.foreground))
    .child(mission_title(mission))
}

const SWEEP_SPEED: f32 = 0.8;
const SWEEP_STEPS: usize = 12;
const SWEEP_STEP: f32 = 0.04;
const SWEEP_WIDTH: f32 = SWEEP_STEPS as f32 * SWEEP_STEP;
// Short phosphor tail, matching the beam width.
const SWEEP_TRAIL: f32 = SWEEP_WIDTH;
// First target angle before movement; the sweep starts centered on it.
const TARGET_ANGLE_OFFSET: f32 = -0.85;
const SWEEP_START: f32 = TARGET_ANGLE_OFFSET - SWEEP_WIDTH * 0.5;

// Targets light under the sweep wedge and fade over the trail behind it.
fn sweep_target_opacity(angle: f32, motion: f32) -> f32 {
  let offset = (angle - motion).rem_euclid(std::f32::consts::TAU);
  if offset <= SWEEP_WIDTH {
    1.0
  } else {
    let behind = std::f32::consts::TAU - offset;
    if behind < SWEEP_TRAIL {
      1.0 - behind / SWEEP_TRAIL
    } else {
      0.0
    }
  }
}

const PULSE_PERIOD: f32 = 2.0;
const PULSE_TRAIL: f32 = 0.16;
const PULSE_LIMIT: f32 = 0.48;
const PULSE_STEPS: usize = 12;

fn pulse_radius(time: f32) -> f32 {
  (time / PULSE_PERIOD).rem_euclid(1.0) * (PULSE_LIMIT + PULSE_TRAIL)
}

fn pulse_target_opacity(radius: f32, pulse: f32) -> f32 {
  let behind = pulse - radius;
  if (0.0..PULSE_TRAIL).contains(&behind) {
    1.0 - behind / PULSE_TRAIL
  } else {
    0.0
  }
}

fn targets_masked(phase: Phase, movement_time: Option<f32>) -> bool {
  movement_time.is_some()
    && !matches!(
      phase,
      Phase::Finished(
        Outcome::Won | Outcome::AttemptsExhausted | Outcome::TimeExpired | Outcome::Impact
      )
    )
}

// Only the active target appears on the radar during play.
fn radar_target_opacity(
  active: bool,
  hit_feedback: bool,
  masked: bool,
  angle: f32,
  motion: f32,
) -> f32 {
  if !masked {
    1.0
  } else if !active {
    0.0
  } else if hit_feedback {
    1.0
  } else {
    sweep_target_opacity(angle, motion)
  }
}

fn target_zone(min: u8, max: u8, secret: u8) -> u16 {
  let count = u16::from(max) - u16::from(min) + 1;
  let offset = u16::from(secret) - u16::from(min);
  let base = count / 4;
  let remainder = count % 4;
  let larger = (base + 1) * remainder;
  if offset < larger {
    offset / (base + 1)
  } else {
    remainder + (offset - larger) / base
  }
}

const TARGET_APPROACH: f32 = 0.002;
const TARGET_SCALE: f32 = 1.14;

fn active_target_size(radar_diameter: f32) -> f32 {
  // Reserve space for movement and the rounded, pixel-stepped ring edges.
  let half_zone_width = radar_diameter / 16.0;
  let half_approach = radar_diameter * TARGET_APPROACH * 0.5;
  let ring_edge_margin = 2.0_f32.min(radar_diameter * 0.015);
  (half_zone_width - half_approach - ring_edge_margin).max(0.0)
    * std::f32::consts::SQRT_2
    * TARGET_SCALE
}

fn active_target_radius(zone: u16, size: f32, approach: f32) -> f32 {
  size * ((zone as f32 + 0.5) / 8.0 + TARGET_APPROACH * 0.5) - approach.min(size * TARGET_APPROACH)
}

fn target_angle(index: usize, count: usize, movement: Movement, motion: f32) -> f32 {
  let ring = index / 16;
  let ring_count = (count - ring * 16).min(16);
  std::f32::consts::TAU * (index % 16) as f32 / ring_count as f32
    + ring as f32 * 0.31
    + TARGET_ANGLE_OFFSET
    + match movement {
      Movement::Slow => motion * 0.15,
      Movement::Continuous => motion * 0.50,
      _ => 0.0,
    }
}

fn target_draw_order(count: usize, active: usize) -> impl Iterator<Item = usize> {
  (0..count)
    .filter(move |&index| index != active)
    .chain((active < count).then_some(active))
}

pub fn radar(
  mission: &MissionState,
  size: f32,
  palette: GuiPalette,
  movement_time: Option<f32>,
  hit_progress: Option<f32>,
  guess_progress: Option<f32>,
) -> AnyElement {
  let center = size / 2.0;
  let count = mission.config().target_count;
  let sprite_size = if count <= 12 {
    40.0_f32.min(size * 0.14)
  } else {
    20.0_f32.min(size * 0.056)
  };
  let motion = movement_time.unwrap_or(0.0) * SWEEP_SPEED;
  let sweep_angle = motion + SWEEP_START;
  let mask_targets = targets_masked(mission.phase(), movement_time);
  let hit_feedback = mission.phase() == Phase::HitFeedback;
  let boosted = mission.radar_boosted();
  let pulse = pulse_radius(
    (movement_time.unwrap_or(0.0) - mission.boost_started().unwrap_or_default().as_secs_f32())
      .max(0.0),
  );
  let config = mission.config();
  let active_index = mission.target_index();

  let approach = if movement_time.is_some() && config.movement == Movement::OnMiss {
    mission.round().attempts.min(8) as f32 * size * TARGET_APPROACH / 8.0
  } else {
    0.0
  };
  let zone = target_zone(config.min, config.max, mission.round().secret);
  let active_radius = active_target_radius(zone, size, approach);
  let active_size = active_target_size(size);
  let targets: Vec<_> = mission.damage_ids().zip(mission.target_models()).collect();
  let sweep = gpui_kit::canvas(
    |_, _, _| (),
    move |bounds, _, window, _| {
      let cx = f32::from(bounds.center().x).round();
      let cy = f32::from(bounds.center().y).round();
      // Reach the outer rim instead of stopping inside the radar ring.
      let radius = size * 0.5 - 1.0;
      // Grid lines: stepped pixel rings instead of smooth anti-aliased circles.
      for fraction in [0.25, 0.50, 0.75] {
        paint_ring(
          window,
          cx,
          cy,
          size * fraction * 0.5,
          rgb(palette.accent).opacity(0.30).into(),
        );
      }
      // Crosshair spans the radar bounds, snapped to whole pixels.
      let left = f32::from(bounds.origin.x).round();
      let top = f32::from(bounds.origin.y).round();
      let right = left + f32::from(bounds.size.width).round();
      let bottom = top + f32::from(bounds.size.height).round();
      let mut cross = PathBuilder::stroke(px(1.0));
      cross.move_to(point(px(left), px(cy)));
      cross.line_to(point(px(right), px(cy)));
      cross.move_to(point(px(cx), px(top)));
      cross.line_to(point(px(cx), px(bottom)));
      if let Ok(path) = cross.build() {
        window.paint_path(path, rgb(palette.accent).opacity(0.25));
      }
      // Ticks snapped to whole pixels.
      let mut ticks = PathBuilder::stroke(px(1.0));
      for index in 0..32 {
        let angle = index as f32 * std::f32::consts::TAU / 32.0;
        let outer = size * 0.495;
        let inner = outer - if index % 8 == 0 { 9.0 } else { 5.0 };
        ticks.move_to(point(
          px((cx + inner * angle.cos()).round()),
          px((cy + inner * angle.sin()).round()),
        ));
        ticks.line_to(point(
          px((cx + outer * angle.cos()).round()),
          px((cy + outer * angle.sin()).round()),
        ));
      }
      if let Ok(path) = ticks.build() {
        window.paint_path(path, rgb(palette.accent));
      }
      if boosted && movement_time.is_some() {
        for step in 0..PULSE_STEPS {
          let outer =
            (pulse - PULSE_TRAIL * step as f32 / PULSE_STEPS as f32).clamp(0.0, PULSE_LIMIT);
          let inner =
            (pulse - PULSE_TRAIL * (step + 1) as f32 / PULSE_STEPS as f32).clamp(0.0, PULSE_LIMIT);
          if outer > inner {
            let opacity = 0.12 * (1.0 - (step as f32 + 0.5) / PULSE_STEPS as f32);
            paint_ring_width(
              window,
              cx,
              cy,
              size * (inner + outer) * 0.5,
              size * (outer - inner),
              rgb(palette.accent).opacity(opacity).into(),
            );
          }
        }
      } else {
        // Sweep beam with stepped pixel edges.
        let mut beam = PathBuilder::fill();
        beam.move_to(point(px(cx), px(cy)));
        for step in 0..=SWEEP_STEPS {
          let angle = sweep_angle + step as f32 * SWEEP_STEP;
          beam.line_to(point(
            px((cx + radius * angle.cos()).round()),
            px((cy + radius * angle.sin()).round()),
          ));
        }
        beam.close();
        if let Ok(path) = beam.build() {
          window.paint_path(path, rgb(palette.accent).opacity(0.12));
        }
      }
    },
  )
  .absolute()
  .size_full();
  div()
    .relative()
    .mx_auto()
    .size(px(size))
    .flex_none()
    .rounded_full()
    .border_1()
    .border_color(rgb(palette.accent))
    .bg(rgb(palette.surface_elevated))
    .flex()
    .items_center()
    .justify_center()
    .child(sweep)
    .children(
      guess_progress.map(|progress| guess_echo(palette, mission.round().proximity(), progress)),
    )
    .children(
      target_draw_order(targets.len(), active_index).filter_map(|index| {
        let (damage, model) = targets[index];
        let active = index == active_index;
        if damage.is_some() && !(active && mission.phase() == Phase::HitFeedback) {
          return None;
        }
        let ring = index / 16;
        let angle = target_angle(index, count, config.movement, motion);
        let radius = if active {
          active_radius
        } else {
          size * (if count <= 8 { 0.31 } else { 0.39 } - ring as f32 * 0.108)
        };
        let opacity = if boosted && mask_targets {
          if active {
            pulse_target_opacity(radius / size, pulse)
          } else {
            0.0
          }
        } else {
          radar_target_opacity(active, hit_feedback, mask_targets, angle, sweep_angle)
        };
        let effect_size = sprite_size;
        let sprite_size = if active { active_size } else { sprite_size };
        let origin = center - sprite_size / 2.0;
        Some(
          div()
            .absolute()
            .left(px(origin + radius * angle.cos()))
            .top(px(origin + radius * angle.sin()))
            .size(px(sprite_size))
            .opacity(opacity)
            .children(target(damage, model, active).map(|img| img.size(px(sprite_size))))
            .children(
              hit_progress
                .filter(|_| active)
                .and_then(hit_frame)
                .map(|img| {
                  div()
                    .absolute()
                    .left(px((sprite_size - effect_size) * 0.5))
                    .top(px((sprite_size - effect_size) * 0.5))
                    .child(img.size(px(effect_size)))
                }),
            ),
        )
      }),
    )
    .child(
      div()
        .absolute()
        .size(px(6.0))
        .rounded_full()
        .bg(rgb(palette.accent)),
    )
    .into_any_element()
}

// Restored base-version Home <-> Gameplay radar morph: three rings converge
// on the gameplay ring while the crosshair retracts and the sweep hands over.
pub fn radar_morph(
  palette: GuiPalette,
  from: (f32, f32, f32),
  to: (f32, f32, f32),
  to_game: bool,
  sweep_angle: f32,
) -> AnyElement {
  let (from_cx, from_cy, from_r) = from;
  let (to_cx, to_cy, to_r) = to;
  const RADAR_ALPHA: u8 = 0x38;
  const RING_ALPHA: u8 = 0xE6;
  const SWEEP_ALPHA: u8 = 0x24;
  // The logo mark's rings sit at 100/72/40 of its outer radius.
  const RING_SCALES: [f32; 3] = [1.0, 0.72, 0.40];

  let sweep_color: Hsla = rgba(with_alpha(palette.accent, SWEEP_ALPHA)).into();
  let mut layer = div().absolute().top_0().left_0().w_full().h_full();

  for (index, scale) in RING_SCALES.into_iter().enumerate() {
    let outer = index == 0;
    let (from_radius, to_radius) = if to_game {
      (from_r * scale, to_r)
    } else {
      (from_r, to_r * scale)
    };
    let (from_alpha, to_alpha) = if outer {
      if to_game {
        (RADAR_ALPHA, RING_ALPHA)
      } else {
        (RING_ALPHA, RADAR_ALPHA)
      }
    } else if to_game {
      (RADAR_ALPHA, 0)
    } else {
      (0, RADAR_ALPHA)
    };
    let (from_bw, to_bw) = if outer {
      if to_game { (2.0, 1.0) } else { (1.0, 2.0) }
    } else {
      (1.0, 1.0)
    };
    let id = ["trans-ring-0", "trans-ring-1", "trans-ring-2"][index];
    layer = layer.child(
      div()
        .absolute()
        .left(px(from_cx - from_radius))
        .top(px(from_cy - from_radius))
        .w(px(from_radius * 2.0))
        .h(px(from_radius * 2.0))
        .rounded_full()
        .border(px(from_bw))
        .border_color(rgba(with_alpha(palette.accent, from_alpha)))
        .with_animation(id, morph_anim(), move |el, d| {
          let radius = from_radius + (to_radius - from_radius) * d;
          let alpha = from_alpha as f32 + (to_alpha as f32 - from_alpha as f32) * d;
          let bw = from_bw + (to_bw - from_bw) * d;
          let cx = from_cx + (to_cx - from_cx) * d;
          let cy = from_cy + (to_cy - from_cy) * d;
          el.left(px(cx - radius))
            .top(px(cy - radius))
            .w(px(radius * 2.0))
            .h(px(radius * 2.0))
            .border(px(bw))
            .border_color(rgba(with_alpha(palette.accent, alpha as u8)))
        }),
    );
  }

  let (len_from, len_to) = if to_game {
    (from_r * 2.0, 0.0)
  } else {
    (0.0, to_r * 2.0)
  };
  let (cross_from, cross_to) = if to_game {
    (RADAR_ALPHA, 0)
  } else {
    (0, RADAR_ALPHA)
  };
  let cross_color = rgba(with_alpha(palette.accent, cross_from));

  let h_line = div()
    .absolute()
    .left(px(from_cx - len_from * 0.5))
    .top(px(from_cy - 0.5))
    .w(px(len_from))
    .h(px(1.0))
    .bg(cross_color)
    .with_animation("trans-cross-h", morph_anim(), move |el, d| {
      let len = len_from + (len_to - len_from) * d;
      let alpha = cross_from as f32 + (cross_to as f32 - cross_from as f32) * d;
      let cx = from_cx + (to_cx - from_cx) * d;
      let cy = from_cy + (to_cy - from_cy) * d;
      el.left(px(cx - len * 0.5))
        .top(px(cy - 0.5))
        .w(px(len))
        .bg(rgba(with_alpha(palette.accent, alpha as u8)))
    });

  let v_line = div()
    .absolute()
    .left(px(from_cx - 0.5))
    .top(px(from_cy - len_from * 0.5))
    .w(px(1.0))
    .h(px(len_from))
    .bg(cross_color)
    .with_animation("trans-cross-v", morph_anim(), move |el, d| {
      let len = len_from + (len_to - len_from) * d;
      let alpha = cross_from as f32 + (cross_to as f32 - cross_from as f32) * d;
      let cx = from_cx + (to_cx - from_cx) * d;
      let cy = from_cy + (to_cy - from_cy) * d;
      el.left(px(cx - 0.5))
        .top(px(cy - len * 0.5))
        .h(px(len))
        .bg(rgba(with_alpha(palette.accent, alpha as u8)))
    });

  let (side_from, side_to) = (from_r * 2.0, to_r * 2.0);
  let sweep = canvas(
    |_, _, _| (),
    move |bounds, _, window, _| {
      let cx = f32::from(bounds.origin.x) + f32::from(bounds.size.width) * 0.5;
      let cy = f32::from(bounds.origin.y) + f32::from(bounds.size.height) * 0.5;
      let r = f32::from(bounds.size.width).min(f32::from(bounds.size.height)) * 0.5;
      if r <= 0.0 {
        return;
      }
      paint_radar_sweep(window, cx, cy, r, sweep_angle, sweep_color);
    },
  )
  .absolute()
  .left(px(from_cx - side_from * 0.5))
  .top(px(from_cy - side_from * 0.5))
  .w(px(side_from))
  .h(px(side_from))
  .with_animation("trans-sweep", morph_anim(), move |el, d| {
    let side = side_from + (side_to - side_from) * d;
    let cx = from_cx + (to_cx - from_cx) * d;
    let cy = from_cy + (to_cy - from_cy) * d;
    let opacity = if to_game {
      (1.0 - (d - 0.6) / 0.4).clamp(0.0, 1.0)
    } else {
      (d / 0.4).clamp(0.0, 1.0)
    };
    el.left(px(cx - side * 0.5))
      .top(px(cy - side * 0.5))
      .w(px(side))
      .h(px(side))
      .opacity(opacity)
  });

  layer
    .child(h_line)
    .child(v_line)
    .child(sweep)
    .into_any_element()
}

/// Expanding radar ping ring overlay for transition reveals and target lock.
pub fn radar_ping_ring(
  palette: GuiPalette,
  center: (f32, f32),
  max_radius: f32,
  progress: f32,
) -> AnyElement {
  let p = progress.clamp(0.0, 1.0);
  let radius = max_radius * ease_out_cubic(p);
  let alpha = if p > 0.0 && p < 1.0 {
    ((1.0 - p) * 215.0).round() as u8
  } else {
    0
  };
  let color: Hsla = rgba(with_alpha(palette.accent, alpha)).into();
  let (cx, cy) = center;
  canvas(
    |_, _, _| (),
    move |_, _, window, _| {
      if radius > 1.0 && alpha > 0 {
        paint_ring_width(window, cx, cy, radius, 2.0, color);
      }
    },
  )
  .absolute()
  .top_0()
  .left_0()
  .size_full()
  .into_any_element()
}

/// Horizontal radar wave sweeping upward from the bottom across a panel transition.
pub fn radar_scan_bar(palette: GuiPalette, available: (f32, f32), progress: f32) -> AnyElement {
  let p = ease_out_cubic(progress.clamp(0.0, 1.0));
  let y = available.1 * (1.0 - p);
  let fade = (progress.clamp(0.0, 1.0) * std::f32::consts::PI).sin();
  let edge_alpha = (fade * 220.0).round() as u8;
  let tail_alpha = (fade * 70.0).round() as u8;
  let tail_h = 28.0;
  div()
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .child(
      div()
        .absolute()
        .left_0()
        .right_0()
        .top(px(y))
        .h(px(tail_h))
        .bg(rgba(with_alpha(palette.accent, tail_alpha))),
    )
    .child(
      div()
        .absolute()
        .left_0()
        .right_0()
        .top(px(y - 2.0))
        .h(px(2.0))
        .bg(rgba(with_alpha(palette.accent, edge_alpha))),
    )
    .into_any_element()
}

fn morph_anim() -> Animation {
  Animation::new(MORPH_DURATION).with_easing(ease_out_cubic)
}

fn paint_radar_sweep(window: &mut Window, cx: f32, cy: f32, r: f32, angle: f32, color: Hsla) {
  let mut path = PathBuilder::fill();
  path.move_to(point(px(cx), px(cy)));
  let steps = 24;
  for i in 0..=steps {
    let a = angle + (i as f32 / steps as f32) * 0.65;
    path.line_to(point(px(cx + r * a.cos()), px(cy + r * a.sin())));
  }
  path.close();
  if let Ok(path) = path.build() {
    window.paint_path(path, color);
  }
}

fn paint_ring(window: &mut Window, cx: f32, cy: f32, radius: f32, color: Hsla) {
  paint_ring_width(window, cx, cy, radius, 1.0, color);
}

fn paint_ring_width(window: &mut Window, cx: f32, cy: f32, radius: f32, width: f32, color: Hsla) {
  let mut path = PathBuilder::stroke(px(width));
  let steps = 40;
  for i in 0..=steps {
    let angle = i as f32 / steps as f32 * std::f32::consts::TAU;
    let x = (cx + radius * angle.cos()).round();
    let y = (cy + radius * angle.sin()).round();
    if i == 0 {
      path.move_to(point(px(x), px(y)));
    } else {
      path.line_to(point(px(x), px(y)));
    }
  }
  if let Ok(path) = path.build() {
    window.paint_path(path, color);
  }
}

pub fn attempt_meter(
  mission: &MissionState,
  palette: GuiPalette,
  on_clock_bounds: impl Fn(Option<gpui::Bounds<gpui::Pixels>>) + 'static,
) -> AnyElement {
  let label = skyshield_core::app::mission_attempts(mission);
  let (count, filled) = match (mission.attempt_budget(), mission.attempts_remaining()) {
    (Some(budget), Some(remaining)) => {
      let count = budget.min(20);
      (count, remaining.saturating_mul(count).div_ceil(budget))
    }
    _ => (20, 20),
  };
  let segments = meter_segments(count, filled, palette);
  let clock = mission
    .clock_seconds(Instant::now())
    .map(|seconds| clock_compact(Duration::from_secs(seconds), palette));
  let mut row = div()
    .w_full()
    .flex()
    .items_center()
    .justify_between()
    .gap(px(8.0))
    .text_sm()
    .text_color(rgb(palette.foreground))
    .child(t!("play.guesses").to_string())
    .child(segments)
    .child(label);
  let has_clock = clock.is_some();
  if let Some(clock) = clock {
    row = row.child(clock);
  }
  row
    .on_children_prepainted(move |children, _, _| {
      on_clock_bounds(if has_clock {
        children.last().copied()
      } else {
        None
      });
    })
    .into_any_element()
}

pub fn meter_segments(count: usize, filled: usize, palette: GuiPalette) -> gpui_kit::Div {
  div()
    .flex()
    .flex_1()
    .gap(px(2.0))
    .children((0..count).map(|index| {
      div()
        .flex_1()
        .h(px(8.0))
        .rounded(px(2.0))
        .bg(if index < filled {
          rgb(palette.accent)
        } else {
          rgb(palette.muted).opacity(0.35)
        })
    }))
}

pub fn register_font(cx: &mut gpui_kit::App) {
  if cx
    .text_system()
    .add_fonts(vec![std::borrow::Cow::Borrowed(include_bytes!(
      "../assets/neboshchyt/fonts/NeboshchytPixel-Regular.ttf"
    ))])
    .is_ok()
  {
    gpui_kit::component::Theme::update(cx, |theme| {
      theme.font_family = "Neboshchyt Pixel".into();
      theme.mono_font_family = theme.font_family.clone();
    });
  }
}

/// Font face for glyphs missing from Neboshchyt Pixel. Android only loads a
/// small system font set, so without an explicit chain missing glyphs render
/// blank there.
pub fn icon_font() -> gpui::Font {
  gpui::Font {
    fallbacks: Some(gpui::FontFallbacks::from_fonts(vec![
      "Roboto".into(),
      "Noto Sans".into(),
    ])),
    ..gpui::font("Neboshchyt Pixel")
  }
}

const SPLASH_LOGO: f32 = 142.0;
pub const MENU_LOGO: f32 = 94.0;
const BRAND_GAP: f32 = 12.0;
const BRAND_TITLE_HEIGHT: f32 = 44.0;
const LOADING_GAP: f32 = 18.0;
const LOADING_HEIGHT: f32 = 7.0;
pub const MENU_TOP: f32 = 12.0;
pub const MENU_BRAND_TOP: f32 = 6.0;
pub const HOME_HERO_MAX_WIDTH: f32 = 372.0;
const HOME_HERO_ASPECT: f32 = 720.0 / 396.0;
const HOME_RADAR_CY_FRAC: f32 = 0.4007;
const HOME_RADAR_R_FRAC: f32 = 0.2121;
pub const MENU_CARD_MAX_HEIGHT: f32 = 76.0;
// Hero block, compact daily card, five full-height mission cards, and section/grid gaps.
pub const MENU_MIN_HEIGHT: f32 =
  (HOME_HERO_MAX_WIDTH / HOME_HERO_ASPECT) + 44.0 + 5.0 * MENU_CARD_MAX_HEIGHT + 6.0 * 12.0;

// Leave room for two columns after viewport padding and mobile safe insets.
pub const WIDE_MIN_WIDTH: f32 = 720.0;
pub const WIDE_MIN_HEIGHT: f32 = 400.0;
pub const WIDE_CONTENT_WIDTH: f32 = 808.0;
pub const WIDE_GAP: f32 = 12.0;

pub fn wide_layout(width: f32, height: f32) -> bool {
  width >= WIDE_MIN_WIDTH && height >= WIDE_MIN_HEIGHT
}

pub fn wide_column_center(width: f32) -> f32 {
  let content_width = (width - 24.0).min(WIDE_CONTENT_WIDTH);
  (width - content_width) * 0.5 + (content_width - WIDE_GAP) * 0.25
}

#[cfg(test)]
mod tests;

pub fn home_brand_font_size(title: &str) -> f32 {
  match title.chars().count() {
    0..=10 => 22.0,
    11..=12 => 20.0,
    _ => 17.0,
  }
}

pub fn menu_logo_slot(width: f32) -> (f32, f32, f32) {
  let hero_w = (width - 24.0).clamp(0.0, HOME_HERO_MAX_WIDTH);
  let hero_h = hero_w / HOME_HERO_ASPECT;
  (
    width * 0.5,
    MENU_TOP + MENU_BRAND_TOP + hero_h * HOME_RADAR_CY_FRAC,
    hero_h * HOME_RADAR_R_FRAC,
  )
}

pub fn brand(palette: GuiPalette, splash: bool) -> AnyElement {
  brand_at_size(palette, if splash { SPLASH_LOGO } else { MENU_LOGO })
}

fn brand_at_size(palette: GuiPalette, logo_size: f32) -> AnyElement {
  static DARK: Sprite = OnceLock::new();
  static LIGHT: Sprite = OnceLock::new();
  let mark = if palette.background < 0x808080 {
    sprite(
      &DARK,
      include_bytes!("../assets/neboshchyt/branding/radar_dark.png"),
    )
  } else {
    sprite(
      &LIGHT,
      include_bytes!("../assets/neboshchyt/branding/radar_light.png"),
    )
  };
  div()
    .flex()
    .flex_col()
    .items_center()
    .justify_center()
    .gap(px(BRAND_GAP))
    .children(mark.map(|image| image.size(px(logo_size))))
    .child(
      div()
        .font_family("Neboshchyt Pixel")
        .text_size(px(36.0))
        .line_height(px(BRAND_TITLE_HEIGHT))
        .text_color(rgb(palette.foreground))
        .child(skyshield_locales::app_name()),
    )
    .into_any_element()
}

// City silhouette traced from docs/design/final/01_home.png, shared by Splash and Home.
// Rectangles are in reference pixels; the last tuple value selects the recessed tone.
type CityRect = (u16, u16, u16, u16, bool);

const CITY_BUILDINGS: [CityRect; 25] = [
  (0, 58, 16, 83, false),
  (17, 63, 26, 83, false),
  (27, 50, 51, 83, false),
  (52, 58, 59, 83, false),
  (60, 38, 93, 83, false),
  (70, 34, 83, 83, false),
  (94, 58, 99, 83, false),
  (100, 50, 122, 83, false),
  (123, 58, 143, 83, false),
  (144, 65, 164, 83, false),
  (165, 58, 177, 83, false),
  (178, 50, 192, 83, false),
  (193, 41, 230, 83, false),
  (231, 50, 245, 83, false),
  (246, 59, 272, 83, false),
  (273, 52, 295, 83, false),
  (296, 39, 324, 83, false),
  (325, 45, 330, 83, false),
  (331, 23, 352, 83, false),
  (346, 17, 352, 83, false),
  (353, 25, 356, 83, false),
  (357, 26, 364, 83, false),
  (365, 45, 394, 83, false),
  (395, 58, 407, 83, false),
  (408, 53, 427, 83, false),
];

#[derive(Clone, Copy)]
enum WindowTint {
  Warm,
  Accent,
}

#[derive(Clone, Copy)]
struct CityWindow {
  x: u16,
  y: u16,
  size: u16,
  tint: WindowTint,
  default_lit: bool,
  period_ms: u64,
  phase_ms: u64,
}

const fn window(
  x: u16,
  y: u16,
  size: u16,
  tint: WindowTint,
  default_lit: bool,
  period_ms: u64,
  phase_ms: u64,
) -> CityWindow {
  CityWindow {
    x,
    y,
    size,
    tint,
    default_lit,
    period_ms,
    phase_ms,
  }
}

const CITY_WINDOWS: [CityWindow; 10] = [
  window(69, 50, 6, WindowTint::Accent, true, 2100, 150),
  window(81, 61, 6, WindowTint::Accent, true, 2500, 630),
  window(339, 34, 6, WindowTint::Warm, true, 2300, 940),
  window(350, 42, 6, WindowTint::Warm, true, 2700, 410),
  window(40, 62, 6, WindowTint::Accent, false, 1900, 320),
  window(110, 61, 6, WindowTint::Warm, false, 2900, 1100),
  window(219, 57, 6, WindowTint::Accent, false, 2400, 780),
  window(311, 56, 6, WindowTint::Warm, false, 3100, 520),
  window(350, 52, 6, WindowTint::Accent, false, 2200, 1450),
  window(378, 56, 6, WindowTint::Warm, false, 2600, 890),
];

#[derive(Clone, Copy)]
struct CityLayout {
  width: f32,
  height: f32,
  buildings: &'static [CityRect],
  windows: &'static [CityWindow],
}

const CITY_LAYOUT: CityLayout = CityLayout {
  width: 428.0,
  height: 84.0,
  buildings: &CITY_BUILDINGS,
  windows: &CITY_WINDOWS,
};

fn blend_toward(color: u32, toward: u32, amount: f32) -> u32 {
  let amount = amount.clamp(0.0, 1.0);
  let channel = |shift: u32| {
    let from = ((toward >> shift) & 0xff) as f32;
    let to = ((color >> shift) & 0xff) as f32;
    ((from + (to - from) * amount).round() as u32) << shift
  };
  channel(16) | channel(8) | channel(0)
}

const HOME_RADAR_PERIOD_SECS: f32 = 4.2;

// (x_frac, y_frac, warm, period_ms, phase_ms) aligned to the 720x396 operator console wings.
const CONSOLE_LEDS: [(f32, f32, bool, u64, u64); 10] = [
  (0.100, 0.818, false, 1500, 0),
  (0.122, 0.818, true, 2200, 450),
  (0.335, 0.816, false, 1300, 120),
  (0.354, 0.816, true, 2000, 700),
  (0.646, 0.816, true, 1600, 260),
  (0.665, 0.816, false, 1400, 820),
  (0.790, 0.818, false, 1750, 310),
  (0.812, 0.818, false, 2350, 610),
  (0.875, 0.818, true, 1900, 180),
  (0.896, 0.848, true, 2500, 940),
];

fn console_led_lit(index: usize, elapsed: Option<Duration>, period_ms: u64, phase_ms: u64) -> bool {
  let Some(elapsed) = elapsed else {
    return index.is_multiple_of(2);
  };
  let step = (elapsed.as_millis() as u64 + phase_ms) / period_ms.max(400);
  let mut x = (index as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15)
    ^ step.wrapping_mul(0xBF58_476D_1CE4_E5B9);
  x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
  x ^= x >> 31;
  (x % 100) < 58
}

fn paint_rect(
  window: &mut Window,
  x: f32,
  y: f32,
  qw: f32,
  qh: f32,
  color: impl Into<gpui::Background>,
) {
  window.paint_quad(fill(
    Bounds {
      origin: point(px(x), px(y)),
      size: size(px(qw), px(qh)),
    },
    color,
  ));
}

fn paint_home_hero_overlay(
  window: &mut Window,
  bounds: Bounds<gpui_kit::Pixels>,
  palette: GuiPalette,
  elapsed: Option<Duration>,
  hide_radar: bool,
) {
  let ox = f32::from(bounds.origin.x);
  let oy = f32::from(bounds.origin.y);
  let w = f32::from(bounds.size.width);
  let h = f32::from(bounds.size.height);
  if w <= 0.0 || h <= 0.0 {
    return;
  }
  let sec = elapsed.map_or(0.0, |d| d.as_secs_f32());
  let is_dark = palette.background < 0x808080;
  let accent = rgb(if is_dark {
    palette.accent
  } else {
    blend_toward(0xFFFFFF, palette.accent, 0.65)
  });
  let warm = rgb(if is_dark {
    palette.warm
  } else {
    blend_toward(0xFFFFFF, palette.warm, 0.72)
  });
  let led_off = rgb(blend_toward(palette.accent, palette.background, 0.2));

  // Subtle CRT corner telemetry bars inside the glass.
  paint_rect(
    window,
    ox + w * 0.352,
    oy + h * 0.200,
    w * 0.036,
    2.0,
    accent.opacity(0.32),
  );
  paint_rect(
    window,
    ox + w * 0.352,
    oy + h * 0.222,
    w * 0.022,
    2.0,
    accent.opacity(0.20),
  );
  paint_rect(
    window,
    ox + w * 0.352,
    oy + h * 0.562,
    w * 0.024,
    2.0,
    accent.opacity(0.28),
  );
  paint_rect(
    window,
    ox + w * 0.352,
    oy + h * 0.584,
    w * 0.015,
    2.0,
    accent.opacity(0.18),
  );

  // Live animated radar inside the CRT screen (hidden during Home <-> Gameplay morph).
  if !hide_radar {
    let cx = ox + w * 0.5;
    let cy = oy + h * HOME_RADAR_CY_FRAC;
    let r = h * HOME_RADAR_R_FRAC;
    let sweep = if elapsed.is_some() {
      (-std::f32::consts::FRAC_PI_4 + (sec / HOME_RADAR_PERIOD_SECS) * std::f32::consts::TAU)
        .rem_euclid(std::f32::consts::TAU)
    } else {
      -std::f32::consts::FRAC_PI_4
    };

    paint_ring_width(window, cx, cy, r * 0.34, 1.0, accent.opacity(0.34).into());
    paint_ring_width(window, cx, cy, r * 0.67, 1.0, accent.opacity(0.34).into());

    let mut cross = PathBuilder::stroke(px(1.0));
    cross.move_to(point(px(cx - r), px(cy)));
    cross.line_to(point(px(cx + r), px(cy)));
    cross.move_to(point(px(cx), px(cy - r)));
    cross.line_to(point(px(cx), px(cy + r)));
    if let Ok(path) = cross.build() {
      window.paint_path(path, accent.opacity(0.26));
    }

    paint_ring_width(window, cx, cy, r, 1.8, accent.into());

    let mut ticks = PathBuilder::stroke(px(1.2));
    for i in 0..12 {
      let a = (i as f32 / 12.0) * std::f32::consts::TAU;
      let (ca, sa) = (a.cos(), a.sin());
      ticks.move_to(point(px(cx + (r - 2.5) * ca), px(cy + (r - 2.5) * sa)));
      ticks.line_to(point(px(cx + (r + 1.8) * ca), px(cy + (r + 1.8) * sa)));
    }
    if let Ok(path) = ticks.build() {
      window.paint_path(path, accent);
    }

    // Phosphor trailing sweep wedge (lags behind the leading line).
    paint_radar_sweep(
      window,
      cx,
      cy,
      r - 1.0,
      sweep - 0.65,
      accent.opacity(0.18).into(),
    );
    paint_radar_sweep(
      window,
      cx,
      cy,
      r - 1.0,
      sweep - 0.28,
      accent.opacity(0.12).into(),
    );

    let mut beam = PathBuilder::stroke(px(1.5));
    beam.move_to(point(px(cx), px(cy)));
    beam.line_to(point(
      px(cx + (r - 1.0) * sweep.cos()),
      px(cy + (r - 1.0) * sweep.sin()),
    ));
    if let Ok(path) = beam.build() {
      window.paint_path(path, accent);
    }

    // Two calm radar blips (1 warm, 1 accent) that flare as the beam crosses them.
    let blips = [
      (-0.62_f32, 0.62_f32, true, 3.0_f32),
      (2.35, 0.56, false, 2.5),
    ];
    for (angle, dist, is_warm, sz) in blips {
      let pulse = if elapsed.is_some() {
        let diff = (sweep - angle).rem_euclid(std::f32::consts::TAU);
        (-diff * 1.4).exp().max(0.28)
      } else {
        0.95
      };
      let bx = cx + angle.cos() * (r * dist);
      let by = cy + angle.sin() * (r * dist);
      let col = if is_warm { warm } else { accent };
      paint_rect(
        window,
        bx - sz * 1.1,
        by - sz * 1.1,
        sz * 2.2,
        sz * 2.2,
        col.opacity(0.24 * pulse),
      );
      paint_rect(
        window,
        bx - sz * 0.5,
        by - sz * 0.5,
        sz,
        sz,
        col.opacity(0.35 + 0.65 * pulse),
      );
    }

    // Center hub dot.
    paint_rect(window, cx - 2.5, cy - 2.5, 5.0, 5.0, accent);
  }

  // Mini-oscilloscope live wave on the left console wing.
  let osc_x = ox + w * 0.264;
  let osc_y = oy + h * 0.806;
  let osc_w = w * 0.046;
  let osc_h = h * 0.050;
  let mut wave = PathBuilder::stroke(px(1.2));
  let samples = 14;
  for i in 0..=samples {
    let t = i as f32 / samples as f32;
    let px_x = osc_x + t * osc_w;
    let phase = if elapsed.is_some() { sec * 3.2 } else { 0.8 };
    let px_y = osc_y + osc_h * (0.5 + 0.34 * (t * std::f32::consts::TAU * 1.5 - phase).sin());
    if i == 0 {
      wave.move_to(point(px(px_x), px(px_y)));
    } else {
      wave.line_to(point(px(px_x), px(px_y)));
    }
  }
  if let Ok(path) = wave.build() {
    window.paint_path(path, accent.opacity(0.85));
  }

  // Subtle console wing LED indicators.
  let led_w = (w * 0.0085).clamp(2.5, 4.0);
  let led_h = (h * 0.012).clamp(2.0, 3.0);
  for (i, &(lx, ly, is_warm, period, phase)) in CONSOLE_LEDS.iter().enumerate() {
    let x = ox + w * lx;
    let y = oy + h * ly;
    if console_led_lit(i, elapsed, period, phase) {
      let col = if is_warm { warm } else { accent };
      paint_rect(
        window,
        x - 1.0,
        y - 1.0,
        led_w + 2.0,
        led_h + 2.0,
        col.opacity(0.24),
      );
      paint_rect(window, x, y, led_w, led_h, col);
    } else {
      paint_rect(window, x, y, led_w, led_h, led_off);
    }
  }

  // Thin rising pixel steam above the coffee mug on the left wing.
  let mug_x = ox + w * 0.176;
  let mug_y = oy + h * 0.848;
  for i in 0..3 {
    let cycle = if elapsed.is_some() {
      (sec * 0.55 + i as f32 * 0.33).fract()
    } else {
      0.2 + i as f32 * 0.28
    };
    let sy = mug_y - 3.0 - cycle * (h * 0.09);
    let drift = if elapsed.is_some() {
      (sec * 2.1 + i as f32 * 2.0).sin() * 2.0
    } else {
      (i as f32 - 1.0) * 1.5
    };
    let alpha = (1.0 - cycle) * 0.42;
    if alpha > 0.04 {
      paint_rect(window, mug_x + drift, sy, 2.0, 2.0, accent.opacity(alpha));
    }
  }
}

fn paint_home_hero_wings(
  window: &mut Window,
  bounds: Bounds<gpui_kit::Pixels>,
  center_width: f32,
  palette: GuiPalette,
  elapsed: Option<Duration>,
) {
  let ox = f32::from(bounds.origin.x);
  let oy = f32::from(bounds.origin.y);
  let total_w = f32::from(bounds.size.width);
  let h = f32::from(bounds.size.height);
  let wing_w = (total_w - center_width) * 0.5;
  if wing_w < 18.0 || h <= 0.0 {
    return;
  }

  let is_dark = palette.background < 0x808080;
  let (bezel_outer, bezel_mid, bezel_hi, panel_dark, desk_top, desk_lip, desk_base) = if is_dark {
    (
      rgb(0x1C242A),
      rgb(0x2A343A),
      rgb(0x404E56),
      rgb(0x12181D),
      rgb(0x343E44),
      rgb(0x262E34),
      rgb(0x181E23),
    )
  } else {
    (
      rgb(0x526A75),
      rgb(0x738E9A),
      rgb(0x9CB5BF),
      rgb(0x637E8A),
      rgb(0x8FA9B4),
      rgb(0x77929E),
      rgb(0x4E6671),
    )
  };
  let screen_bg = rgb(0x0B1217);
  let accent = rgb(if is_dark {
    palette.accent
  } else {
    blend_toward(0xFFFFFF, palette.accent, 0.65)
  });
  let warm = rgb(if is_dark {
    palette.warm
  } else {
    blend_toward(0xFFFFFF, palette.warm, 0.72)
  });
  let accent_dim = accent.opacity(0.32);
  let led_off = rgb(blend_toward(palette.accent, palette.background, 0.22));
  let sec = elapsed.map_or(0.0, |d| d.as_secs_f32());

  // Align wing desk heights to the 720x396 center PNG desk profile.
  let desk_top_y = oy + h * 0.770;
  let desk_mid_y = oy + h * 0.900;
  let desk_bot_y = oy + h;
  let desk_upper_h = (desk_mid_y - desk_top_y).max(8.0);
  let desk_lower_h = (desk_bot_y - desk_mid_y).max(6.0);
  // Tuck inner wing edges beneath the feathered outer 5% of the center PNG.
  let overlap = center_width * 0.075;

  for is_left in [true, false] {
    let x0 = if is_left {
      ox
    } else {
      ox + total_w - wing_w - overlap
    };
    let w = wing_w + overlap;
    let x1 = x0 + w;

    // Upper sloped console body and crisp end-cap flush with mission cards.
    paint_rect(
      window,
      x0 + 2.0,
      desk_top_y,
      w - 4.0,
      desk_upper_h,
      panel_dark,
    );
    paint_rect(window, x0 + 2.0, desk_top_y, w - 4.0, 2.0, bezel_hi);
    // Lower wrist-rest surface with crisp bottom trim aligned to the hero bottom edge.
    paint_rect(window, x0, desk_mid_y, w, desk_lower_h, desk_lip);
    paint_rect(window, x0 + 1.0, desk_mid_y, w - 2.0, 2.0, desk_top);
    paint_rect(window, x0, desk_bot_y - 2.0, w, 2.0, desk_base);
    paint_rect(window, x0, desk_bot_y - 1.0, w, 1.0, bezel_outer);
    if is_left {
      paint_rect(window, x0, desk_mid_y, 2.0, desk_lower_h, bezel_outer);
      paint_rect(
        window,
        x0 + 1.0,
        desk_top_y + 2.0,
        3.0,
        desk_upper_h - 2.0,
        bezel_outer,
      );
    } else {
      paint_rect(window, x1 - 2.0, desk_mid_y, 2.0, desk_lower_h, bezel_outer);
      paint_rect(
        window,
        x1 - 4.0,
        desk_top_y + 2.0,
        3.0,
        desk_upper_h - 2.0,
        bezel_outer,
      );
    }

    // Visible wing span outside the center PNG overlap.
    let vis_x0 = if is_left {
      ox + 6.0
    } else {
      ox + total_w - wing_w + 4.0
    };
    let vis_w = (wing_w - 10.0).max(0.0);
    if vis_w >= 48.0 {
      let mid_x = vis_x0 + vis_w * 0.52;
      paint_rect(
        window,
        mid_x,
        desk_top_y + 2.0,
        2.0,
        desk_bot_y - desk_top_y - 5.0,
        bezel_outer,
      );

      // Console wing LEDs + switches.
      let led_start = if is_left { mid_x + 8.0 } else { vis_x0 + 8.0 };
      let led_span = (vis_w * 0.40).min(64.0);
      let step_x = (led_span / 4.0).max(10.0);
      for j in 0..4 {
        let lx = led_start + j as f32 * step_x;
        let idx = usize::from(!is_left) * 4 + j + 20;
        let lit = console_led_lit(idx, elapsed, 1500 + j as u64 * 280, j as u64 * 210);
        let col = if (is_left && j == 3) || (!is_left && j == 1) {
          warm
        } else {
          accent
        };
        paint_rect(
          window,
          lx,
          desk_top_y + 6.0,
          4.0,
          3.0,
          if lit { col } else { led_off },
        );
        paint_rect(window, lx - 1.0, desk_top_y + 13.0, 6.0, 4.0, bezel_mid);
      }

      // Recessed telemetry sub-panel on the outer half of each wing.
      let (sx0, sw) = if is_left {
        (vis_x0 + 6.0, (mid_x - vis_x0 - 12.0).max(20.0))
      } else {
        (mid_x + 8.0, (vis_x0 + vis_w - mid_x - 14.0).max(20.0))
      };
      let sy0 = desk_top_y + 5.0;
      let sh = (desk_upper_h - 9.0).max(10.0);
      paint_rect(window, sx0 - 1.0, sy0 - 1.0, sw + 2.0, sh + 2.0, bezel_mid);
      paint_rect(window, sx0, sy0, sw, sh, screen_bg);
      if is_left {
        let count = ((sw - 6.0) / 5.0).floor().clamp(4.0, 12.0) as usize;
        for i in 0..count {
          let phase = i as f32 * 0.9 + if elapsed.is_some() { sec * 2.2 } else { 0.4 };
          let frac = 0.28 + 0.62 * (0.5 + 0.5 * phase.sin());
          let bh = (sh - 3.0) * frac;
          let bx = sx0 + 3.0 + i as f32 * 5.0;
          paint_rect(window, bx, sy0 + sh - 1.0 - bh, 3.0, bh, accent_dim);
          paint_rect(
            window,
            bx,
            sy0 + sh - 1.0 - bh,
            3.0,
            2.0,
            if i == count / 3 { warm } else { accent },
          );
        }
      } else {
        for (row, base_frac) in [0.74_f32, 0.48, 0.62].into_iter().enumerate() {
          let ry = sy0 + 3.0 + row as f32 * ((sh - 5.0) / 3.0);
          paint_rect(window, sx0 + 3.0, ry, sw - 6.0, 2.0, accent.opacity(0.14));
          let wobble = if elapsed.is_some() {
            (sec * (1.4 + row as f32 * 0.5) + row as f32).sin() * 0.12
          } else {
            0.0
          };
          let bw = ((sw - 6.0) * (base_frac + wobble).clamp(0.15, 0.95)).max(4.0);
          paint_rect(
            window,
            sx0 + 3.0,
            ry,
            bw,
            2.0,
            if row == 1 { warm } else { accent },
          );
        }
      }
    }

    // Medium flanking telemetry monitors (~42% of hero height) when there is room.
    if wing_w >= 88.0 {
      let mw = (wing_w - 28.0).clamp(72.0, 150.0);
      let mh = (h * 0.42).clamp(62.0, 92.0);
      let mx0 = if is_left {
        ox + (wing_w - mw) * 0.5
      } else {
        ox + total_w - wing_w + (wing_w - mw) * 0.5
      };
      let my1 = desk_top_y - 5.0;
      let my0 = my1 - mh;
      let mcx = mx0 + mw * 0.5;

      // Monitor stand + stepped pixel bezel.
      paint_rect(window, mcx - 14.0, my1, 28.0, 5.0, bezel_outer);
      paint_rect(window, mx0 + 3.0, my0, mw - 6.0, mh, bezel_outer);
      paint_rect(window, mx0, my0 + 3.0, mw, mh - 6.0, bezel_outer);
      paint_rect(window, mx0 + 4.0, my0 + 2.0, mw - 8.0, mh - 4.0, bezel_mid);
      paint_rect(window, mx0 + 6.0, my0 + 2.0, mw - 12.0, 2.0, bezel_hi);

      // Dark CRT screen glass + power LEDs on lower bezel.
      let sx0 = mx0 + 7.0;
      let sy0 = my0 + 7.0;
      let sw = mw - 14.0;
      let sh = mh - 16.0;
      paint_rect(window, sx0, sy0, sw, sh, screen_bg);
      paint_rect(window, mx0 + mw - 18.0, my1 - 5.0, 4.0, 2.0, accent);
      paint_rect(window, mx0 + mw - 12.0, my1 - 5.0, 4.0, 2.0, warm);

      if is_left {
        // Left monitor: telemetry header dashes + live breathing spectrum bars.
        paint_rect(
          window,
          sx0 + 5.0,
          sy0 + 5.0,
          sw * 0.30,
          2.0,
          accent.opacity(0.35),
        );
        paint_rect(
          window,
          sx0 + 5.0,
          sy0 + 9.0,
          sw * 0.18,
          2.0,
          accent.opacity(0.22),
        );
        let count = ((sw - 12.0) / 8.0).floor().clamp(6.0, 14.0) as usize;
        let bar_step = (sw - 12.0) / count as f32;
        let bar_w = (bar_step - 3.0).clamp(3.0, 5.0);
        let max_bh = (sh - 20.0).max(12.0);
        for i in 0..count {
          let phase = i as f32 * 0.78 + if elapsed.is_some() { sec * 1.9 } else { 0.6 };
          let wave = 0.5 + 0.5 * phase.sin();
          let wave2 =
            0.5 + 0.5 * (i as f32 * 1.45 - if elapsed.is_some() { sec * 1.1 } else { 0.2 }).cos();
          let frac = (0.20 + 0.76 * (0.65 * wave + 0.35 * wave2)).clamp(0.15, 0.96);
          let bh = max_bh * frac;
          let bx = sx0 + 6.0 + i as f32 * bar_step;
          let by = sy0 + sh - 5.0 - bh;
          paint_rect(window, bx, by, bar_w, bh, accent_dim);
          paint_rect(
            window,
            bx,
            by,
            bar_w,
            2.5,
            if i == count / 3 { warm } else { accent },
          );
        }
      } else {
        // Right monitor: subtle tactical grid + live waveform + 2 target blips.
        let grid_col = accent.opacity(0.12);
        for row in 1..4 {
          let gy = sy0 + sh * (row as f32 / 4.0);
          paint_rect(window, sx0 + 4.0, gy, sw - 8.0, 1.0, grid_col);
        }
        for col in 1..5 {
          let gx = sx0 + sw * (col as f32 / 5.0);
          paint_rect(window, gx, sy0 + 4.0, 1.0, sh - 8.0, grid_col);
        }
        let mut trace = PathBuilder::stroke(px(1.6));
        let samples = 24;
        let phase = if elapsed.is_some() { sec * 2.4 } else { 0.5 };
        for i in 0..=samples {
          let t = i as f32 / samples as f32;
          let px_x = sx0 + 5.0 + t * (sw - 10.0);
          let px_y = sy0 + sh * (0.5 + 0.24 * (t * std::f32::consts::TAU * 1.6 - phase).sin());
          if i == 0 {
            trace.move_to(point(px(px_x), px(px_y)));
          } else {
            trace.line_to(point(px(px_x), px(px_y)));
          }
        }
        if let Ok(path) = trace.build() {
          window.paint_path(path, accent.opacity(0.9));
        }
        let pulse = if elapsed.is_some() {
          0.55 + 0.45 * (sec * 2.6).sin().abs()
        } else {
          0.9
        };
        paint_rect(
          window,
          sx0 + sw * 0.24,
          sy0 + sh * 0.28,
          4.0,
          4.0,
          warm.opacity(pulse),
        );
        paint_rect(
          window,
          sx0 + sw * 0.74,
          sy0 + sh * 0.66,
          4.0,
          4.0,
          accent.opacity(0.55 + 0.45 * (1.0 - pulse)),
        );
      }
    }
  }
}

pub fn home_operator_hero(
  palette: GuiPalette,
  available_width: f32,
  elapsed: Option<Duration>,
  hide_radar: bool,
  opacity: f32,
) -> AnyElement {
  static DARK: Sprite = OnceLock::new();
  static LIGHT: Sprite = OnceLock::new();
  let is_dark = palette.background < 0x808080;
  let base = if is_dark {
    sprite(
      &DARK,
      include_bytes!("../assets/neboshchyt/branding/home_operator_dark.png"),
    )
  } else {
    sprite(
      &LIGHT,
      include_bytes!("../assets/neboshchyt/branding/home_operator_light.png"),
    )
  };
  let hero_w = (available_width - 24.0).clamp(240.0, HOME_HERO_MAX_WIDTH);
  let hero_h = hero_w / HOME_HERO_ASPECT;
  let title = skyshield_locales::app_name();
  let font_size = home_brand_font_size(&title);
  let plate_bg = if is_dark {
    blend_toward(palette.surface, palette.background, 0.72)
  } else {
    0x0D222D
  };
  let plate_fg = if is_dark {
    palette.foreground
  } else {
    0xEEF7F9
  };
  let marquee_accent = if is_dark {
    palette.accent
  } else {
    blend_toward(0xFFFFFF, palette.accent, 0.65)
  };

  let marquee = div()
    .absolute()
    .top(px(hero_h * 0.02))
    .left_0()
    .right_0()
    .flex()
    .justify_center()
    .child(
      div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .px(px(9.0))
        .py(px(2.0))
        .rounded(px(3.0))
        .bg(rgb(plate_bg))
        .border_1()
        .border_color(rgb(marquee_accent).opacity(0.65))
        .child(div().size(px(3.5)).bg(rgb(marquee_accent)))
        .child(
          div()
            .font_family("Neboshchyt Pixel")
            .text_size(px(font_size))
            .line_height(px(font_size + 2.0))
            .text_color(rgb(plate_fg))
            .child(title),
        )
        .child(div().size(px(3.5)).bg(rgb(marquee_accent))),
    );

  let center = div()
    .relative()
    .w(px(hero_w))
    .h(px(hero_h))
    .flex_none()
    .children(base.map(|image| image.size_full()))
    .child(
      canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
          paint_home_hero_overlay(window, bounds, palette, elapsed, hide_radar);
        },
      )
      .absolute()
      .top_0()
      .left_0()
      .size_full(),
    )
    .child(marquee);

  div()
    .relative()
    .w_full()
    .h(px(hero_h))
    .flex_none()
    .flex()
    .justify_center()
    .opacity(opacity)
    .child(
      canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
          paint_home_hero_wings(window, bounds, hero_w, palette, elapsed);
        },
      )
      .absolute()
      .top_0()
      .left_0()
      .size_full(),
    )
    .child(center)
    .into_any_element()
}

pub fn home_city(
  palette: GuiPalette,
  elapsed: Option<Duration>,
  bottom: f32,
  opacity: f32,
) -> AnyElement {
  div()
    .absolute()
    .bottom(px(bottom))
    .left_0()
    .right_0()
    .mx_auto()
    .w_full()
    .max_w(px(WIDE_CONTENT_WIDTH))
    .opacity(opacity)
    .child(city(palette, CITY_LAYOUT, elapsed, 1.0))
    .into_any_element()
}

fn window_bucket_lit(index: usize, window: CityWindow, step: u64) -> bool {
  if step == 0 {
    return window.default_lit;
  }
  let mut x = (index as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15)
    ^ step.wrapping_mul(0xBF58_476D_1CE4_E5B9);
  x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
  x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
  x ^= x >> 31;
  let threshold = if window.default_lit { 72 } else { 36 };
  (x % 100) < threshold
}

fn window_lit_factor(index: usize, window: CityWindow, elapsed: Option<Duration>) -> f32 {
  let Some(elapsed) = elapsed else {
    return if window.default_lit { 1.0 } else { 0.0 };
  };
  let ms = elapsed.as_millis() as u64 + window.phase_ms;
  let period = window.period_ms.max(400);
  let step = ms / period;
  let into_step = ms % period;
  let curr = if window_bucket_lit(index, window, step) {
    1.0
  } else {
    0.0
  };
  let prev = if step == 0 {
    curr
  } else if window_bucket_lit(index, window, step - 1) {
    1.0
  } else {
    0.0
  };
  let fade_ms = 220;
  if into_step < fade_ms {
    let t = into_step as f32 / fade_ms as f32;
    prev + (curr - prev) * t
  } else {
    curr
  }
}

fn city(
  palette: GuiPalette,
  layout: CityLayout,
  elapsed: Option<Duration>,
  base_opacity: f32,
) -> AnyElement {
  let base_opacity = base_opacity.clamp(0.0, 1.0);
  let tones = if palette.background < 0x808080 {
    [0x02141F, 0x041A27]
  } else {
    [0x93B4BE, 0xA8C2CC]
  };
  let tones = tones.map(|color| blend_toward(color, palette.background, base_opacity));
  let dim = blend_toward(palette.accent, tones[0], 0.28);
  let width = layout.width;
  let height = layout.height;
  let buildings = layout.buildings;
  let windows = layout.windows;
  canvas(
    |_, _, _| (),
    move |bounds, _, window, _| {
      let origin_x = f32::from(bounds.origin.x);
      let origin_y = f32::from(bounds.origin.y);
      let scale_x = f32::from(bounds.size.width) / width;
      let scale_y = f32::from(bounds.size.height) / height;
      let mut paint = |x: f32, y: f32, rect_width: f32, rect_height: f32, color| {
        window.paint_quad(fill(
          Bounds {
            origin: point(px(origin_x + x * scale_x), px(origin_y + y * scale_y)),
            size: size(px(rect_width * scale_x), px(rect_height * scale_y)),
          },
          color,
        ));
      };
      // Soft atmospheric teal horizon glow behind the dark skyline, matching 01_home.png.
      for step in 0..8 {
        let t = (step + 1) as f32 / 8.0;
        let y = 4.0 + (height - 4.0) * (step as f32 / 8.0);
        paint(
          0.0,
          y,
          width,
          height - y,
          rgb(palette.accent).opacity(0.022 * t * base_opacity),
        );
      }
      for &(x0, y0, x1, y1, recessed) in buildings {
        let bx = f32::from(x0);
        let by = f32::from(y0);
        let bw = f32::from(x1 - x0 + 1) + 0.5;
        let bh = f32::from(y1 - y0 + 1);
        paint(bx, by, bw, bh, rgb(tones[usize::from(recessed)]));
      }
      for (index, &window_slot) in windows.iter().enumerate() {
        let lit_factor = window_lit_factor(index, window_slot, elapsed);
        let lit_color = match window_slot.tint {
          WindowTint::Warm => palette.warm,
          WindowTint::Accent => palette.accent,
        };
        let window_size = f32::from(window_slot.size);
        let wx = f32::from(window_slot.x);
        let wy = f32::from(window_slot.y);
        if lit_factor > 0.01 {
          let color = blend_toward(lit_color, dim, lit_factor);
          paint(
            wx - 2.0,
            wy - 2.0,
            window_size + 4.0,
            window_size + 4.0,
            rgb(lit_color).opacity(0.22 * lit_factor),
          );
          let dw = (window_size * (0.7 + 0.3 * lit_factor)).round();
          paint(
            wx + (window_size - dw) * 0.5,
            wy,
            dw,
            window_size,
            rgb(color),
          );
        } else {
          let dw = (window_size * 0.7).round();
          paint(wx + (window_size - dw) * 0.5, wy, dw, window_size, rgb(dim));
        }
      }
      // Fade left and right edges into the background so wide windows never show a clipped box.
      let fade_w = 56.0;
      let steps = 12;
      for step in 0..steps {
        let frac = 1.0 - step as f32 / steps as f32;
        let strip_w = fade_w * frac;
        let alpha = 0.22 * frac;
        paint(
          0.0,
          0.0,
          strip_w,
          height,
          rgb(palette.background).opacity(alpha),
        );
        paint(
          width - strip_w,
          0.0,
          strip_w,
          height,
          rgb(palette.background).opacity(alpha),
        );
      }
    },
  )
  .w_full()
  .aspect_ratio(width / height)
  .into_any_element()
}

fn flying_brand_center(width: f32, _height: f32, _progress: f32) -> f32 {
  width * 0.5
}

pub fn flying_brand(palette: GuiPalette, progress: f32, (width, height): (f32, f32)) -> AnyElement {
  let remaining = 1.0 - progress;
  let splash_height = SPLASH_LOGO + BRAND_GAP + BRAND_TITLE_HEIGHT + LOADING_GAP + LOADING_HEIGHT;
  div()
    .absolute()
    .top(gpui_kit::relative(0.5 * remaining))
    .mt(px(
      (MENU_TOP + MENU_BRAND_TOP) * progress - splash_height * 0.5 * remaining,
    ))
    .left(px(
      flying_brand_center(width, height, progress) - width * 0.5,
    ))
    .w_full()
    .flex()
    .justify_center()
    .child(brand_at_size(
      palette,
      MENU_LOGO + (SPLASH_LOGO - MENU_LOGO) * remaining,
    ))
    .into_any_element()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SplashPhase {
  Initializing,
  Calibrating,
  Ready,
}

fn splash_phase(elapsed: Option<Duration>, reduced_motion: bool) -> SplashPhase {
  if reduced_motion {
    return SplashPhase::Ready;
  }
  let ms = elapsed.map_or(0, |time| time.as_millis());
  if ms >= 580 {
    SplashPhase::Ready
  } else if ms >= 320 {
    SplashPhase::Calibrating
  } else {
    SplashPhase::Initializing
  }
}

fn paint_splash_radar(
  window: &mut Window,
  bounds: Bounds<gpui_kit::Pixels>,
  palette: GuiPalette,
  elapsed: Option<Duration>,
  reduced_motion: bool,
) {
  let w = f32::from(bounds.size.width);
  let h = f32::from(bounds.size.height);
  if w <= 0.0 || h <= 0.0 {
    return;
  }
  let cx = f32::from(bounds.origin.x) + w * 0.5;
  let cy = f32::from(bounds.origin.y) + h * 0.5;
  let full_r = w.min(h) * 0.45;
  let sec = elapsed.map_or(0.0, |time| time.as_secs_f32());
  let ring_in = if reduced_motion {
    1.0
  } else {
    ease_out_cubic((sec / 0.30).clamp(0.0, 1.0))
  };
  let ring_scale = 0.28 + 0.72 * ring_in;
  let r = full_r * ring_scale;
  let accent = rgb(palette.accent);
  let warm = rgb(palette.warm);
  let sweep = if reduced_motion {
    -std::f32::consts::FRAC_PI_4
  } else {
    (-std::f32::consts::FRAC_PI_2 + (sec / 0.90) * std::f32::consts::TAU)
      .rem_euclid(std::f32::consts::TAU)
  };

  paint_radar_sweep(
    window,
    cx,
    cy,
    r - 1.0,
    sweep - 0.65,
    accent.opacity(0.18).into(),
  );
  paint_radar_sweep(
    window,
    cx,
    cy,
    r - 1.0,
    sweep - 0.28,
    accent.opacity(0.12).into(),
  );

  let mut cross = PathBuilder::stroke(px(1.0));
  cross.move_to(point(px(cx - full_r * ring_in), px(cy)));
  cross.line_to(point(px(cx + full_r * ring_in), px(cy)));
  cross.move_to(point(px(cx), px(cy - full_r * ring_in)));
  cross.line_to(point(px(cx), px(cy + full_r * ring_in)));
  if let Ok(path) = cross.build() {
    window.paint_path(path, accent.opacity(0.32 * ring_in));
  }

  paint_ring_width(window, cx, cy, r * 0.34, 1.0, accent.opacity(0.38).into());
  paint_ring_width(window, cx, cy, r * 0.67, 1.0, accent.opacity(0.38).into());
  paint_ring_width(window, cx, cy, r, 2.2, accent.into());

  let mut ticks = PathBuilder::stroke(px(1.8));
  for i in 0..12 {
    let a = (i as f32 / 12.0) * std::f32::consts::TAU;
    let (ca, sa) = (a.cos(), a.sin());
    ticks.move_to(point(px(cx + (r - 4.5) * ca), px(cy + (r - 4.5) * sa)));
    ticks.line_to(point(px(cx + (r + 2.2) * ca), px(cy + (r + 2.2) * sa)));
  }
  if let Ok(path) = ticks.build() {
    window.paint_path(path, accent);
  }

  let mut beam = PathBuilder::stroke(px(2.0));
  beam.move_to(point(px(cx), px(cy)));
  beam.line_to(point(
    px(cx + (r - 1.0) * sweep.cos()),
    px(cy + (r - 1.0) * sweep.sin()),
  ));
  if let Ok(path) = beam.build() {
    window.paint_path(path, accent);
  }

  for (angle, dist, is_warm, sz, show_at) in [
    (-0.52_f32, 0.56_f32, true, 5.0_f32, 0.16_f32),
    (2.32, 0.64, false, 4.0, 0.36),
  ] {
    if !reduced_motion && sec < show_at {
      continue;
    }
    let pulse = if reduced_motion {
      1.0
    } else {
      let diff = (sweep - angle).rem_euclid(std::f32::consts::TAU);
      (-diff * 1.1).exp().max(0.35)
    };
    let bx = cx + angle.cos() * (full_r * dist);
    let by = cy + angle.sin() * (full_r * dist);
    let col = if is_warm { warm } else { accent };
    paint_rect(
      window,
      bx - sz * 0.5,
      by - sz * 0.5,
      sz,
      sz,
      col.opacity(pulse),
    );
  }

  paint_rect(window, cx - 3.5, cy - 3.5, 7.0, 7.0, accent);
}

pub fn splash(
  palette: GuiPalette,
  elapsed: Option<Duration>,
  bottom: f32,
  flying: bool,
  reduced_motion: bool,
) -> AnyElement {
  let phase = splash_phase(elapsed, reduced_motion);
  let ready = phase == SplashPhase::Ready;
  let segment = elapsed.map(|time| (time.as_millis() / 58 % 12) as usize);
  let city_elapsed = (!reduced_motion).then(|| elapsed.unwrap_or(Duration::ZERO));
  let status_label = match phase {
    SplashPhase::Initializing => t!("splash.initializing"),
    SplashPhase::Calibrating => t!("splash.calibrating"),
    SplashPhase::Ready => t!("splash.ready"),
  };

  div()
    .relative()
    .flex_1()
    .min_h_0()
    .w_full()
    .overflow_hidden()
    .flex()
    .items_center()
    .justify_center()
    .child(home_city(palette, city_elapsed, bottom, 1.0))
    .child(
      div()
        .relative()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(LOADING_GAP))
        .child(
          div()
            .opacity(if flying { 0.0 } else { 1.0 })
            .flex()
            .flex_col()
            .items_center()
            .gap(px(BRAND_GAP))
            .child(
              div().size(px(SPLASH_LOGO)).child(
                canvas(
                  |_, _, _| (),
                  move |bounds, _, window, _| {
                    paint_splash_radar(window, bounds, palette, elapsed, reduced_motion);
                  },
                )
                .size_full(),
              ),
            )
            .child(
              div()
                .font_family("Neboshchyt Pixel")
                .text_size(px(36.0))
                .line_height(px(BRAND_TITLE_HEIGHT))
                .text_color(rgb(palette.foreground))
                .child(skyshield_locales::app_name()),
            ),
        )
        .child(
          div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(8.0))
            .child(div().flex().gap(px(4.0)).children((0..12).map(|index| {
              let (color, opacity) = if ready {
                (palette.win, 1.0)
              } else {
                let opacity = segment.map_or(0.65, |head| match (head + 12 - index) % 12 {
                  0 => 1.0,
                  1 => 0.72,
                  2 => 0.44,
                  _ => 0.22,
                });
                (palette.accent, opacity)
              };
              div()
                .w(px(12.0))
                .h(px(LOADING_HEIGHT))
                .rounded(px(2.0))
                .bg(rgb(color).opacity(opacity))
            })))
            .child(
              div()
                .text_size(px(13.0))
                .text_color(rgb(if ready { palette.win } else { palette.muted }))
                .child(status_label.to_string()),
            ),
        ),
    )
    .into_any_element()
}
