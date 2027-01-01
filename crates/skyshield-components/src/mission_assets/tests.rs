use super::*;

#[test]
fn wide_layout_requires_width_and_height() {
  assert!(wide_layout(800.0, 424.0));
  assert!(wide_layout(720.0, 400.0));
  assert!(!wide_layout(719.0, 700.0));
  assert!(!wide_layout(900.0, 399.0));
  assert!(!wide_layout(430.0, 880.0));
}

#[test]
fn wide_column_center_tracks_centered_content() {
  assert_eq!(wide_column_center(832.0), 211.0);
  assert_eq!(wide_column_center(1032.0), 311.0);
}

#[test]
fn flying_brand_ends_at_home_logo_center() {
  for (width, height) in [
    (430.0, 880.0),
    (800.0, 480.0),
    (1032.0, 700.0),
    (900.0, 479.0),
  ] {
    let expected = width * 0.5;
    assert_eq!(flying_brand_center(width, height, 0.0), width * 0.5);
    assert_eq!(flying_brand_center(width, height, 1.0), expected);
  }
}

#[test]
fn splash_phase_advances_and_respects_reduced_motion() {
  assert_eq!(splash_phase(None, false), SplashPhase::Initializing);
  assert_eq!(
    splash_phase(Some(Duration::from_millis(599)), false),
    SplashPhase::Initializing
  );
  assert_eq!(
    splash_phase(Some(Duration::from_millis(600)), false),
    SplashPhase::Calibrating
  );
  assert_eq!(
    splash_phase(Some(Duration::from_millis(1200)), false),
    SplashPhase::Ready
  );
  assert_eq!(splash_phase(None, true), SplashPhase::Ready);
}

#[test]
fn target_zones_split_inclusive_ranges_evenly_from_the_center() {
  assert_eq!(
    (1..=10).map(|n| target_zone(1, 10, n)).collect::<Vec<_>>(),
    vec![0, 0, 0, 1, 1, 1, 2, 2, 3, 3]
  );
  assert_eq!(
    (20..=24)
      .map(|n| target_zone(20, 24, n))
      .collect::<Vec<_>>(),
    vec![0, 0, 1, 2, 3]
  );
  assert_eq!(
    (5..=6).map(|n| target_zone(5, 6, n)).collect::<Vec<_>>(),
    vec![0, 1]
  );
  assert_eq!(target_zone(255, 255, 255), 0);
  assert_eq!(target_zone(0, 255, 255), 3);
}

#[test]
fn active_target_visible_pixels_stay_in_their_zone_after_misses() {
  // Farthest outer pixel corner across all active and damage PNGs, normalized by 64px.
  let visible_radius_factor = 1576.0_f32.sqrt() / 64.0;
  for size in [1.0, 10.0, 50.0, 100.0, 220.0, 340.0, 398.0] {
    let previous_size = (size / 16.0 - size * TARGET_APPROACH * 0.5 - 2.0_f32.min(size * 0.015))
      .max(0.0)
      * std::f32::consts::SQRT_2;
    assert!((active_target_size(size) - previous_size * 1.14).abs() < 0.001);
    let visible_radius = active_target_size(size) * visible_radius_factor;
    for zone in 0..4 {
      for attempts in 0..=20 {
        let approach = attempts.min(8) as f32 * size * TARGET_APPROACH / 8.0;
        let radius = active_target_radius(zone, size, approach);
        let inner_clearance = radius - visible_radius - size * zone as f32 / 8.0;
        let outer_clearance = size * (zone + 1) as f32 / 8.0 - radius - visible_radius;
        assert!(
          inner_clearance >= 0.0,
          "size {size}, zone {zone}, attempts {attempts}: inner clearance {inner_clearance}"
        );
        assert!(
          outer_clearance >= 0.0,
          "size {size}, zone {zone}, attempts {attempts}: outer clearance {outer_clearance}"
        );
      }
    }
  }
}

#[test]
fn active_target_is_drawn_after_all_inactive_targets() {
  assert_eq!(
    target_draw_order(4, 1).collect::<Vec<_>>(),
    vec![0, 2, 3, 1]
  );
  assert_eq!(target_draw_order(1, 0).collect::<Vec<_>>(), vec![0]);
  assert_eq!(
    target_draw_order(0, 0).collect::<Vec<_>>(),
    Vec::<usize>::new()
  );
}

#[test]
fn pulse_repeats_and_lights_only_targets_it_crosses() {
  assert_eq!(pulse_radius(0.0), pulse_radius(PULSE_PERIOD));
  assert!((pulse_radius(PULSE_PERIOD - 0.001) - (PULSE_LIMIT + PULSE_TRAIL)).abs() < 0.001);
  assert_eq!(pulse_target_opacity(0.25, 0.1), 0.0);
  assert_eq!(pulse_target_opacity(0.25, 0.25), 1.0);
  assert!((pulse_target_opacity(0.25, 0.25 + PULSE_TRAIL * 0.5) - 0.5).abs() < 1e-5);
  assert_eq!(pulse_target_opacity(0.25, 0.25 + PULSE_TRAIL + 0.001), 0.0);
  assert_eq!(pulse_target_opacity(PULSE_LIMIT, PULSE_LIMIT), 1.0);
  assert!((pulse_target_opacity(PULSE_LIMIT, PULSE_LIMIT + PULSE_TRAIL * 0.5) - 0.5).abs() < 1e-5);
  assert_eq!(
    pulse_target_opacity(PULSE_LIMIT, pulse_radius(PULSE_PERIOD)),
    0.0
  );
}

