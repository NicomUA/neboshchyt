use std::path::PathBuf;

fn write_share_temp(png_bytes: &[u8]) -> Result<PathBuf, std::io::Error> {
  let path = std::env::temp_dir().join("skyshield-result.png");
  std::fs::write(&path, png_bytes)?;
  Ok(path)
}

#[cfg(target_os = "android")]
pub fn share_image(png_bytes: &[u8], text: &str) -> bool {
  use gpui_mobile::android::jni::{activity, with_env};
  use jni::objects::JValue;

  let Ok(path) = write_share_temp(png_bytes) else {
    return false;
  };
  let path_str = path.to_string_lossy().to_string();

  with_env(|env| {
    let activity = activity(env)?;
    let j_path = env
      .new_string(path_str)
      .map_err(|error| error.to_string())?;
    let j_text = env.new_string(text).map_err(|error| error.to_string())?;
    let result = env.call_method(
      &activity,
      jni::jni_str!("shareImage"),
      jni::jni_sig!("(Ljava/lang/String;Ljava/lang/String;)V"),
      &[JValue::Object(&j_path), JValue::Object(&j_text)],
    );
    if result.is_err() && env.exception_check() {
      env.exception_clear();
    }
    result.map(|_| ()).map_err(|error| error.to_string())
  })
  .is_ok()
}

#[cfg(target_os = "ios")]
type IosShareCallback = extern "C" fn(*const std::ffi::c_char, *const std::ffi::c_char);

#[cfg(target_os = "ios")]
static IOS_SHARE: std::sync::OnceLock<IosShareCallback> = std::sync::OnceLock::new();

#[cfg(target_os = "ios")]
#[unsafe(no_mangle)]
pub extern "C" fn skyshield_game_ios_set_share_callback(callback: IosShareCallback) {
  let _ = IOS_SHARE.set(callback);
}

#[cfg(target_os = "ios")]
pub fn share_image(png_bytes: &[u8], text: &str) -> bool {
  use std::ffi::CString;

  let Some(callback) = IOS_SHARE.get() else {
    return false;
  };
  let Ok(path) = write_share_temp(png_bytes) else {
    return false;
  };
  let Ok(c_path) = CString::new(path.to_string_lossy().as_bytes()) else {
    return false;
  };
  let Ok(c_text) = CString::new(text) else {
    return false;
  };
  callback(c_path.as_ptr(), c_text.as_ptr());
  true
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub fn share_image(png_bytes: &[u8], _text: &str) -> bool {
  let _ = write_share_temp(png_bytes);
  false
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn share_image_writes_png_file_and_returns_false_without_native_host() {
    let dummy_bytes = b"fake-png-data";
    let result = share_image(dummy_bytes, "Check out my score!");
    assert!(!result);
    let path = std::env::temp_dir().join("skyshield-result.png");
    let written = std::fs::read(&path).expect("read temp share file");
    assert_eq!(written, dummy_bytes);
    let _ = std::fs::remove_file(&path);
  }
}
