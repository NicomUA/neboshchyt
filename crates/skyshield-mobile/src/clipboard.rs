#[cfg(target_os = "android")]
pub fn copy_text(text: &str) -> bool {
  use gpui_mobile::android::jni::{activity, with_env};
  use jni::objects::JValue;

  with_env(|env| {
    let activity = activity(env)?;
    let j_text = env.new_string(text).map_err(|error| error.to_string())?;
    let result = env.call_method(
      &activity,
      jni::jni_str!("copyText"),
      jni::jni_sig!("(Ljava/lang/String;)V"),
      &[JValue::Object(&j_text)],
    );
    if result.is_err() && env.exception_check() {
      env.exception_clear();
    }
    result.map(|_| ()).map_err(|error| error.to_string())
  })
  .is_ok()
}

#[cfg(not(target_os = "android"))]
pub fn copy_text(_text: &str) -> bool {
  false
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn copy_text_returns_false_without_native_host() {
    assert!(!copy_text("SKY-TEST-CODE"));
  }
}
