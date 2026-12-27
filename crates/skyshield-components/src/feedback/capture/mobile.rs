use gpui_kit::{App, Task, Window};
use image::{DynamicImage, ImageFormat};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

#[cfg(target_os = "android")]
pub(super) fn capture(window: &Window, cx: &App) -> Task<Option<DynamicImage>> {
  use gpui_mobile::android::jni::{activity, with_env};
  use jni::objects::{JByteArray, JObject, JValue};

  let Ok(RawWindowHandle::AndroidNdk(handle)) =
    HasWindowHandle::window_handle(window).map(|h| h.as_raw())
  else {
    return Task::ready(None);
  };
  let native_window = handle.a_native_window.as_ptr().cast();
  let Ok((activity, surface, width, height)) = with_env(|env| {
    // The borrowed GPUI handle is live here. The derived Java Surface retains it.
    let (width, height, surface) = unsafe {
      let width = ndk_sys::ANativeWindow_getWidth(native_window);
      let height = ndk_sys::ANativeWindow_getHeight(native_window);
      let surface = ndk_sys::ANativeWindow_toSurface(env.get_raw().cast(), native_window);
      (width, height, JObject::from_raw(env, surface.cast()))
    };
    if env.exception_check() {
      env.exception_clear();
      return Err("could not obtain the capture surface".into());
    }
    if surface.is_null() || width <= 0 || height <= 0 {
      return Err("capture surface is unavailable".into());
    }
    let activity = activity(env)?;
    let refs = (|| {
      Ok::<_, jni::errors::Error>((
        env.new_global_ref(activity)?,
        env.new_global_ref(surface)?,
        width,
        height,
      ))
    })();
    if refs.is_err() {
      env.exception_clear();
    }
    refs.map_err(|err| err.to_string())
  }) else {
    return Task::ready(None);
  };

  cx.background_executor().spawn(async move {
    let png = with_env(|env| {
      let result = (|| {
        let png = env
          .call_method(
            &activity,
            jni::jni_str!("captureFeedbackScreenshot"),
            jni::jni_sig!("(Landroid/view/Surface;II)[B"),
            &[
              JValue::Object(surface.as_obj()),
              JValue::Int(width),
              JValue::Int(height),
            ],
          )?
          .l()?;
        if png.is_null() {
          return Ok(None);
        }
        let png = JByteArray::cast_local(env, png)?;
        env.convert_byte_array(&png).map(Some)
      })();
      if result.is_err() {
        env.exception_clear();
      }
      result.map_err(|err| err.to_string())
    })
    .ok()??;
    image::load_from_memory_with_format(&png, ImageFormat::Png).ok()
  })
}

#[cfg(target_os = "ios")]
pub(super) fn capture(window: &Window, cx: &App) -> Task<Option<DynamicImage>> {
  use std::{cell::Cell, ptr::NonNull, rc::Rc};

  use block2::RcBlock;
  use objc2::{MainThreadMarker, rc::Retained};
  use objc2_ui_kit::{
    UIGraphicsImageRenderer, UIGraphicsImageRendererContext, UIGraphicsImageRendererFormat,
    UIGraphicsImageRendererFormatRange, UIView,
  };

  let Some(main_thread) = MainThreadMarker::new() else {
    return Task::ready(None);
  };
  let Ok(RawWindowHandle::UiKit(handle)) =
    HasWindowHandle::window_handle(window).map(|h| h.as_raw())
  else {
    return Task::ready(None);
  };
  // GPUI's UIKit handle contains its Metal-backed UIView, not the host UIWindow.
  let Some(view) = (unsafe { Retained::<UIView>::retain(handle.ui_view.as_ptr().cast()) }) else {
    return Task::ready(None);
  };
  let Some(native_window) = view.window() else {
    return Task::ready(None);
  };
  let background = cx.background_executor().clone();

  cx.foreground_executor().spawn(async move {
    let attached_window = view.window()?;
    if !std::ptr::eq(&*native_window, &*attached_window) {
      return None;
    }
    let bounds = native_window.bounds();
    if native_window.isHidden() || bounds.size.width <= 0. || bounds.size.height <= 0. {
      return None;
    }
    let format = UIGraphicsImageRendererFormat::preferredFormat();
    format.setScale(view.contentScaleFactor());
    format.setPreferredRange(UIGraphicsImageRendererFormatRange::Standard);
    let renderer =
      UIGraphicsImageRenderer::initWithBounds_format(main_thread.alloc(), bounds, &format);
    let drawn = Rc::new(Cell::new(false));
    let captured = drawn.clone();
    let actions = RcBlock::new(move |_: NonNull<UIGraphicsImageRendererContext>| {
      // Read the presented hierarchy without forcing a new GPUI layout or frame.
      captured.set(native_window.drawViewHierarchyInRect_afterScreenUpdates(bounds, false));
    });
    // UIKit invokes the action synchronously on the calling (main) thread.
    let png = unsafe { renderer.PNGDataWithActions(RcBlock::as_ptr(&actions)) };
    if !drawn.get() {
      return None;
    }
    let png = png.to_vec();
    background
      .spawn(async move { image::load_from_memory_with_format(&png, ImageFormat::Png).ok() })
      .await
  })
}
