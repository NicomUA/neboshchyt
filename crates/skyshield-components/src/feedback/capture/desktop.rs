use gpui_kit::{App, Task, Window};
use image::DynamicImage;

/// Call and await this before opening the feedback dialog: native frames can arrive asynchronously.
pub(super) fn capture(window: &Window, cx: &App) -> Task<Option<DynamicImage>> {
  #[cfg(target_os = "macos")]
  return macos::capture(window, cx);

  #[cfg(target_os = "windows")]
  return windows_capture::capture(window, cx);

  #[cfg(target_os = "linux")]
  return x11::capture(window, cx);

  #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
  {
    let _ = (window, cx);
    Task::ready(None)
  }
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
fn pixel_count(width: u32, height: u32) -> Option<usize> {
  let count = width.checked_mul(height)?;
  (count != 0 && count <= 32 * 1024 * 1024).then_some(count as usize)
}

#[cfg(target_os = "macos")]
mod macos {
  use std::{sync::Mutex, time::Duration};

  use block2::RcBlock;
  use futures::{channel::oneshot, future};
  use gpui_kit::{App, Task, Window};
  use image::{DynamicImage, RgbaImage};
  use objc2::{
    msg_send,
    rc::{Allocated, Retained, autoreleasepool},
    runtime::{AnyClass, AnyObject, Bool},
    sel,
  };
  use objc2_core_foundation::{CGPoint, CGRect, CGSize};
  use objc2_core_graphics::{
    CGBitmapContextCreate, CGColorSpace, CGContext, CGImage, CGImageAlphaInfo,
    CGImageByteOrderInfo, kCGColorSpaceSRGB,
  };
  use objc2_foundation::{NSArray, NSBundle, NSString};
  use raw_window_handle::{HasWindowHandle, RawWindowHandle};

  pub(super) fn capture(window: &Window, cx: &App) -> Task<Option<DynamicImage>> {
    let Some(receiver) = autoreleasepool(|_| request(window)) else {
      return Task::ready(None);
    };
    let timeout = cx.background_executor().timer(Duration::from_secs(2));
    cx.background_executor().spawn(async move {
      match future::select(receiver, timeout).await {
        future::Either::Left((Ok(image), _)) => image,
        _ => None,
      }
    })
  }

  fn request(window: &Window) -> Option<oneshot::Receiver<Option<DynamicImage>>> {
    let RawWindowHandle::AppKit(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw()
    else {
      return None;
    };
    // GPUI lends its NSView on the AppKit thread. Only its window number crosses threads.
    let window_number = unsafe {
      let view = handle.ns_view.cast::<AnyObject>().as_ref();
      let native: Option<Retained<AnyObject>> = msg_send![view, window];
      let number: isize = msg_send![&*native?, windowNumber];
      u32::try_from(number).ok().filter(|&number| number != 0)?
    };

    // Load at runtime so macOS versions without the current-process API can still launch.
    let bundle = NSBundle::bundleWithPath(&NSString::from_str(
      "/System/Library/Frameworks/ScreenCaptureKit.framework",
    ))?;
    if !bundle.isLoaded() && !unsafe { bundle.load() } {
      return None;
    }
    let content = AnyClass::get(c"SCShareableContent")?;
    if !content
      .metaclass()
      .responds_to(sel!(getCurrentProcessShareableContentWithCompletionHandler:))
    {
      return None;
    }

    let (send, receive) = oneshot::channel();
    let send = Mutex::new(Some(send));
    let completion = RcBlock::new(move |content: *mut AnyObject, error: *mut AnyObject| {
      let Some(send) = send.lock().ok().and_then(|mut send| send.take()) else {
        return;
      };
      if !send.is_canceled()
        && error.is_null()
        && let Some(content) = unsafe { content.as_ref() }
      {
        let _ = autoreleasepool(|_| request_image(content, window_number, send));
      }
    });
    // This documented API limits capture to content available to the current process.
    let _: () = unsafe {
      msg_send![content, getCurrentProcessShareableContentWithCompletionHandler: &*completion]
    };
    Some(receive)
  }

  fn request_image(
    content: &AnyObject,
    window_number: u32,
    send: oneshot::Sender<Option<DynamicImage>>,
  ) -> Option<()> {
    let filter_class = AnyClass::get(c"SCContentFilter")?;
    let config_class = AnyClass::get(c"SCStreamConfiguration")?;
    let manager = AnyClass::get(c"SCScreenshotManager")?;
    // These selectors and result types are from the ScreenCaptureKit SDK headers.
    unsafe {
      let windows: Option<Retained<NSArray<AnyObject>>> = msg_send![content, windows];
      let windows = windows?;
      let window = (0..windows.count()).find_map(|ix| {
        let window = windows.objectAtIndex(ix);
        let number: u32 = msg_send![&*window, windowID];
        if number != window_number {
          return None;
        }
        let app: Option<Retained<AnyObject>> = msg_send![&*window, owningApplication];
        let pid: i32 = msg_send![&*app?, processID];
        (pid as u32 == std::process::id()).then_some(window)
      })?;
      let alloc: Allocated<AnyObject> = msg_send![filter_class, alloc];
      let filter: Option<Retained<AnyObject>> =
        msg_send![alloc, initWithDesktopIndependentWindow: &*window];
      let filter = filter?;
      let rect: CGRect = msg_send![&*filter, contentRect];
      let scale: f32 = msg_send![&*filter, pointPixelScale];
      let width = (rect.size.width * f64::from(scale)).round() as u32;
      let height = (rect.size.height * f64::from(scale)).round() as u32;
      super::pixel_count(width, height)?;

      let config: Option<Retained<AnyObject>> = msg_send![config_class, new];
      let config = config?;
      let _: () = msg_send![&*config, setWidth: width as usize];
      let _: () = msg_send![&*config, setHeight: height as usize];
      let _: () = msg_send![&*config, setShowsCursor: Bool::NO];
      let _: () = msg_send![&*config, setIgnoreShadowsSingleWindow: Bool::YES];

      let send = Mutex::new(Some(send));
      let completion = RcBlock::new(move |image: *const CGImage, error: *mut AnyObject| {
        let Some(send) = send.lock().ok().and_then(|mut send| send.take()) else {
          return;
        };
        let image = if !send.is_canceled() && error.is_null() {
          image.as_ref().and_then(copy_image)
        } else {
          None
        };
        let _ = send.send(image);
      });
      let _: () = msg_send![manager, captureImageWithFilter: &*filter, configuration: &*config, completionHandler: &*completion];
    }
    Some(())
  }

  fn copy_image(image: &CGImage) -> Option<DynamicImage> {
    let width = u32::try_from(CGImage::width(Some(image))).ok()?;
    let height = u32::try_from(CGImage::height(Some(image))).ok()?;
    let mut pixels = vec![0; super::pixel_count(width, height)? * 4];
    let space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }))?;
    // The context borrows this initialized buffer and is dropped before Rust reads it.
    let context = unsafe {
      CGBitmapContextCreate(
        pixels.as_mut_ptr().cast(),
        width as usize,
        height as usize,
        8,
        width as usize * 4,
        Some(&space),
        CGImageAlphaInfo::NoneSkipLast.0 | CGImageByteOrderInfo::Order32Big.0,
      )?
    };
    CGContext::draw_image(
      Some(&context),
      CGRect::new(
        CGPoint::ZERO,
        CGSize::new(f64::from(width), f64::from(height)),
      ),
      Some(image),
    );
    drop(context);
    for pixel in pixels.as_chunks_mut::<4>().0 {
      pixel[3] = 255;
    }
    RgbaImage::from_raw(width, height, pixels).map(DynamicImage::ImageRgba8)
  }
}

