use super::*;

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
              false,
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
