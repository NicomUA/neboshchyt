use ab_glyph::{Font, FontArc, PxScale, ScaleFont, point};
use image::{ImageFormat, Rgba, RgbaImage};
use std::io::Cursor;
use std::sync::OnceLock;

const FONT_BYTES: &[u8] =
  include_bytes!("../../assets/neboshchyt/fonts/NeboshchytPixel-Regular.ttf");

fn brand_font() -> Result<&'static FontArc, String> {
  static FONT: OnceLock<Result<FontArc, String>> = OnceLock::new();
  FONT
    .get_or_init(|| FontArc::try_from_slice(FONT_BYTES).map_err(|err| err.to_string()))
    .as_ref()
    .map_err(Clone::clone)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShareTarget {
  pub damage: Option<usize>,
  pub model: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShareCardData<'a> {
  pub title: &'a str,
  pub status_label: &'a str,
  pub attempts_label: &'a str,
  pub time_label: &'a str,
  pub code_label: &'a str,
  pub code: &'a str,
  pub won: bool,
  pub hits: usize,
  pub total: usize,
  pub attempts: usize,
  pub elapsed_secs: u64,
  pub targets: &'a [ShareTarget],
}

pub const SHARE_CARD_WIDTH: u32 = 1080;
pub const SHARE_CARD_HEIGHT: u32 = 1080;

fn rgb_to_rgba(hex: u32, alpha: u8) -> Rgba<u8> {
  Rgba([
    ((hex >> 16) & 0xFF) as u8,
    ((hex >> 8) & 0xFF) as u8,
    (hex & 0xFF) as u8,
    alpha,
  ])
}

fn blend_pixel(img: &mut RgbaImage, x: i32, y: i32, color: Rgba<u8>) {
  if x < 0 || y < 0 || x >= img.width() as i32 || y >= img.height() as i32 {
    return;
  }
  let alpha = color[3] as u32;
  if alpha == 0 {
    return;
  }
  let px = img.get_pixel_mut(x as u32, y as u32);
  if alpha == 255 {
    *px = color;
    return;
  }
  let inv = 255 - alpha;
  px[0] = ((color[0] as u32 * alpha + px[0] as u32 * inv) / 255) as u8;
  px[1] = ((color[1] as u32 * alpha + px[1] as u32 * inv) / 255) as u8;
  px[2] = ((color[2] as u32 * alpha + px[2] as u32 * inv) / 255) as u8;
  px[3] = 255;
}

fn fill_rect(img: &mut RgbaImage, x: i32, y: i32, w: i32, h: i32, color: Rgba<u8>) {
  let x0 = x.max(0);
  let y0 = y.max(0);
  let x1 = x.saturating_add(w).min(img.width() as i32);
  let y1 = y.saturating_add(h).min(img.height() as i32);
  for py in y0..y1 {
    for px in x0..x1 {
      blend_pixel(img, px, py, color);
    }
  }
}

fn stroke_rect(
  img: &mut RgbaImage,
  x: i32,
  y: i32,
  w: i32,
  h: i32,
  thickness: i32,
  color: Rgba<u8>,
) {
  let t = thickness.max(1);
  fill_rect(img, x, y, w, t, color);
  fill_rect(img, x, y + h - t, w, t, color);
  fill_rect(img, x, y + t, t, (h - 2 * t).max(0), color);
  fill_rect(img, x + w - t, y + t, t, (h - 2 * t).max(0), color);
}

fn fill_circle(img: &mut RgbaImage, cx: i32, cy: i32, r: i32, color: Rgba<u8>) {
  if r <= 0 {
    return;
  }
  let r2 = (r as i64) * (r as i64);
  for dy in -r..=r {
    for dx in -r..=r {
      if (dx as i64) * (dx as i64) + (dy as i64) * (dy as i64) <= r2 {
        blend_pixel(img, cx + dx, cy + dy, color);
      }
    }
  }
}