#[test]
fn sweep_lights_targets_under_beam_and_fades_behind_it() {
  assert_eq!(sweep_target_opacity(0.0, 0.0), 1.0);
  assert_eq!(sweep_target_opacity(SWEEP_WIDTH * 0.5, 0.0), 1.0);
  assert_eq!(sweep_target_opacity(SWEEP_WIDTH + 0.01, 0.0), 0.0);
  assert_eq!(sweep_target_opacity(3.0, 0.0), 0.0);
  assert!((sweep_target_opacity(0.0, SWEEP_TRAIL * 0.5) - 0.5).abs() < 1e-5);
  assert_eq!(sweep_target_opacity(0.0, SWEEP_TRAIL + 0.01), 0.0);
}

#[test]
fn abandoning_a_mission_keeps_targets_masked_during_the_exit_morph() {
  assert!(targets_masked(
    Phase::Finished(Outcome::Abandoned),
    Some(0.0)
  ));
  assert!(!targets_masked(Phase::Finished(Outcome::Won), Some(0.0)));
  assert!(!targets_masked(
    Phase::Finished(Outcome::TimeExpired),
    Some(0.0)
  ));
  assert!(!targets_masked(Phase::Playing, None));
}

#[test]
fn sweep_starts_with_the_first_target_under_its_light() {
  assert_eq!(sweep_target_opacity(TARGET_ANGLE_OFFSET, SWEEP_START), 1.0);
}

#[test]
fn only_the_active_target_is_drawn_while_the_sweep_masks_targets() {
  assert_eq!(radar_target_opacity(false, false, true, 0.0, 0.0), 0.0);
  assert_eq!(radar_target_opacity(true, false, true, 0.0, 0.0), 1.0);
  assert_eq!(radar_target_opacity(true, false, true, 3.0, 0.0), 0.0);
  assert_eq!(radar_target_opacity(true, true, true, 3.0, 0.0), 1.0);
  assert_eq!(radar_target_opacity(false, false, false, 3.0, 0.0), 1.0);
}

#[test]
fn sweep_lighting_wraps_across_zero() {
  let motion = std::f32::consts::TAU - 0.1;
  assert_eq!(sweep_target_opacity(0.05, motion), 1.0);
  let expected = 1.0 - 0.1 / SWEEP_TRAIL;
  assert!((sweep_target_opacity(0.0, 0.1) - expected).abs() < 1e-5);
}

#[test]
fn city_windows_animate_randomly_and_respect_reduced_motion() {
  let static_lit = CITY_WINDOWS
    .iter()
    .enumerate()
    .filter(|&(index, &window)| window_lit_factor(index, window, None) > 0.5)
    .count();
  assert_eq!(static_lit, 4);

  let mut saw_change = false;
  let initial: Vec<bool> = CITY_WINDOWS
    .iter()
    .enumerate()
    .map(|(index, &window)| window_lit_factor(index, window, Some(Duration::ZERO)) > 0.5)
    .collect();
  for step in 1..20 {
    let elapsed = Some(Duration::from_millis(step * 1500));
    for (index, &window) in CITY_WINDOWS.iter().enumerate() {
      let factor = window_lit_factor(index, window, elapsed);
      assert!((0.0..=1.0).contains(&factor));
      if (factor > 0.5) != initial[index] {
        saw_change = true;
      }
    }
  }
  assert!(saw_change);
}

#[test]
fn city_windows_sit_on_their_buildings() {
  let layout = CITY_LAYOUT;
  let width = layout.width as usize;
  let height = layout.height as usize;
  let mut grid = vec![false; width * height];
  for &(x0, y0, x1, y1, _) in layout.buildings {
    assert!(x0 <= x1 && x1 < layout.width as u16);
    assert!(y0 <= y1 && y1 < layout.height as u16);
    for y in y0..=y1 {
      for x in x0..=x1 {
        grid[y as usize * width + x as usize] = true;
      }
    }
  }
  for window in layout.windows {
    for dy in 0..window.size {
      for dx in 0..window.size {
        let x = (window.x + dx) as usize;
        let y = (window.y + dy) as usize;
        assert!(x < width && y < height);
        assert!(
          grid[y * width + x],
          "window {},{} is outside the city silhouette",
          window.x,
          window.y
        );
      }
    }
  }
}

#[test]
fn home_brand_font_size_scales_down_for_longer_locales() {
  assert_eq!(home_brand_font_size("НЕБОЩИТ"), 22.0);
  assert_eq!(home_brand_font_size("SKY SHIELD"), 22.0);
  assert_eq!(home_brand_font_size("TARCZA NIEBA"), 20.0);
  assert_eq!(home_brand_font_size("ESCUDO DEL CIELO"), 17.0);
  assert_eq!(home_brand_font_size("BOUCLIER DU CIEL"), 17.0);
}

#[test]
fn menu_logo_slot_tracks_crt_radar_center_and_clamps_on_wide_screens() {
  let (cx_narrow, cy_narrow, r_narrow) = menu_logo_slot(360.0);
  let (cx_wide, cy_wide, r_wide) = menu_logo_slot(960.0);
  assert_eq!(cx_narrow, 180.0);
  assert_eq!(cx_wide, 480.0);
  assert!(r_narrow > 35.0 && r_narrow < r_wide);
  assert!(cy_narrow > MENU_TOP + MENU_BRAND_TOP);
  assert_eq!(cy_wide, menu_logo_slot(1200.0).1);
  assert_eq!(r_wide, menu_logo_slot(1200.0).2);
}