#[cfg(target_os = "windows")]
mod windows_capture {
  use std::{
    thread,
    time::{Duration, Instant},
  };

  use gpui_kit::{App, Task, Window};
  use image::{DynamicImage, RgbaImage};
  use raw_window_handle::{HasWindowHandle, RawWindowHandle};
  use windows::{
    Graphics::{
      Capture::{
        Direct3D11CaptureFrame, Direct3D11CaptureFramePool, GraphicsCaptureItem,
        GraphicsCaptureSession,
      },
      DirectX::{Direct3D11::IDirect3DDevice, DirectXPixelFormat},
    },
    Win32::{
      Foundation::{HMODULE, HWND},
      Graphics::{
        Direct3D::D3D_DRIVER_TYPE_HARDWARE,
        Direct3D11::{
          D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_MAP_READ,
          D3D11_MAPPED_SUBRESOURCE, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING,
          D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D,
        },
        Dxgi::{Common::DXGI_FORMAT_B8G8R8A8_UNORM, IDXGIDevice},
      },
      System::WinRT::{
        Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess},
        Graphics::Capture::IGraphicsCaptureItemInterop,
        RO_INIT_MULTITHREADED, RO_INIT_SINGLETHREADED, RO_INIT_TYPE, RoInitialize, RoUninitialize,
      },
    },
    core::{Interface, factory},
  };

  pub(super) fn capture(window: &Window, cx: &App) -> Task<Option<DynamicImage>> {
    let Some(item) = capture_item(window) else {
      return Task::ready(None);
    };
    // The WinRT apartment and the synchronous D3D readback stay on one worker thread.
    cx.background_executor()
      .spawn(async move { capture_frame(item) })
  }

  struct Apartment;

  impl Apartment {
    fn new(kind: RO_INIT_TYPE) -> Option<Self> {
      // Each successful initialization needs a matching uninitialize on this thread.
      unsafe { RoInitialize(kind) }.ok()?;
      Some(Self)
    }
  }

  impl Drop for Apartment {
    fn drop(&mut self) {
      unsafe { RoUninitialize() };
    }
  }

  fn capture_item(window: &Window) -> Option<GraphicsCaptureItem> {
    let RawWindowHandle::Win32(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw()
    else {
      return None;
    };
    let _apartment = Apartment::new(RO_INIT_SINGLETHREADED)?;
    if !GraphicsCaptureSession::IsSupported().ok()? {
      return None;
    }
    let interop = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>().ok()?;
    // Bind to the borrowed GPUI window before handing the agile item off to the worker.
    unsafe { interop.CreateForWindow(HWND(handle.hwnd.get() as *mut _)) }.ok()
  }

  fn capture_frame(item: GraphicsCaptureItem) -> Option<DynamicImage> {
    let _apartment = Apartment::new(RO_INIT_MULTITHREADED)?;
    let size = item.Size().ok()?;
    super::pixel_count(
      u32::try_from(size.Width).ok()?,
      u32::try_from(size.Height).ok()?,
    )?;
    let mut device = None;
    let mut context = None;
    // D3D writes the device and immediate context into the supplied out parameters.
    unsafe {
      D3D11CreateDevice(
        None,
        D3D_DRIVER_TYPE_HARDWARE,
        HMODULE::default(),
        D3D11_CREATE_DEVICE_BGRA_SUPPORT,
        None,
        D3D11_SDK_VERSION,
        Some(&mut device),
        None,
        Some(&mut context),
      )
    }
    .ok()?;
    let (device, context) = (device?, context?);
    let dxgi = device.cast::<IDXGIDevice>().ok()?;
    let winrt = unsafe { CreateDirect3D11DeviceFromDXGIDevice(&dxgi) }
      .ok()?
      .cast::<IDirect3DDevice>()
      .ok()?;
    let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
      &winrt,
      DirectXPixelFormat::B8G8R8A8UIntNormalized,
      1,
      size,
    )
    .ok()?;
    let image = (|| {
      let session = pool.CreateCaptureSession(&item).ok()?;
      // Keep the standard OS capture indicator; disabling it can require extra consent.
      let image = (|| {
        session.SetIsCursorCaptureEnabled(false).ok()?;
        session.StartCapture().ok()?;
        let deadline = Instant::now() + Duration::from_secs(1);
        while Instant::now() < deadline {
          if let Ok(frame) = pool.TryGetNextFrame() {
            let image = copy_frame(&frame, &device, &context);
            let _ = frame.Close();
            return image;
          }
          thread::sleep(Duration::from_millis(10));
        }
        None
      })();
      let _ = session.Close();
      image
    })();
    let _ = pool.Close();
    image
  }

  fn copy_frame(
    frame: &Direct3D11CaptureFrame,
    device: &ID3D11Device,
    context: &ID3D11DeviceContext,
  ) -> Option<DynamicImage> {
    let size = frame.ContentSize().ok()?;
    let width = u32::try_from(size.Width).ok()?;
    let height = u32::try_from(size.Height).ok()?;
    let count = super::pixel_count(width, height)?;
    let surface = frame
      .Surface()
      .ok()?
      .cast::<IDirect3DDxgiInterfaceAccess>()
      .ok()?;
    // The frame owns the source texture. Copy to a CPU-readable staging texture before mapping.
    unsafe {
      let source: ID3D11Texture2D = surface.GetInterface().ok()?;
      let mut desc = D3D11_TEXTURE2D_DESC::default();
      source.GetDesc(&mut desc);
      if desc.Width != width || desc.Height != height || desc.Format != DXGI_FORMAT_B8G8R8A8_UNORM {
        // A resize can leave unused pixels or clip content in the old frame pool.
        return None;
      }
      desc.Usage = D3D11_USAGE_STAGING;
      desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
      desc.BindFlags = 0;
      desc.MiscFlags = 0;
      let mut staging = None;
      device
        .CreateTexture2D(&desc, None, Some(&mut staging))
        .ok()?;
      let staging = staging?;
      context.CopyResource(&staging, &source);
      let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
      context
        .Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))
        .ok()?;
      let stride = mapped.RowPitch as usize;
      let row_len = width as usize * 4;
      let mut pixels = Vec::new();
      if !mapped.pData.is_null() && stride >= row_len && pixels.try_reserve_exact(count * 4).is_ok()
      {
        let data = mapped.pData.cast::<u8>();
        for y in 0..height as usize {
          pixels.extend_from_slice(std::slice::from_raw_parts(data.add(y * stride), row_len));
        }
      }
      context.Unmap(&staging, 0);
      for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
        pixel[3] = 255;
      }
      RgbaImage::from_raw(width, height, pixels).map(DynamicImage::ImageRgba8)
    }
  }
}