fn stroke_circle(img: &mut RgbaImage, cx: i32, cy: i32, r: i32, width: i32, color: Rgba<u8>) {
  if r <= 0 {
    return;
  }
  let inner = (r - width.max(1)).max(0) as i64;
  let outer = r as i64;
  let inner2 = inner * inner;
  let outer2 = outer * outer;
  for dy in -r..=r {
    for dx in -r..=r {
      let d2 = (dx as i64) * (dx as i64) + (dy as i64) * (dy as i64);
      if d2 >= inner2 && d2 <= outer2 {
        blend_pixel(img, cx + dx, cy + dy, color);
      }
    }
  }
}

fn fill_radial_glow(img: &mut RgbaImage, cx: i32, cy: i32, radius: i32, hex: u32, max_alpha: f32) {
  let r = radius.max(1);
  let r_f = r as f32;
  let y0 = (cy - r).max(0);
  let y1 = (cy + r).min(img.height() as i32 - 1);
  let x0 = (cx - r).max(0);
  let x1 = (cx + r).min(img.width() as i32 - 1);
  for y in y0..=y1 {
    let dy = (y - cy) as f32;
    for x in x0..=x1 {
      let dx = (x - cx) as f32;
      let dist = (dx * dx + dy * dy).sqrt();
      if dist <= r_f {
        let t = 1.0 - dist / r_f;
        let alpha = (t * t * max_alpha).round().clamp(0.0, 255.0) as u8;
        if alpha > 0 {
          blend_pixel(img, x, y, rgb_to_rgba(hex, alpha));
        }
      }
    }
  }
}

fn draw_line(
  img: &mut RgbaImage,
  x0: i32,
  y0: i32,
  x1: i32,
  y1: i32,
  thickness: i32,
  color: Rgba<u8>,
) {
  let dx = x1 - x0;
  let dy = y1 - y0;
  let steps = dx.abs().max(dy.abs());
  let r = (thickness - 1).max(0) / 2;
  if steps == 0 {
    fill_circle(img, x0, y0, r, color);
    return;
  }
  for i in 0..=steps {
    let x = x0 + (dx * i) / steps;
    let y = y0 + (dy * i) / steps;
    if r == 0 {
      blend_pixel(img, x, y, color);
    } else {
      fill_circle(img, x, y, r, color);
    }
  }
}

fn measure_text(font: &FontArc, text: &str, scale: PxScale) -> f32 {
  let scaled = font.as_scaled(scale);
  let mut width = 0.0f32;
  let mut prev = None;
  for ch in text.chars() {
    let id = font.glyph_id(ch);
    if let Some(p) = prev {
      width += scaled.kern(p, id);
    }
    width += scaled.h_advance(id);
    prev = Some(id);
  }
  width
}

fn fit_scale(font: &FontArc, text: &str, desired_px: f32, min_px: f32, max_width: f32) -> PxScale {
  if text.is_empty() || max_width <= 0.0 {
    return PxScale::from(desired_px);
  }
  let w = measure_text(font, text, PxScale::from(desired_px));
  if w <= max_width {
    return PxScale::from(desired_px);
  }
  let adjusted = (desired_px * (max_width / w)).clamp(min_px, desired_px);
  PxScale::from(adjusted)
}

fn draw_text(
  img: &mut RgbaImage,
  font: &FontArc,
  text: &str,
  pos: (f32, f32),
  scale: PxScale,
  max_width: f32,
  color: Rgba<u8>,
) {
  let (x, baseline_y) = pos;
  let scaled = font.as_scaled(scale);
  let mut cursor_x = x;
  let limit_x = x + max_width.max(0.0);
  let mut prev = None;

  for ch in text.chars() {
    let id = font.glyph_id(ch);
    if let Some(p) = prev {
      cursor_x += scaled.kern(p, id);
    }
    let advance = scaled.h_advance(id);
    if cursor_x + advance > limit_x + 1.0 && cursor_x > x {
      break;
    }
    let glyph = id.with_scale_and_position(scale, point(cursor_x, baseline_y));
    if let Some(outlined) = font.outline_glyph(glyph) {
      let bounds = outlined.px_bounds();
      outlined.draw(|gx, gy, coverage| {
        let px = bounds.min.x as i32 + gx as i32;
        let py = bounds.min.y as i32 + gy as i32;
        let a = (coverage * color[3] as f32).round().clamp(0.0, 255.0) as u8;
        if a > 0 {
          blend_pixel(img, px, py, Rgba([color[0], color[1], color[2], a]));
        }
      });
    }
    cursor_x += advance;
    prev = Some(id);
  }
}

