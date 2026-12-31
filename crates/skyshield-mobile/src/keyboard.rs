use std::sync::{
  OnceLock,
  atomic::{AtomicU32, Ordering},
};

static INSET_DP: AtomicU32 = AtomicU32::new(0);
static NAV_INSET_DP: AtomicU32 = AtomicU32::new(0);
static EVENTS: OnceLock<(async_channel::Sender<f32>, async_channel::Receiver<f32>)> =
  OnceLock::new();

fn events() -> &'static (async_channel::Sender<f32>, async_channel::Receiver<f32>) {
  EVENTS.get_or_init(async_channel::unbounded)
}

pub(crate) fn inset() -> f32 {
  INSET_DP.load(Ordering::Relaxed) as f32
}

pub(crate) fn nav_inset() -> f32 {
  NAV_INSET_DP.load(Ordering::Relaxed) as f32
}

pub(crate) async fn next() -> Option<f32> {
  events().1.recv().await.ok()
}

pub(crate) fn set_inset_dp(bottom_dp: i32) {
  let clamped = bottom_dp.max(0) as u32;
  let prev = INSET_DP.swap(clamped, Ordering::Relaxed);
  if prev != clamped {
    let _ = events().0.try_send(clamped as f32);
  }
}

pub(crate) fn set_nav_inset_dp(bottom_dp: i32) {
  let clamped = bottom_dp.max(0) as u32;
  let prev = NAV_INSET_DP.swap(clamped, Ordering::Relaxed);
  if prev != clamped {
    let _ = events().0.try_send(clamped as f32);
  }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_ua_com_nicom_skyshield_MainActivity_nativeImeInset(
  _env: *mut std::ffi::c_void,
  _activity: *mut std::ffi::c_void,
  bottom_dp: i32,
) {
  set_inset_dp(bottom_dp);
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_ua_com_nicom_skyshield_MainActivity_nativeNavBarInset(
  _env: *mut std::ffi::c_void,
  _activity: *mut std::ffi::c_void,
  bottom_dp: i32,
) {
  set_nav_inset_dp(bottom_dp);
}

#[cfg(test)]
mod tests {
  #[test]
  fn nav_inset_clamps_negative_and_updates_value() {
    super::set_nav_inset_dp(-10);
    assert_eq!(super::nav_inset(), 0.0);
    super::set_nav_inset_dp(48);
    assert_eq!(super::nav_inset(), 48.0);
    super::set_nav_inset_dp(0);
    assert_eq!(super::nav_inset(), 0.0);
  }
}