#[cfg(target_os = "linux")]
mod x11 {
  use gpui_kit::{App, Task, Window};
  use image::{DynamicImage, RgbImage};
  use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
  use x11rb::{
    connection::Connection,
    protocol::{
      composite::ConnectionExt as _,
      xproto::{ConnectionExt as _, ImageFormat, ImageOrder, VisualClass},
    },
    xcb_ffi::XCBConnection,
  };

  pub(super) fn capture(window: &Window, cx: &App) -> Task<Option<DynamicImage>> {
    // Wayland's standard portal requires user source selection; it cannot guarantee this window.
    let Some(pixels) = read_pixmap(window) else {
      return Task::ready(None);
    };
    cx.background_executor()
      .spawn(async move { pixels.into_image() })
  }

  struct PixmapPixels {
    width: u32,
    height: u32,
    data: Vec<u8>,
    shifts: [u32; 3],
    big_endian: bool,
  }

  fn read_pixmap(window: &Window) -> Option<PixmapPixels> {
    let RawWindowHandle::Xcb(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw() else {
      return None;
    };
    let RawDisplayHandle::Xcb(display) = window.display_handle().ok()?.as_raw() else {
      return None;
    };
    // Borrow GPUI's connection for this call, on the same thread. An XID alone does not identify a display.
    let conn =
      unsafe { XCBConnection::from_raw_xcb_connection(display.connection?.as_ptr(), false) }
        .ok()?;
    let xid = handle.window.get();
    let version = conn.composite_query_version(0, 2).ok()?.reply().ok()?;
    if (version.major_version, version.minor_version) < (0, 2) {
      return None;
    }
    let attributes = conn.get_window_attributes(xid).ok()?.reply().ok()?;
    let visual = conn
      .setup()
      .roots
      .get(usize::try_from(display.screen).ok()?)?
      .allowed_depths
      .iter()
      .flat_map(|depth| &depth.visuals)
      .find(|visual| visual.visual_id == attributes.visual)?;
    if visual.class != VisualClass::TRUE_COLOR {
      return None;
    }
    let masks = [visual.red_mask, visual.green_mask, visual.blue_mask];
    let shifts = masks.map(u32::trailing_zeros);
    if masks
      .iter()
      .zip(shifts)
      .any(|(&mask, shift)| mask == 0 || mask >> shift != 0xff)
    {
      return None;
    }

    // Only read a compositor-redirected backing pixmap. A root/window GetImage can expose unrelated pixels.
    let pixmap = conn.generate_id().ok()?;
    conn
      .composite_name_window_pixmap(xid, pixmap)
      .ok()?
      .check()
      .ok()?;
    let pixels = (|| {
      let geometry = conn.get_geometry(pixmap).ok()?.reply().ok()?;
      let format = conn
        .setup()
        .pixmap_formats
        .iter()
        .find(|format| format.depth == geometry.depth)?;
      if format.bits_per_pixel != 32 || format.scanline_pad > 32 {
        return None;
      }
      let (width, height) = (u32::from(geometry.width), u32::from(geometry.height));
      let count = super::pixel_count(width, height)?;
      let data = conn
        .get_image(
          ImageFormat::Z_PIXMAP,
          pixmap,
          0,
          0,
          geometry.width,
          geometry.height,
          u32::MAX,
        )
        .ok()?
        .reply()
        .ok()?
        .data;
      if data.len() != count * 4 {
        return None;
      }
      Some(PixmapPixels {
        width,
        height,
        data,
        shifts,
        big_endian: conn.setup().image_byte_order == ImageOrder::MSB_FIRST,
      })
    })();
    let _ = conn.free_pixmap(pixmap).and_then(|_| conn.flush());
    pixels
  }

  impl PixmapPixels {
    fn into_image(self) -> Option<DynamicImage> {
      let mut rgb = Vec::with_capacity(self.data.len() / 4 * 3);
      for &bytes in self.data.as_chunks::<4>().0 {
        let pixel = if self.big_endian {
          u32::from_be_bytes(bytes)
        } else {
          u32::from_le_bytes(bytes)
        };
        rgb.extend(self.shifts.map(|shift| (pixel >> shift) as u8));
      }
      RgbImage::from_raw(self.width, self.height, rgb).map(DynamicImage::ImageRgb8)
    }
  }

  #[cfg(test)]
  mod tests {
    use super::PixmapPixels;

    #[test]
    fn decodes_x11_pixels_in_server_byte_order() {
      for (big_endian, data) in [(false, vec![30, 20, 10, 0]), (true, vec![0, 10, 20, 30])] {
        let image = PixmapPixels {
          width: 1,
          height: 1,
          data,
          shifts: [16, 8, 0],
          big_endian,
        }
        .into_image()
        .unwrap();
        assert_eq!(image.into_rgb8().into_raw(), [10, 20, 30]);
      }
    }
  }
}