fn draw_text_centered(
  img: &mut RgbaImage,
  font: &FontArc,
  text: &str,
  pos: (f32, f32),
  scale: PxScale,
  max_width: f32,
  color: Rgba<u8>,
) {
  let (center_x, baseline_y) = pos;
  let w = measure_text(font, text, scale).min(max_width.max(0.0));
  draw_text(
    img,
    font,
    text,
    (center_x - w * 0.5, baseline_y),
    scale,
    max_width,
    color,
  );
}

fn blit_png_nearest(img: &mut RgbaImage, bytes: &[u8], dst_x: i32, dst_y: i32, dst_size: i32) {
  if dst_size <= 0 {
    return;
  }
  let Ok(src) = image::load_from_memory(bytes) else {
    return;
  };
  let rgba = src.to_rgba8();
  let sw = rgba.width();
  let sh = rgba.height();
  if sw == 0 || sh == 0 {
    return;
  }
  let dst = dst_size as u32;
  for dy in 0..dst {
    let sy = (dy * sh) / dst;
    for dx in 0..dst {
      let sx = (dx * sw) / dst;
      let px = *rgba.get_pixel(sx, sy);
      if px[3] > 0 {
        blend_pixel(img, dst_x + dx as i32, dst_y + dy as i32, px);
      }
    }
  }
}

fn sprite_grid_layout(
  count: usize,
  avail_w: i32,
  avail_h: i32,
  gap: i32,
  max_size: i32,
) -> (usize, usize, i32) {
  if count == 0 || avail_w <= 0 || avail_h <= 0 {
    return (1, 0, 0);
  }
  let mut best = (1usize, count, 1i32);
  let mut best_remainder_penalty = usize::MAX;
  for cols in 1..=count {
    let rows = count.div_ceil(cols);
    let cell_w = (avail_w - (cols as i32 - 1) * gap) / cols as i32;
    let cell_h = (avail_h - (rows as i32 - 1) * gap) / rows as i32;
    let size = cell_w.min(cell_h).min(max_size);
    if size <= 0 {
      continue;
    }
    let empty_slots = rows * cols - count;
    if size > best.2 || (size == best.2 && empty_slots < best_remainder_penalty) {
      best = (cols, rows, size);
      best_remainder_penalty = empty_slots;
    }
  }
  best
}

