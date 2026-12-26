//! Primary-screen capture on Windows.
//!
//! GDI `BitBlt` grabs the primary display as BGRA, the frame is converted to
//! RGB, downscaled to the configured maximum width and encoded as JPEG.
//! Everything runs on one dedicated capture thread, so the async runtime is
//! never blocked by the capture itself.

use std::ffi::c_void;
use std::mem::size_of;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::thread;

use tokio::sync::oneshot;
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits,
    ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HDC, SRCCOPY,
};
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};

struct CaptureRequest {
    reply: oneshot::Sender<Option<Vec<u8>>>,
}

/// Handle to the screen-capture worker thread.
pub struct ScreenCapturer {
    tx: Sender<CaptureRequest>,
    /// Live capture settings: the worker reads them before every frame, so
    /// the GUI can change quality/size without restarting anything.
    max_width: Arc<AtomicI32>,
    quality: Arc<AtomicI32>,
}

fn clamp_settings(max_width: i32, jpeg_quality: i32) -> (u32, u8) {
    (
        max_width.clamp(480, 2560) as u32,
        jpeg_quality.clamp(25, 90) as u8,
    )
}

impl ScreenCapturer {
    pub fn new(max_width: i32, jpeg_quality: i32) -> Self {
        let (width, quality) = clamp_settings(max_width, jpeg_quality);
        let live_width = Arc::new(AtomicI32::new(width as i32));
        let live_quality = Arc::new(AtomicI32::new(quality as i32));
        let worker_width = live_width.clone();
        let worker_quality = live_quality.clone();
        let (tx, rx) = mpsc::channel::<CaptureRequest>();
        let _ = thread::Builder::new()
            .name("screen-capture".to_string())
            .spawn(move || {
                while let Ok(request) = rx.recv() {
                    let (max_width, quality) = clamp_settings(
                        worker_width.load(Ordering::Relaxed),
                        worker_quality.load(Ordering::Relaxed),
                    );
                    let frame = capture_jpeg(max_width, quality);
                    let _ = request.reply.send(frame);
                }
            });
        Self {
            tx,
            max_width: live_width,
            quality: live_quality,
        }
    }

    /// Changes the max width / JPEG quality used by the next captured frame.
    pub fn reconfigure(&self, max_width: i32, jpeg_quality: i32) {
        let (width, quality) = clamp_settings(max_width, jpeg_quality);
        self.max_width.store(width as i32, Ordering::Relaxed);
        self.quality.store(quality as i32, Ordering::Relaxed);
    }

    /// Current (clamped) capture settings as `(max_width, jpeg_quality)`.
    pub fn settings(&self) -> (i32, i32) {
        (
            self.max_width.load(Ordering::Relaxed),
            self.quality.load(Ordering::Relaxed),
        )
    }

    /// Request one JPEG frame. Resolves to `None` when capture fails.
    pub async fn grab(&self) -> Option<Vec<u8>> {
        let (reply_tx, reply_rx) = oneshot::channel();
        if self.tx.send(CaptureRequest { reply: reply_tx }).is_err() {
            return None;
        }
        reply_rx.await.ok().flatten()
    }
}

pub fn screen_size() -> Option<(i32, i32)> {
    unsafe {
        let width = GetSystemMetrics(SM_CXSCREEN);
        let height = GetSystemMetrics(SM_CYSCREEN);
        if width > 0 && height > 0 {
            Some((width, height))
        } else {
            None
        }
    }
}

