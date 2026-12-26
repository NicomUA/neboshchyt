use skyshield_core::settings::OrientationPref;

#[cfg(target_os = "android")]
pub(crate) fn is_tablet() -> bool {
  use gpui_mobile::android::jni::{activity, with_env};

  with_env(|env| {
    let activity = activity(env)?;
    let result = env.call_method(
      &activity,
      jni::jni_str!("isTablet"),
      jni::jni_sig!("()Z"),
      &[],
    );
    if result.is_err() && env.exception_check() {
      env.exception_clear();
    }
    result
      .and_then(|value| value.z())
      .map_err(|error| error.to_string())
  })
  .unwrap_or(false)
}

#[cfg(target_os = "android")]
pub(crate) fn apply(preference: OrientationPref) {
  use gpui_mobile::android::jni::{activity, with_env};
  use jni::objects::JValue;

  let _ = with_env(|env| {
    let activity = activity(env)?;
    let result = env.call_method(
      &activity,
      jni::jni_str!("setTabletOrientation"),
      jni::jni_sig!("(I)V"),
      &[JValue::Int(preference as i32)],
    );
    if result.is_err() && env.exception_check() {
      env.exception_clear();
    }
    result.map(|_| ()).map_err(|error| error.to_string())
  });
}

#[cfg(target_os = "ios")]
static IOS_ORIENTATION: std::sync::OnceLock<(extern "C" fn() -> bool, extern "C" fn(i32))> =
  std::sync::OnceLock::new();

#[cfg(target_os = "ios")]
#[unsafe(no_mangle)]
pub extern "C" fn skyshield_game_ios_set_orientation_callbacks(
  is_tablet: extern "C" fn() -> bool,
  apply: extern "C" fn(i32),
) {
  let _ = IOS_ORIENTATION.set((is_tablet, apply));
}

#[cfg(target_os = "ios")]
pub(crate) fn is_tablet() -> bool {
  IOS_ORIENTATION
    .get()
    .is_some_and(|(is_tablet, _)| is_tablet())
}

#[cfg(target_os = "ios")]
pub(crate) fn apply(preference: OrientationPref) {
  if let Some((_, apply)) = IOS_ORIENTATION.get() {
    apply(preference as i32);
  }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub(crate) fn is_tablet() -> bool {
  false
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub(crate) fn apply(_preference: OrientationPref) {}
