use super::*;

const TOOLTIP_HEIGHT: f32 = 220.0;
const TOOLTIP_HEIGHT_COMPACT: f32 = 108.0;

const VIEWPORT: Rect = Rect {
  x: 0.0,
  y: 24.0,
  width: 320.0,
  height: 656.0,
};

#[gpui::test]
fn desktop_tooltip_uses_window_coordinates_inside_an_inset_layer(cx: &mut gpui::TestAppContext) {
  struct Fixture;

  impl gpui::Render for Fixture {
    fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
      div()
        .size_full()
        .p(px(20.0))
        .child(
          div()
            .relative()
            .size_full()
            .child(desktop_spotlight_overlay(
              GuiPalette::new(true),
              TutorialStep::Destroy,
              Rect {
                x: 20.0,
                y: 20.0,
                width: 400.0,
                height: 460.0,
              },
              Some(Bounds {
                origin: point(px(32.0), px(420.0)),
                size: size(px(52.0), px(48.0)),
              }),
              None,
              None,
            )),
        )
    }
  }

  let window = cx.open_window(size(px(440.0), px(500.0)), |_, _| Fixture);
  let mut visual = gpui::VisualTestContext::from_window(*window, cx);
  visual.update(|window, cx| {
    let _ = window.draw(cx);
  });
  let tooltip = visual
    .debug_bounds("tutorial-tooltip")
    .expect("tutorial card");
  assert_eq!(tooltip.left(), px(32.0));
  assert_eq!(tooltip.bottom(), px(420.0 - TOOLTIP_GAP));
}

#[gpui::test]
fn tutorial_card_fits_its_action_without_extra_blank_space(cx: &mut gpui::TestAppContext) {
  struct Fixture;

  impl gpui::Render for Fixture {
    fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
      div().size_full().child(desktop_spotlight_overlay(
        GuiPalette::new(true),
        TutorialStep::Objective,
        Rect {
          x: 0.0,
          y: 0.0,
          width: 400.0,
          height: 600.0,
        },
        None,
        None,
        Some(
          div()
            .id("test-tutorial-action")
            .debug_selector(|| "test-tutorial-action".into())
            .h(px(46.0))
            .into_any_element(),
        ),
      ))
    }
  }

  let window = cx.open_window(size(px(400.0), px(600.0)), |_, _| Fixture);
  let mut visual = gpui::VisualTestContext::from_window(*window, cx);
  visual.update(|window, cx| {
    let _ = window.draw(cx);
  });
  let card = visual
    .debug_bounds("tutorial-tooltip")
    .expect("tutorial card");
  let action = visual
    .debug_bounds("test-tutorial-action")
    .expect("tutorial action");
  assert!(card.bottom() - action.bottom() <= px(14.0));
}

#[test]
fn tooltip_stays_inside_the_safe_viewport_for_every_edge() {
  for target in [
    Rect {
      x: 0.0,
      y: 24.0,
      width: 320.0,
      height: 120.0,
    },
    Rect {
      x: 4.0,
      y: 600.0,
      width: 80.0,
      height: 52.0,
    },
    Rect {
      x: 236.0,
      y: 600.0,
      width: 80.0,
      height: 52.0,
    },
    Rect {
      x: 120.0,
      y: 300.0,
      width: 80.0,
      height: 52.0,
    },
  ] {
    for height in [TOOLTIP_HEIGHT, TOOLTIP_HEIGHT_COMPACT] {
      let layout = spotlight_layout(Some(target), VIEWPORT, height);
      let tip = layout.tooltip;
      assert!(tip.x >= VIEWPORT.x + TOOLTIP_MARGIN - 0.01);
      assert!(tip.right() <= VIEWPORT.right() - TOOLTIP_MARGIN + 0.01);
      assert!(tip.y >= VIEWPORT.y - 0.01);
      assert!(tip.bottom() <= VIEWPORT.bottom() + 0.01);
      let arrow = layout.arrow.expect("targeted spotlight has an arrow");
      assert!(arrow.tip.0 >= tip.x + 18.0 - 0.01);
      assert!(arrow.tip.0 <= tip.right() - 18.0 + 0.01);
      assert!(matches!(arrow.side, ArrowSide::Above | ArrowSide::Below));
    }
  }
}

#[test]
fn tooltip_height_is_clamped_to_a_short_viewport() {
  let viewport = Rect {
    height: 120.0,
    ..VIEWPORT
  };
  for target in [
    None,
    Some(Rect {
      x: 20.0,
      y: 40.0,
      width: 44.0,
      height: 44.0,
    }),
  ] {
    let layout = spotlight_layout(target, viewport, TOOLTIP_HEIGHT);
    assert!(layout.tooltip.y >= viewport.y);
    assert!(layout.tooltip.bottom() <= viewport.bottom());
  }
}