pub fn render_share_card_png(
  data: &ShareCardData<'_>,
  palette: crate::gui_theme::GuiPalette,
) -> Result<Vec<u8>, String> {
  let font = brand_font()?;

  let bg = rgb_to_rgba(palette.background, 255);
  let surface = rgb_to_rgba(palette.surface, 236);
  let tile_bg = rgb_to_rgba(palette.background, 210);
  let fg = rgb_to_rgba(palette.foreground, 255);
  let muted = rgb_to_rgba(palette.muted, 255);
  let accent = rgb_to_rgba(palette.accent, 255);
  let status_hex = if data.won { palette.win } else { palette.hot };
  let status_color = rgb_to_rgba(status_hex, 255);
  let status_soft = rgb_to_rgba(status_hex, 0x38);
  let border_subtle = rgb_to_rgba(palette.accent, 0x30);
  let border_strong = rgb_to_rgba(palette.accent, 0x70);
  let pip_empty = rgb_to_rgba(palette.muted, 0x45);

  let w = SHARE_CARD_WIDTH as i32;
  let h = SHARE_CARD_HEIGHT as i32;
  let mut img = RgbaImage::from_pixel(SHARE_CARD_WIDTH, SHARE_CARD_HEIGHT, bg);

  // Subtle radar background: radial glow, concentric rings, crosshair axes
  let radar_cx = w / 2;
  let radar_cy = h / 2 - 40;
  fill_radial_glow(&mut img, radar_cx, radar_cy, 520, status_hex, 42.0);
  fill_radial_glow(&mut img, radar_cx, radar_cy, 360, palette.accent, 26.0);
  for r in [140, 260, 380, 500] {
    stroke_circle(&mut img, radar_cx, radar_cy, r, 2, border_subtle);
  }
  draw_line(&mut img, 0, radar_cy, w, radar_cy, 1, border_subtle);
  draw_line(&mut img, radar_cx, 0, radar_cx, h, 1, border_subtle);

  // Outer frame and main card panel
  let card_x = 56;
  let card_y = 56;
  let card_w = w - 112;
  let card_h = h - 112;
  fill_rect(&mut img, card_x, card_y, card_w, card_h, surface);
  stroke_rect(&mut img, card_x, card_y, card_w, card_h, 3, border_strong);

  // Top accent strip reflecting win/loss
  fill_rect(&mut img, card_x, card_y, card_w, 12, status_color);

  let pad_x = 52;
  let content_x = card_x + pad_x;
  let content_w = card_w - pad_x * 2;

  // Header: title on left, status pill badge on right
  let header_y = card_y + 72;
  let badge_scale = fit_scale(font, data.status_label, 24.0, 16.0, 340.0);
  let badge_text_w = measure_text(font, data.status_label, badge_scale);
  let badge_pad_x = 24.0;
  let badge_w = (badge_text_w + badge_pad_x * 2.0).ceil() as i32;
  let badge_h = 54;
  let badge_x = content_x + content_w - badge_w;
  let badge_y = header_y;

  fill_rect(&mut img, badge_x, badge_y, badge_w, badge_h, status_soft);
  stroke_rect(
    &mut img,
    badge_x,
    badge_y,
    badge_w,
    badge_h,
    2,
    status_color,
  );
  let badge_baseline = badge_y as f32 + badge_h as f32 * 0.5 + badge_scale.y * 0.34;
  draw_text_centered(
    &mut img,
    font,
    data.status_label,
    (badge_x as f32 + badge_w as f32 * 0.5, badge_baseline),
    badge_scale,
    badge_w as f32 - 16.0,
    status_color,
  );

  let title_max_w = (badge_x - content_x - 24).max(120) as f32;
  let title_scale = fit_scale(font, data.title, 34.0, 20.0, title_max_w);
  let title_baseline = badge_y as f32 + badge_h as f32 * 0.5 + title_scale.y * 0.34;
  draw_text(
    &mut img,
    font,
    data.title,
    (content_x as f32, title_baseline),
    title_scale,
    title_max_w,
    fg,
  );

  // Thin divider below header
  let div1_y = badge_y + badge_h + 36;
  fill_rect(&mut img, content_x, div1_y, content_w, 2, border_subtle);

  // Center hero: target sprites (destroyed and not yet destroyed), matching result screen
  let hero_area_y = div1_y + 24;
  let hero_area_h = 332;
  if !data.targets.is_empty() {
    let count = data.targets.len();
    let gap = if count > 24 { 10 } else { 16 };
    let max_size = 112;
    let avail_w = content_w - 32;
    let (cols, rows, sprite_size) = sprite_grid_layout(count, avail_w, hero_area_h, gap, max_size);
    let total_h = rows as i32 * sprite_size + (rows.saturating_sub(1)) as i32 * gap;
    let start_y = hero_area_y + (hero_area_h - total_h) / 2;

    for (row_idx, row) in data.targets.chunks(cols).enumerate() {
      let row_count = row.len();
      let row_w = row_count as i32 * sprite_size + (row_count.saturating_sub(1)) as i32 * gap;
      let start_x = (w - row_w) / 2;
      let dst_y = start_y + row_idx as i32 * (sprite_size + gap);
      for (col_idx, target) in row.iter().enumerate() {
        let dst_x = start_x + col_idx as i32 * (sprite_size + gap);
        if let Some(bytes) =
          crate::mission_assets::target_png_bytes(target.damage, target.model, false)
        {
          blit_png_nearest(&mut img, bytes, dst_x, dst_y, sprite_size);
        }
      }
    }
  } else {
    // Fallback: target progress pips row (capped at 20 with +N overflow indicator)
    let pip_count = data.total.min(20);
    let pip_y = div1_y + 190;
    if pip_count > 0 {
      let pip_r = 12;
      let pip_step = 34;
      let overflow_text = (data.total > 20).then(|| format!("+{}", data.total - 20));
      let overflow_scale = PxScale::from(24.0);
      let overflow_w = overflow_text
        .as_deref()
        .map_or(0.0, |t| measure_text(font, t, overflow_scale) + 16.0);
      let row_w = ((pip_count as i32 - 1) * pip_step + pip_r * 2) as f32 + overflow_w;
      let start_x = ((w as f32 - row_w) * 0.5).round() as i32 + pip_r;

      for i in 0..pip_count {
        let px = start_x + (i as i32) * pip_step;
        let color = if i < data.hits {
          status_color
        } else {
          pip_empty
        };
        fill_circle(&mut img, px, pip_y, pip_r, color);
      }
      if let Some(ref overflow) = overflow_text {
        let ox = (start_x + (pip_count as i32) * pip_step) as f32;
        draw_text(
          &mut img,
          font,
          overflow,
          (ox, pip_y as f32 + overflow_scale.y * 0.34),
          overflow_scale,
          140.0,
          muted,
        );
      }
    }
  }

  // Stats row: 2 compact framed stat tiles
  let tiles_y = div1_y + 380;
  let tile_gap = 28;
  let tile_w = (content_w - tile_gap) / 2;
  let tile_h = 160;

  let mins = data.elapsed_secs / 60;
  let secs = data.elapsed_secs % 60;
  let attempts_val = format!("{}", data.attempts);
  let time_val = format!("{mins:02}:{secs:02}");

  for (idx, (label, value)) in [
    (data.attempts_label, attempts_val.as_str()),
    (data.time_label, time_val.as_str()),
  ]
  .into_iter()
  .enumerate()
  {
    let tx = content_x + idx as i32 * (tile_w + tile_gap);
    fill_rect(&mut img, tx, tiles_y, tile_w, tile_h, tile_bg);
    stroke_rect(&mut img, tx, tiles_y, tile_w, tile_h, 2, border_subtle);

    let inner_w = (tile_w - 32) as f32;
    let lbl_scale = fit_scale(font, label, 22.0, 14.0, inner_w);
    let val_scale = fit_scale(font, value, 58.0, 28.0, inner_w);
    draw_text_centered(
      &mut img,
      font,
      label,
      (tx as f32 + tile_w as f32 * 0.5, tiles_y as f32 + 52.0),
      lbl_scale,
      inner_w,
      muted,
    );
    draw_text_centered(
      &mut img,
      font,
      value,
      (tx as f32 + tile_w as f32 * 0.5, tiles_y as f32 + 122.0),
      val_scale,
      inner_w,
      fg,
    );
  }

  // Bottom mission code card
  let code_box_h = 168;
  let code_box_y = card_y + card_h - pad_x - code_box_h;
  fill_rect(
    &mut img, content_x, code_box_y, content_w, code_box_h, tile_bg,
  );
  stroke_rect(
    &mut img,
    content_x,
    code_box_y,
    content_w,
    code_box_h,
    2,
    border_strong,
  );
  fill_rect(&mut img, content_x, code_box_y, content_w, 6, accent);

  let code_text = if data.code.trim().is_empty() {
    "-"
  } else {
    data.code.trim()
  };
  let code_inner_w = (content_w - 48) as f32;
  let code_lbl_scale = fit_scale(font, data.code_label, 22.0, 14.0, code_inner_w);
  let code_val_scale = fit_scale(font, code_text, 54.0, 22.0, code_inner_w);

  draw_text_centered(
    &mut img,
    font,
    data.code_label,
    ((w / 2) as f32, code_box_y as f32 + 54.0),
    code_lbl_scale,
    code_inner_w,
    muted,
  );
  draw_text_centered(
    &mut img,
    font,
    code_text,
    ((w / 2) as f32, code_box_y as f32 + 126.0),
    code_val_scale,
    code_inner_w,
    fg,
  );

  // Encode to PNG bytes
  let mut cursor = Cursor::new(Vec::new());
  img
    .write_to(&mut cursor, ImageFormat::Png)
    .map_err(|err| err.to_string())?;
  Ok(cursor.into_inner())
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::gui_theme::GuiPalette;

  fn sample_data<'a>(
    title: &'a str,
    code: &'a str,
    won: bool,
    hits: usize,
    total: usize,
    attempts: usize,
    elapsed_secs: u64,
  ) -> ShareCardData<'a> {
    ShareCardData {
      title,
      status_label: if won {
        "MISSION COMPLETE"
      } else {
        "MISSION FAILED"
      },
      attempts_label: "GUESSES",
      time_label: "TIME",
      code_label: "MISSION CODE",
      code,
      won,
      hits,
      total,
      attempts,
      elapsed_secs,
      targets: &[],
    }
  }

  #[test]
  fn renders_valid_png_with_expected_dimensions() {
    let data = sample_data("SKY SHIELD · EASY", "ABC123XYZ", true, 1, 1, 2, 15);
    let palette = GuiPalette::new(true);
    let bytes = render_share_card_png(&data, palette).expect("png bytes");
    let img = image::load_from_memory(&bytes).expect("decode png");
    assert_eq!(img.width(), SHARE_CARD_WIDTH);
    assert_eq!(img.height(), SHARE_CARD_HEIGHT);
  }

  #[test]
  fn renders_deterministic_png_for_same_input() {
    let data = sample_data("SKY SHIELD · MEDIUM", "CODE456", false, 2, 3, 24, 120);
    let palette = GuiPalette::new(true);
    let b1 = render_share_card_png(&data, palette).expect("png bytes");
    let b2 = render_share_card_png(&data, palette).expect("png bytes");
    assert_eq!(b1, b2);
  }

  #[test]
  fn renders_distinct_png_for_win_and_loss() {
    let data_win = sample_data("SKY SHIELD · HARD", "WINNER", true, 5, 5, 10, 45);
    let data_loss = sample_data("SKY SHIELD · HARD", "LOSER", false, 2, 5, 15, 120);
    let palette = GuiPalette::new(true);
    let win_bytes = render_share_card_png(&data_win, palette).expect("png bytes");
    let loss_bytes = render_share_card_png(&data_loss, palette).expect("png bytes");
    assert_ne!(win_bytes, loss_bytes);
  }

  #[test]
  fn handles_empty_and_long_fields_without_panicking() {
    let data_empty = ShareCardData {
      title: "",
      status_label: "",
      attempts_label: "",
      time_label: "",
      code_label: "",
      code: "",
      won: true,
      hits: 0,
      total: 0,
      attempts: 0,
      elapsed_secs: 0,
      targets: &[],
    };
    let data_long = sample_data(
      "Very Long Mission Title That Exceeds Normal Expectations And Should Not Panic",
      "EXTREMELYLONGMISSIONCODE1234567890",
      false,
      999,
      999,
      9999,
      99999,
    );
    let palette = GuiPalette::new(true);
    let empty_bytes = render_share_card_png(&data_empty, palette).expect("png bytes");
    let long_bytes = render_share_card_png(&data_long, palette).expect("png bytes");
    let _img_empty = image::load_from_memory(&empty_bytes).expect("decode empty png");
    let _img_long = image::load_from_memory(&long_bytes).expect("decode long png");
  }

  #[test]
  fn handles_total_above_twenty_with_overflow_indicator() {
    let data_48 = sample_data("SKY SHIELD · HARD", "TEST1", true, 18, 48, 25, 60);
    let data_20 = sample_data("SKY SHIELD · HARD", "TEST1", true, 18, 20, 25, 60);
    let palette = GuiPalette::new(true);
    let bytes_48 = render_share_card_png(&data_48, palette).expect("png bytes 48");
    let bytes_20 = render_share_card_png(&data_20, palette).expect("png bytes 20");
    let img_48 = image::load_from_memory(&bytes_48).expect("decode png 48");
    let _img_20 = image::load_from_memory(&bytes_20).expect("decode png 20");
    assert_eq!(img_48.width(), SHARE_CARD_WIDTH);
    assert_eq!(img_48.height(), SHARE_CARD_HEIGHT);
    assert_ne!(bytes_48, bytes_20);
  }

  #[test]
  fn handles_zero_targets_and_large_elapsed_time() {
    let data = sample_data("TRAINING", "ZERO", false, 0, 0, 9999, 360000);
    let palette = GuiPalette::new(true);
    let bytes = render_share_card_png(&data, palette).expect("png bytes");
    let img = image::load_from_memory(&bytes).expect("decode png");
    assert_eq!(img.width(), SHARE_CARD_WIDTH);
    assert_eq!(img.height(), SHARE_CARD_HEIGHT);
  }

  #[test]
  fn renders_distinct_png_for_cyrillic_and_latin_titles() {
    let data_uk = sample_data("НЕБОЩИТ · СКЛАДНИЙ", "CODE777", true, 5, 5, 10, 30);
    let data_en = sample_data("SKY SHIELD · HARD", "CODE777", true, 5, 5, 10, 30);
    let palette = GuiPalette::new(true);
    let bytes_uk = render_share_card_png(&data_uk, palette).expect("png bytes uk");
    let bytes_en = render_share_card_png(&data_en, palette).expect("png bytes en");
    let _img_uk = image::load_from_memory(&bytes_uk).expect("decode png uk");
    let _img_en = image::load_from_memory(&bytes_en).expect("decode png en");
    assert_ne!(bytes_uk, bytes_en);
  }

  #[test]
  fn renders_distinct_png_for_hit_and_unhit_targets() {
    let hit = [ShareTarget {
      damage: Some(0),
      model: 0,
    }];
    let unhit = [ShareTarget {
      damage: None,
      model: 0,
    }];
    let mut data_hit = sample_data("SKY SHIELD · EASY", "SPR1", true, 1, 1, 3, 20);
    let mut data_unhit = sample_data("SKY SHIELD · EASY", "SPR1", true, 1, 1, 3, 20);
    data_hit.targets = &hit;
    data_unhit.targets = &unhit;
    let palette = GuiPalette::new(true);
    let bytes_hit = render_share_card_png(&data_hit, palette).expect("png bytes hit");
    let bytes_unhit = render_share_card_png(&data_unhit, palette).expect("png bytes unhit");
    assert_ne!(bytes_hit, bytes_unhit);
  }

  #[test]
  fn renders_forty_eight_target_sprites_without_panicking() {
    let targets: Vec<ShareTarget> = (0..48)
      .map(|i| ShareTarget {
        damage: if i < 20 { Some(i) } else { None },
        model: i % 3,
      })
      .collect();
    let mut data = sample_data("SKY SHIELD · CUSTOM", "MAX48", false, 20, 48, 30, 120);
    data.targets = &targets;
    let palette = GuiPalette::new(true);
    let bytes = render_share_card_png(&data, palette).expect("png bytes 48 targets");
    let img = image::load_from_memory(&bytes).expect("decode png 48 targets");
    assert_eq!(img.width(), SHARE_CARD_WIDTH);
    assert_eq!(img.height(), SHARE_CARD_HEIGHT);
  }
}
