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
fn scanned_target_stays_inside_its_sector_as_it_moves() {
  let sector_width = std::f32::consts::TAU / 5.0;
  for zone in 0..5 {
    let start = -std::f32::consts::FRAC_PI_2 + zone as f32 * sector_width;
    for step in -100..=100 {
      let angle = scanned_target_angle(zone, step as f32 * 0.37);
      assert!(angle > start && angle < start + sector_width);
    }
  }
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
