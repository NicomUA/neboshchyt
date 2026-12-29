use skyshield_core::settings::{DAILY_NOTIFICATION_HOUR, DAILY_NOTIFICATION_MINUTE};

#[cfg(target_os = "android")]
pub(crate) fn apply(enabled: bool) {
  use gpui_mobile::android::jni::{activity, with_env};
  use jni::objects::JValue;
  use rust_i18n::t;

  let title = t!("daily.notification_title").to_string();
  let body = t!("daily.notification_body").to_string();

  let _ = with_env(|env| {
    let activity = activity(env)?;
    let j_title = env.new_string(title).map_err(|error| error.to_string())?;
    let j_body = env.new_string(body).map_err(|error| error.to_string())?;
    let result = env.call_method(
      &activity,
      jni::jni_str!("setDailyNotification"),
      jni::jni_sig!("(ZIILjava/lang/String;Ljava/lang/String;)V"),
      &[
        JValue::Bool(enabled),
        JValue::Int(i32::from(DAILY_NOTIFICATION_HOUR)),
        JValue::Int(i32::from(DAILY_NOTIFICATION_MINUTE)),
        JValue::Object(&j_title),
        JValue::Object(&j_body),
      ],
    );
    if result.is_err() && env.exception_check() {
      env.exception_clear();
    }
    result.map(|_| ()).map_err(|error| error.to_string())
  });
}

#[cfg(target_os = "ios")]
type IosNotificationCallback =
  extern "C" fn(bool, i32, i32, *const std::ffi::c_char, *const std::ffi::c_char);

#[cfg(target_os = "ios")]
static IOS_NOTIFICATION: std::sync::OnceLock<IosNotificationCallback> = std::sync::OnceLock::new();

#[cfg(target_os = "ios")]
#[unsafe(no_mangle)]
pub extern "C" fn skyshield_game_ios_set_notification_callback(callback: IosNotificationCallback) {
  let _ = IOS_NOTIFICATION.set(callback);
}

#[cfg(target_os = "ios")]
pub(crate) fn apply(enabled: bool) {
  use rust_i18n::t;
  use std::ffi::CString;

  let Some(callback) = IOS_NOTIFICATION.get() else {
    return;
  };
  let Ok(title) = CString::new(t!("daily.notification_title").to_string()) else {
    return;
  };
  let Ok(body) = CString::new(t!("daily.notification_body").to_string()) else {
    return;
  };
  callback(
    enabled,
    i32::from(DAILY_NOTIFICATION_HOUR),
    i32::from(DAILY_NOTIFICATION_MINUTE),
    title.as_ptr(),
    body.as_ptr(),
  );
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub(crate) fn apply(_enabled: bool) {
  let _ = (DAILY_NOTIFICATION_HOUR, DAILY_NOTIFICATION_MINUTE);
}
