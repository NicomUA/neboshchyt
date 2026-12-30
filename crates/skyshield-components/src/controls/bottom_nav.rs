use crate::gui_theme::{GuiPalette, accent_soft, border_strong, border_subtle};
use gpui::{
  App, BoxShadow, FontWeight, Hsla, InteractiveElement, IntoElement, ParentElement,
  StatefulInteractiveElement, Styled, Window, div, point, px, rgb, rgba, svg,
};
use rust_i18n::t;
use std::rc::Rc;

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

pub fn bottom_nav(
  active: Option<NavTab>,
  wide: bool,
  palette: GuiPalette,
  on_select: impl Fn(NavTab, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
  let on_select = Rc::new(on_select);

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
      .id(selector)
      .debug_selector(move || selector.into())
      .cursor_pointer()
      .flex()
      .items_center()
      .justify_center()
      .border_1()
      .border_color(if is_active {
        rgba(border_subtle(palette.accent))
      } else {
        rgba(0x0000_0000)
      })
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

    let item = if is_active {
      item.bg(rgba(accent_soft(palette.accent)))
    } else {
      item
    };

    let item = if wide {
      item
        .flex_row()
        .gap(px(8.0))
        .min_h(px(36.0))
        .px(px(16.0))
        .py(px(8.0))
        .rounded_full()
        .text_size(px(12.0))
        .font_weight(FontWeight::SEMIBOLD)
        .whitespace_nowrap()
        .child(icon_el)
        .child(label)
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
    .id("bottom-nav")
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
    outer
      .bg(rgb(palette.surface))
      .border_t_1()
      .border_color(rgba(border_subtle(palette.accent)))
      .px(px(10.0))
      .pt(px(6.0))
      .pb(px(8.0))
      .child(
        div()
          .w_full()
          .max_w(px(398.0))
          .grid()
          .grid_cols(4)
          .gap(px(4.0))
          .children(items),
      )
  }
}
