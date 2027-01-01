use gpui_kit::component::{
  Size,
  button::{Button, ButtonCustomVariant, ButtonVariants},
};
use skyshield_components::controls::{
  button::{ActionButtonStyle, BackButtonVariant, action_button, back_button},
  select::{SelectStyle, select},
  slider::{SLIDER_PREFERRED_WIDTH, SliderControlProps, slider_control, slider_control_layout},
  stepper::{NumberStepper, number_stepper},
  switch::switch_row,
};
use skyshield_components::gui_theme::on_fill_color;

use super::settings::{panel_column, panel_heading, panel_scroll};
use super::*;

impl MobileSkyShield {
  pub(super) fn render_custom_setup(
    &self,
    palette: GuiPalette,
    config: MissionConfig,
    cx: &mut Context<Self>,
  ) -> gpui::AnyElement {
    let back = back_button(
      "m-custom-back",
      t!("common.back").to_string(),
      palette,
      BackButtonVariant::Icon,
      cx,
    )
    .on_click(cx.listener(|this, _, _, cx| this.show_menu(cx)));
    let fill = rgb(palette.accent).into();
    let start = Button::new("m-custom-start")
      .custom(
        ButtonCustomVariant::new(cx)
          .color(fill)
          .hover(fill)
          .active(fill)
          .foreground(rgb(on_fill_color(palette.accent)).into()),
      )
      .w_full()
      .h(px(52.0))
      .rounded(px(12.0))
      .bg(rgb(palette.accent))
      .text_color(rgb(on_fill_color(palette.accent)))
      .font_weight(FontWeight::BOLD)
      .text_lg()
      .label(t!("custom.start").to_string())
      .on_click(cx.listener(|this, _, _, cx| this.start_custom_game(cx)));

    let share = skyshield_components::screens::custom_setup::copy_code_button(
      "m-custom-code-generate",
      palette,
    )
    .debug_selector(|| "custom-copy-code".into())
    .on_click(cx.listener(move |this, _, _, cx| {
      let code = skyshield_components::screens::custom_setup::custom_mission_code(config);
      let _ = crate::clipboard::copy_text(&code);
      cx.write_to_clipboard(gpui::ClipboardItem::new_string(code));
      this.show_toast(
        t!("profile.copied").to_string(),
        skyshield_components::toast::ToastTone::Success,
        cx,
      );
    }));

    panel_scroll("custom-scroll")
      .child(
        panel_column()
          .child(
            div()
              .relative()
              .w_full()
              .child(panel_heading(palette, t!("custom.title").to_string(), back))
              .child(div().absolute().top(px(3.0)).right_0().child(share)),
          )
          .children(
            CustomField::ALL
              .into_iter()
              .enumerate()
              .map(|(index, field)| match field {
                CustomField::Movement => div()
                  .flex()
                  .items_center()
                  .justify_between()
                  .gap(px(8.0))
                  .min_h(px(58.0))
                  .border_b_1()
                  .border_color(rgba(border_strong(palette.muted)))
                  .child(
                    div()
                      .flex_1()
                      .min_w(px(0.0))
                      .text_sm()
                      .child(CustomField::Movement.label()),
                  )
                  .child(
                    div().w(px(180.0)).flex_none().child(select(
                      &self.movement_picker,
                      "custom-movement",
                      CustomField::Movement.label(),
                      SelectStyle::new(palette, 44.0)
                        .size(Size::Large)
                        .icon(mobile_icon(IconName::ChevronDown)),
                    )),
                  )
                  .into_any_element(),
                CustomField::TimeLimit => {
                  let time_text = config.time_limit.map_or_else(
                    || "∞".to_string(),
                    |limit| t!("custom.seconds", seconds = limit.as_secs()).to_string(),
                  );
                  let toggle = switch_row(
                    "custom-time-limit",
                    String::new(),
                    config.time_limit.is_some(),
                    palette,
                    self.app.settings.reduced_motion,
                    cx,
                  )
                  .accessibility_label(CustomField::TimeLimit.label())
                  .w(px(48.0))
                  .flex_none()
                  .on_click(cx.listener(|this, _, window, cx| {
                    let enabled = matches!(
                      this.app.screen,
                      Screen::CustomSetup(current) if current.time_limit.is_some()
                    );
                    let seconds = if enabled { 0 } else { 5 };
                    this
                      .app
                      .set_custom_time_limit((seconds > 0).then_some(seconds));
                    this
                      .time_slider
                      .update(cx, |state, cx| state.set_value(seconds as f32, window, cx));
                    cx.notify();
                  }));
                  div()
                    .flex()
                    .items_center()
                    .min_h(px(58.0))
                    .border_b_1()
                    .border_color(rgba(border_strong(palette.muted)))
                    .child(slider_control_layout(
                      slider_control(
                        &self.time_slider,
                        SliderControlProps {
                          label: CustomField::TimeLimit.label(),
                          value_text: time_text,
                          segments: 10,
                          bar_width: SLIDER_PREFERRED_WIDTH,
                          value_width: 56.0,
                          enabled: config.time_limit.is_some(),
                          available: true,
                          palette,
                        },
                        cx,
                      ),
                      toggle,
                      56.0,
                    ))
                    .into_any_element()
                }
                _ => number_stepper(
                  NumberStepper {
                    down_id: "custom-step-down",
                    up_id: "custom-step-up",
                    index,
                    label: div()
                      .flex_1()
                      .min_w(px(0.0))
                      .text_sm()
                      .child(field.label())
                      .into_any_element(),
                    value: div()
                      .min_w(px(56.0))
                      .flex_1()
                      .text_center()
                      .font_weight(FontWeight::BOLD)
                      .text_size(px(22.0))
                      .child(field.value(config))
                      .into_any_element(),
                    accessibility_base: field.label(),
                    wide: false,
                    palette,
                  },
                  cx.listener(move |this, _, _, cx| {
                    this.app.step_custom(field, Step::Down);
                    cx.notify();
                  }),
                  cx.listener(move |this, _, _, cx| {
                    this.app.step_custom(field, Step::Up);
                    cx.notify();
                  }),
                  cx,
                ),
              }),
          )
          .child(start)
          .child({
            let input_field =
              gpui_kit::base::input::Input::new(&self.code_input).into_any_element();
            let launch_button = action_button(
              "m-custom-code-launch",
              t!("code.start").to_string(),
              ActionButtonStyle::compact(palette)
                .bg(palette.accent)
                .border(false)
                .text_color(on_fill_color(palette.accent)),
            )
            .on_click(cx.listener(|this, _, _, cx| this.start_by_code(cx)))
            .into_any_element();
            skyshield_components::screens::custom_setup::code_section(
              input_field,
              launch_button,
              self.code_error.is_some(),
              palette,
            )
          }),
      )
      .into_any_element()
  }
}
