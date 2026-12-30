use crate::gui_theme::{
  GuiPalette, SWITCH_DURATION, SwitchMotion, accent_soft, border_strong, border_subtle,
};
use gpui::{
  App, BoxShadow, ElementId, FontWeight, Hsla, InteractiveElement, IntoElement, ParentElement,
  RenderOnce, StatefulInteractiveElement, Styled, Window, div, point, px, relative, rgb, rgba, svg,
};
use rust_i18n::t;
use std::rc::Rc;
use std::time::Instant;

const PLAY_ICON: &[u8] = include_bytes!("../../assets/neboshchyt/icons/nav_play.svg");
const PROGRESS_ICON: &[u8] = include_bytes!("../../assets/neboshchyt/icons/nav_progress.svg");
const LEADERBOARD_ICON: &[u8] = include_bytes!("../../assets/neboshchyt/icons/nav_leaderboard.svg");
const SETTINGS_ICON: &[u8] = include_bytes!("../../assets/neboshchyt/icons/nav_settings.svg");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavTab {
  Play,
  Progress,
  Leaderboard,
  Settings,
}

impl NavTab {
  pub const ALL: [NavTab; 4] = [
    NavTab::Play,
    NavTab::Progress,
    NavTab::Leaderboard,
    NavTab::Settings,
  ];

  pub fn index(self) -> usize {
    match self {
      NavTab::Play => 0,
      NavTab::Progress => 1,
      NavTab::Leaderboard => 2,
      NavTab::Settings => 3,
    }
  }

  pub fn label(self) -> String {
    match self {
      NavTab::Play => t!("nav.play").to_string(),
      NavTab::Progress => t!("nav.progress").to_string(),
      NavTab::Leaderboard => t!("nav.leaderboard").to_string(),
      NavTab::Settings => t!("nav.settings").to_string(),
    }
  }

  pub fn selector(self) -> &'static str {
    match self {
      NavTab::Play => "nav-tab-play",
      NavTab::Progress => "nav-tab-progress",
      NavTab::Leaderboard => "nav-tab-leaderboard",
      NavTab::Settings => "nav-tab-settings",
    }
  }

  fn icon(self) -> &'static [u8] {
    match self {
      NavTab::Play => PLAY_ICON,
      NavTab::Progress => PROGRESS_ICON,
      NavTab::Leaderboard => LEADERBOARD_ICON,
      NavTab::Settings => SETTINGS_ICON,
    }
  }
}

struct NavFadeState {
  active: Option<NavTab>,
  started: Instant,
}