#[test]
fn practical_tooltip_does_not_cover_the_target_in_short_viewports() {
  for height in [120.0, 180.0, 220.0] {
    let viewport = Rect { height, ..VIEWPORT };
    for y in [
      viewport.y,
      viewport.y + (height - 44.0) / 2.0,
      viewport.bottom() - 44.0,
    ] {
      let target = Rect {
        x: 120.0,
        y,
        width: 44.0,
        height: 44.0,
      };
      let tip = practical_spotlight_layout(Some(target), viewport, TOOLTIP_HEIGHT).tooltip;
      assert!(tip.y >= viewport.y);
      assert!(tip.bottom() <= viewport.bottom());
      assert!(tip.bottom() <= target.y || tip.y >= target.bottom());
      assert!(tip.height > 0.0);
    }
  }
}

#[test]
fn practical_tooltip_leaves_a_scroll_area_when_target_is_off_screen() {
  for height in [120.0, 180.0, 220.0, 400.0] {
    let viewport = Rect { height, ..VIEWPORT };
    let tip = practical_spotlight_layout(None, viewport, TOOLTIP_HEIGHT).tooltip;
    assert!(tip.y >= viewport.y);
    assert!(viewport.bottom() - tip.bottom() >= GAMEPLAY_SCROLL_AREA);
    assert!(tip.height >= 72.0);
  }
}

#[test]
fn relocated_tooltip_avoids_back_and_highlighted_target() {
  let viewport = Rect {
    x: 0.0,
    y: 0.0,
    width: 320.0,
    height: 220.0,
  };
  let back = Rect {
    x: 12.0,
    y: 12.0,
    width: 44.0,
    height: 44.0,
  };
  let target = Rect {
    x: 12.0,
    y: 86.0,
    width: 296.0,
    height: 54.0,
  };
  let initial = spotlight_layout(Some(target), viewport, TOOLTIP_HEIGHT);
  let tip = avoid_spotlight_controls(initial, viewport, Some(target), Some(back), true)
    .expect("space for a practical tooltip")
    .tooltip;
  for obstacle in [back, target] {
    assert!(
      tip.right() <= obstacle.x
        || tip.x >= obstacle.right()
        || tip.bottom() <= obstacle.y
        || tip.y >= obstacle.bottom()
    );
  }
  assert!(tip.width > 0.0 && tip.height > 0.0);
}

#[test]
fn informational_tooltip_overlaps_full_screen_target_instead_of_using_side_strip() {
  let viewport = Rect {
    x: 0.0,
    y: 0.0,
    width: 320.0,
    height: 220.0,
  };
  let back = Rect {
    x: 12.0,
    y: 12.0,
    width: 44.0,
    height: 44.0,
  };
  let target = Rect {
    x: 4.0,
    y: 0.0,
    width: 312.0,
    height: 220.0,
  };
  let initial = spotlight_layout(Some(target), viewport, TOOLTIP_HEIGHT);
  let tip = avoid_spotlight_controls(initial, viewport, Some(target), Some(back), false)
    .expect("space for an informational tooltip")
    .tooltip;
  assert!(tip.width >= TOOLTIP_MIN_WIDTH);
  assert!(
    tip.right() <= back.x
      || tip.x >= back.right()
      || tip.bottom() <= back.y
      || tip.y >= back.bottom()
  );
  assert!(
    tip.x < target.right()
      && tip.right() > target.x
      && tip.y < target.bottom()
      && tip.bottom() > target.y
  );
  assert!(avoid_spotlight_controls(initial, viewport, Some(target), Some(back), true).is_none());
}

#[test]
fn centered_steps_have_no_arrow_and_keep_the_card_visible() {
  let layout = spotlight_layout(None, VIEWPORT, TOOLTIP_HEIGHT);
  assert!(layout.arrow.is_none());
  assert_eq!(layout.tooltip.width, VIEWPORT.width - TOOLTIP_MARGIN * 2.0);
  assert!(layout.tooltip.y >= VIEWPORT.y);
  assert!(layout.tooltip.bottom() <= VIEWPORT.bottom());
}

#[test]
fn spotlight_paints_window_coordinates_under_safe_insets() {
  let area = Rect {
    x: 0.0,
    y: 37.0,
    width: 360.0,
    height: 700.0,
  };
  let bounds = Bounds {
    origin: point(px(area.x), px(area.y)),
    size: size(px(area.width), px(area.height)),
  };
  let (offset_x, offset_y) = window_offset(bounds, area);
  let hole = Rect {
    x: 18.0,
    y: 612.0,
    width: 324.0,
    height: 112.0,
  };
  assert_eq!(offset_x + hole.x, hole.x);
  assert_eq!(offset_y + hole.y, hole.y);
}