/// Grab the primary display as tightly packed BGRA bytes (top-down rows).
fn grab_screen_bgra(width: i32, height: i32) -> Option<Vec<u8>> {
    unsafe {
        let screen_dc: HDC = GetDC(None);
        if screen_dc.0.is_null() {
            return None;
        }
        let result = (|| -> Option<Vec<u8>> {
            let mem_dc: HDC = CreateCompatibleDC(Some(screen_dc));
            if mem_dc.0.is_null() {
                return None;
            }
            let bitmap = CreateCompatibleBitmap(screen_dc, width, height);
            if bitmap.0.is_null() {
                let _ = DeleteDC(mem_dc);
                return None;
            }
            let old = SelectObject(mem_dc, bitmap.into());
            let blt_ok = BitBlt(mem_dc, 0, 0, width, height, Some(screen_dc), 0, 0, SRCCOPY).is_ok();
            // GetDIBits requires the bitmap not to be selected into a DC.
            let _ = SelectObject(mem_dc, old);

            let buffer = if blt_ok {
                let mut info = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: width,
                        biHeight: -height, // negative = top-down rows
                        biPlanes: 1,
                        biBitCount: 32,
                        biCompression: BI_RGB.0,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                let mut pixels = vec![0u8; width as usize * height as usize * 4];
                let lines = GetDIBits(
                    mem_dc,
                    bitmap,
                    0,
                    height as u32,
                    Some(pixels.as_mut_ptr() as *mut c_void),
                    &mut info,
                    DIB_RGB_COLORS,
                );
                if lines == height {
                    Some(pixels)
                } else {
                    None
                }
            } else {
                None
            };

            let _ = DeleteObject(bitmap.into());
            let _ = DeleteDC(mem_dc);
            buffer
        })();
        let _ = ReleaseDC(None, screen_dc);
        result
    }
}

/// Captures one screen frame and returns it as an RGB JPEG.
fn capture_jpeg(max_width: u32, quality: u8) -> Option<Vec<u8>> {
    let (width, height) = screen_size()?;
    let bgra = grab_screen_bgra(width, height)?;

    let pixel_count = width as usize * height as usize;
    let mut rgb = Vec::with_capacity(pixel_count * 3);
    for pixel in bgra.chunks_exact(4) {
        rgb.push(pixel[2]);
        rgb.push(pixel[1]);
        rgb.push(pixel[0]);
    }
    let image = image::RgbImage::from_raw(width as u32, height as u32, rgb)?;

    let image = if image.width() > max_width {
        let new_height = ((image.height() as f64 * max_width as f64 / image.width() as f64)
            .round() as u32)
            .max(1);
        image::imageops::resize(&image, max_width, new_height, image::imageops::FilterType::Triangle)
    } else {
        image
    };

    let mut output = Vec::with_capacity(64 * 1024);
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut output, quality);
    encoder.encode_image(&image).ok()?;
    Some(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn captures_a_resized_jpeg_frame() {
        let capturer = ScreenCapturer::new(640, 60);
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let frame = runtime.block_on(capturer.grab()).expect("frame");
        assert_eq!(&frame[..2], &[0xFF, 0xD8], "missing JPEG SOI marker");
        assert_eq!(&frame[frame.len() - 2..], &[0xFF, 0xD9], "missing JPEG EOI marker");
        let decoded = image::load_from_memory(&frame).expect("valid JPEG");
        assert!(decoded.width() <= 640, "frame was not resized: {}", decoded.width());
        assert!(decoded.height() > 0);
        // Every call goes through the capture thread again (reusable).
        let second = runtime.block_on(capturer.grab()).expect("second frame");
        assert_eq!(&second[..2], &[0xFF, 0xD8]);
    }

    #[test]
    fn max_width_and_quality_are_clamped() {
        assert_eq!(clamp_settings(10, 500), (480, 90));
        assert_eq!(clamp_settings(99999, 1), (2560, 25));
        assert_eq!(clamp_settings(1280, 60), (1280, 60));
    }

    #[test]
    fn reconfigure_changes_settings_and_next_frames() {
        let capturer = ScreenCapturer::new(640, 60);
        assert_eq!(capturer.settings(), (640, 60));
        capturer.reconfigure(960, 45);
        assert_eq!(capturer.settings(), (960, 45));
        capturer.reconfigure(10, 500);
        assert_eq!(capturer.settings(), (480, 90));

        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let big = runtime.block_on(capturer.grab()).expect("frame at 480");
        let big_width = image::load_from_memory(&big).expect("valid JPEG").width();
        assert!(big_width <= 480, "unexpected width {big_width}");

        // Switching back to a large size is picked up by the next capture
        // (only when the physical screen is wider than 480).
        let (screen_w, _) = screen_size().expect("screen size");
        if screen_w > 640 {
            capturer.reconfigure(640, 30);
            let small = runtime.block_on(capturer.grab()).expect("frame at 640");
            let small_width = image::load_from_memory(&small).expect("valid JPEG").width();
            assert!(
                small_width <= 640 && small_width > big_width,
                "expected wider frame than {big_width}, got {small_width}"
            );
        }
    }
}