type NavSelectHandler = Rc<dyn Fn(NavTab, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct BottomNav {
  active: Option<NavTab>,
  wide: bool,
  palette: GuiPalette,
  reduced_motion: bool,
  id_scope: &'static str,
  on_select: NavSelectHandler,
}

impl BottomNav {
  pub fn id_scope(mut self, scope: &'static str) -> Self {
    self.id_scope = scope;
    self
  }
}

pub fn bottom_nav(
  active: Option<NavTab>,
  wide: bool,
  palette: GuiPalette,
  reduced_motion: bool,
  on_select: impl Fn(NavTab, &mut Window, &mut App) + 'static,
) -> BottomNav {
  BottomNav {
    active,
    wide,
    palette,
    reduced_motion,
    id_scope: "",
    on_select: Rc::new(on_select),
  }
}

impl RenderOnce for BottomNav {
  fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
    let now = Instant::now();
    let reduced_motion = self.reduced_motion || cx.reduce_motion();
    let palette = self.palette;
    let wide = self.wide;
    let active = self.active;
    let id_scope = self.id_scope;
    let on_select = self.on_select;
    let scoped_id = |base: &'static str| -> ElementId {
      if id_scope.is_empty() {
        ElementId::from(base)
      } else {
        ElementId::from((ElementId::from(base), id_scope))
      }
    };

    let fade_state = window.use_keyed_state(scoped_id("bottom-nav-fade"), cx, |_, _| {
      NavFadeState {
        active,
        started: now - SWITCH_DURATION,
      }
    });
    let active_opacity = fade_state.update(cx, |state, _| {
      if reduced_motion {
        state.active = active;
        state.started = now - SWITCH_DURATION;
        return 1.0;
      }
      if state.active != active {
        state.active = active;
        state.started = now;
      }
      let p = (now.duration_since(state.started).as_secs_f32() / SWITCH_DURATION.as_secs_f32())
        .clamp(0.0, 1.0);
      // Smoothstep easing matching SwitchMotion.
      p * p * (3.0 - 2.0 * p)
    });

    let mut animating = !reduced_motion && active_opacity < 1.0;

    let count = NavTab::ALL.len() as f32;
    let target_pos = active.map_or(0.0, |tab| tab.index() as f32);
    let slide_state = window.use_keyed_state(scoped_id("bottom-nav-slide"), cx, |_, _| {
      SwitchMotion {
        target: target_pos,
        from: target_pos,
        started: now - SWITCH_DURATION,
      }
    });
    let slide_pos = slide_state.update(cx, |state, _| {
      if active.is_some() {
        state.update(target_pos, reduced_motion, now, true)
      } else {
        target_pos
      }
    });
    if !wide
      && !reduced_motion
      && now.duration_since(slide_state.read(cx).started) < SWITCH_DURATION
    {
      animating = true;
    }

    if animating {
      window.request_animation_frame();
    }

    let mut items = Vec::with_capacity(NavTab::ALL.len());
    for tab in NavTab::ALL {
      let is_active = active == Some(tab);
      let selector = tab.selector();
      let label = tab.label();
      let fg_color = if is_active {
        palette.accent
      } else {
        palette.muted
      };
      let on_select = Rc::clone(&on_select);

      let icon_el = svg()
        .data(tab.icon())
        .size(px(18.0))
        .flex_shrink_0()
        .text_color(rgb(fg_color));

      let item = div()
        .id(scoped_id(selector))
        .debug_selector(move || selector.into())
        .relative()
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .text_color(rgb(fg_color))
        .hover(|s| {
          if is_active {
            s
          } else {
            s.text_color(rgb(palette.foreground))
              .bg(rgba(accent_soft(palette.accent)))
          }
        })
        .aria_label(label.clone())
        .on_click(move |_, window, cx| on_select(tab, window, cx));

      let item = if wide {
        let item = item
          .flex_row()
          .gap(px(8.0))
          .min_h(px(36.0))
          .px(px(16.0))
          .py(px(8.0))
          .rounded_full()
          .text_size(px(12.0))
          .font_weight(FontWeight::SEMIBOLD)
          .whitespace_nowrap();
        let item = if is_active {
          item.child(
            div()
              .absolute()
              .inset_0()
              .rounded_full()
              .bg(rgba(accent_soft(palette.accent)))
              .border_1()
              .border_color(rgba(border_subtle(palette.accent)))
              .opacity(active_opacity),
          )
        } else {
          item
        };
        item.child(icon_el).child(label)
      } else {
        item
          .flex_col()
          .gap(px(3.0))
          .min_w_0()
          .min_h(px(44.0))
          .px(px(2.0))
          .py(px(6.0))
          .rounded(px(10.0))
          .text_size(px(10.0))
          .font_weight(FontWeight::SEMIBOLD)
          .child(icon_el)
          .child(
            div()
              .max_w_full()
              .overflow_hidden()
              .text_ellipsis()
              .whitespace_nowrap()
              .child(label),
          )
      };

      items.push(item);
    }

    let outer = div()
      .id(scoped_id("bottom-nav"))
      .debug_selector(|| "bottom-nav".into())
      .flex_none()
      .w_full()
      .flex()
      .justify_center();

    if wide {
      let shadow = BoxShadow {
        color: Hsla::from(rgba(0x0000_0073)),
        offset: point(px(0.0), px(12.0)),
        blur_radius: px(28.0),
        spread_radius: px(0.0),
        inset: false,
      };
      outer.px(px(20.0)).pb(px(10.0)).child(
        div()
          .flex()
          .flex_row()
          .items_center()
          .gap(px(6.0))
          .p(px(6.0))
          .rounded_full()
          .bg(rgb(palette.surface_elevated))
          .border_1()
          .border_color(rgba(border_strong(palette.accent)))
          .shadow(vec![shadow])
          .children(items),
      )
    } else {
      let indicator = active.map(|_| {
        div()
          .absolute()
          .top_0()
          .bottom_0()
          .left(relative(slide_pos / count))
          .w(relative(1.0 / count))
          .px(px(2.0))
          .child(
            div()
              .size_full()
              .rounded(px(10.0))
              .bg(rgba(accent_soft(palette.accent)))
              .border_1()
              .border_color(rgba(border_subtle(palette.accent))),
          )
      });
      outer
        .bg(rgb(palette.surface))
        .border_t_1()
        .border_color(rgba(border_subtle(palette.accent)))
        .px(px(10.0))
        .pt(px(6.0))
        .pb(px(8.0))
        .child(
          div()
            .relative()
            .w_full()
            .max_w(px(398.0))
            .children(indicator)
            .child(
              div()
                .relative()
                .grid()
                .grid_cols(4)
                .gap(px(4.0))
                .children(items),
            ),
        )
    }
  }
}
