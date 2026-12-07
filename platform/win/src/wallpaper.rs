//! The desktop's wallpaper: a picture (PNG, JPEG, BMP or GIF) that GDI+ decodes and scales to fill
//! each screen at the screen's own pixels, under the classic desktop's icons. The classic look is
//! drawn at whole-number sizes; a photograph is not: it is drawn smooth, at full resolution.
//!
//! What is drawn is one picture as large as all screens together (window pixels of the desktop
//! window, which covers them all), made again only when the screens or the setting change. Each
//! screen is filled the way Windows' "Fill" does it: the picture as large as needed to cover the
//! screen, its middle kept, the edges that stick out cut off. Between screens of different sizes
//! the desktop color shows.

use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::OnceLock;

use windows_sys::Win32::Foundation::{LPARAM, RECT};
use windows_sys::Win32::Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR};
use windows_sys::Win32::Graphics::GdiPlus::{
    GdipCreateBitmapFromFile, GdipCreateBitmapFromScan0, GdipCreateBitmapFromStream, GdipCreateImageAttributes,
    GdipDeleteGraphics, GdipDisposeImage, GdipDisposeImageAttributes, GdipDrawImageRectRectI, GdipGetImageGraphicsContext,
    GdipGetImageHeight, GdipGetImageWidth, GdipSetImageAttributesWrapMode, GdipSetInterpolationMode, GdipSetPixelOffsetMode,
    GdiplusStartup, GdiplusStartupInput, GpBitmap, GpGraphics, GpImage, GpImageAttributes, InterpolationModeHighQualityBicubic,
    Ok as GP_OK, PixelOffsetModeHighQuality, UnitPixel, WrapModeTileFlipXY,
};
use windows_sys::Win32::UI::Shell::SHCreateMemStream;

use crate::log::log;
use crate::util::wide;

/// GDI+'s PixelFormat32bppARGB (gdipluspixelformats.h): 8 bits each of B, G, R and A in memory,
/// the framebuffer's 0xAARRGGBB.
const PIXEL_FORMAT_32BPP_ARGB: i32 = 0x0026_200A;

/// Where the picture comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// The Windows 2000 picture that comes with Bevel95.
    Windows2000,
    /// A picture of one's own.
    File(PathBuf),
}

/// The wallpaper drawn for the desktop window: `width` x `height` window pixels, row by row.
pub struct Wall {
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<u32>,
    /// What it was drawn for: the picture, the screens (window pixels) and the desktop color.
    pub made_for: (Source, Vec<[i32; 4]>, u32),
}

impl Wall {
    /// The pixel at window pixel (x, y), if there is one.
    pub fn at(&self, x: i32, y: i32) -> Option<u32> {
        (x >= 0 && y >= 0 && x < self.width && y < self.height).then(|| self.pixels[(y * self.width + x) as usize])
    }
}

/// The screens, in the desktop window's pixels (`origin`: the window's top-left corner on the
/// screen, the virtual screen's).
pub fn screens(origin: (i32, i32)) -> Vec<RECT> {
    unsafe extern "system" fn each(_: HMONITOR, _: HDC, r: *mut RECT, data: LPARAM) -> windows_sys::core::BOOL {
        // SAFETY: `data` is the Vec below, alive for the whole EnumDisplayMonitors call, and `r`
        // is the monitor's rectangle Windows hands over.
        unsafe {
            let list = &mut *(data as *mut Vec<RECT>);
            list.push(*r);
        }
        1
    }
    let mut list: Vec<RECT> = Vec::new();
    // SAFETY: the callback only pushes into `list`, which outlives the call.
    unsafe { EnumDisplayMonitors(null_mut(), null(), Some(each), &mut list as *mut Vec<RECT> as LPARAM) };
    list.iter()
        .map(|r| RECT { left: r.left - origin.0, top: r.top - origin.1, right: r.right - origin.0, bottom: r.bottom - origin.1 })
        .collect()
}

/// The screens as plain numbers (left, top, right, bottom), to compare.
pub fn key(screens: &[RECT]) -> Vec<[i32; 4]> {
    screens.iter().map(|r| [r.left, r.top, r.right, r.bottom]).collect()
}

/// GDI+ is started once, on the first wallpaper, and kept for the program's life.
fn gdiplus() -> bool {
    static STARTED: OnceLock<bool> = OnceLock::new();
    *STARTED.get_or_init(|| {
        let input = GdiplusStartupInput { GdiplusVersion: 1, ..Default::default() };
        let mut token = 0usize;
        // SAFETY: valid input; no output wanted (no background thread suppressed).
        let status = unsafe { GdiplusStartup(&mut token, &input, null_mut()) };
        if status != GP_OK {
            log(&format!("wallpaper: GdiplusStartup failed ({status}); the plain desktop color shows"));
        }
        status == GP_OK
    })
}

/// Releases a COM object (IUnknown::Release, the third entry of its table).
///
/// # Safety
/// `object` is a live COM interface pointer owned by the caller.
unsafe fn release(object: *mut c_void) {
    type Release = unsafe extern "system" fn(*mut c_void) -> u32;
    // SAFETY: by the caller's promise, `object` points at a COM object whose first field is its
    // function table; IUnknown's Release is the third entry of every such table.
    unsafe {
        let table = *(object as *const *const Release);
        (*table.add(2))(object);
    }
}

/// A decoded picture, with what it was read from.
struct Picture {
    image: *mut GpImage,
    stream: *mut c_void,
}

impl Picture {
    fn open(source: &Source) -> Option<Picture> {
        let mut bitmap: *mut GpBitmap = null_mut();
        match source {
            Source::Windows2000 => {
                let bytes = bevel_core::desktop::WINDOWS_2000_WALLPAPER;
                // SAFETY: the bytes are copied into the new stream.
                let stream = unsafe { SHCreateMemStream(bytes.as_ptr(), bytes.len() as u32) };
                if stream.is_null() {
                    log("wallpaper: SHCreateMemStream failed");
                    return None;
                }
                // SAFETY: a live stream; GDI+ reads it while the bitmap lives, so it is released
                // only after the bitmap (`Drop`).
                let status = unsafe { GdipCreateBitmapFromStream(stream, &mut bitmap) };
                if status != GP_OK || bitmap.is_null() {
                    log(&format!("wallpaper: the Windows 2000 picture could not be decoded ({status})"));
                    // SAFETY: ours, not used again.
                    unsafe { release(stream) };
                    return None;
                }
                Some(Picture { image: bitmap.cast(), stream })
            }
            Source::File(path) => {
                let name = wide(&path.to_string_lossy());
                // SAFETY: a terminated path.
                let status = unsafe { GdipCreateBitmapFromFile(name.as_ptr(), &mut bitmap) };
                if status != GP_OK || bitmap.is_null() {
                    // The log never holds file names: only that the owner's picture failed.
                    log(&format!("wallpaper: the picture in settings.txt could not be read ({status}); the Windows 2000 picture shows"));
                    return None;
                }
                Some(Picture { image: bitmap.cast(), stream: null_mut() })
            }
        }
    }

    fn size(&self) -> (i32, i32) {
        let (mut w, mut h) = (0u32, 0u32);
        // SAFETY: a live image.
        unsafe {
            GdipGetImageWidth(self.image, &mut w);
            GdipGetImageHeight(self.image, &mut h);
        }
        (w as i32, h as i32)
    }
}

impl Drop for Picture {
    fn drop(&mut self) {
        // SAFETY: ours; the image goes before the stream it reads.
        unsafe {
            GdipDisposeImage(self.image);
            if !self.stream.is_null() {
                release(self.stream);
            }
        }
    }
}

/// The part of a `picture` (width, height) that fills a `screen` (width, height) as Windows'
/// "Fill" does: as much of the picture as has the screen's shape, from its middle.
pub fn fill_crop(picture: (i32, i32), screen: (i32, i32)) -> (i32, i32, i32, i32) {
    let (pw, ph) = (i64::from(picture.0.max(1)), i64::from(picture.1.max(1)));
    let (sw, sh) = (i64::from(screen.0.max(1)), i64::from(screen.1.max(1)));
    if pw * sh > ph * sw {
        // The picture is wider than the screen: its sides are cut.
        let w = ph * sw / sh;
        (((pw - w) / 2) as i32, 0, w as i32, ph as i32)
    } else {
        let h = pw * sh / sw;
        (0, ((ph - h) / 2) as i32, pw as i32, h as i32)
    }
}

/// The wallpaper for a desktop window of `size` window pixels holding `screens` (window pixels),
/// the desktop color `back` between them. `None` if GDI+ could not draw it (logged); a picture of
/// one's own that cannot be read falls back to the Windows 2000 picture.
pub fn render(source: &Source, screens: &[RECT], size: (i32, i32), back: u32) -> Option<Wall> {
    if size.0 <= 0 || size.1 <= 0 || !gdiplus() {
        return None;
    }
    let picture = Picture::open(source).or_else(|| match source {
        Source::File(_) => Picture::open(&Source::Windows2000),
        Source::Windows2000 => None,
    })?;
    let (pw, ph) = picture.size();
    if pw <= 0 || ph <= 0 {
        return None;
    }
    let mut pixels = vec![back | 0xFF00_0000; size.0 as usize * size.1 as usize];
    let mut target: *mut GpBitmap = null_mut();
    let mut graphics: *mut GpGraphics = null_mut();
    let mut attributes: *mut GpImageAttributes = null_mut();
    // SAFETY: `pixels` holds size.0 * size.1 32-bit pixels, rows of size.0 * 4 bytes, and lives
    // until the bitmap drawn into it is disposed below.
    unsafe {
        if GdipCreateBitmapFromScan0(size.0, size.1, size.0 * 4, PIXEL_FORMAT_32BPP_ARGB, pixels.as_mut_ptr().cast(), &mut target) != GP_OK
            || GdipGetImageGraphicsContext(target.cast(), &mut graphics) != GP_OK
        {
            log("wallpaper: GDI+ could not draw into the desktop's picture");
            if !target.is_null() {
                GdipDisposeImage(target.cast());
            }
            return None;
        }
        GdipSetInterpolationMode(graphics, InterpolationModeHighQualityBicubic);
        GdipSetPixelOffsetMode(graphics, PixelOffsetModeHighQuality);
        // Mirrored edges: the smooth scaling then has no dark seam at the picture's border.
        if GdipCreateImageAttributes(&mut attributes) == GP_OK {
            GdipSetImageAttributesWrapMode(attributes, WrapModeTileFlipXY, 0, 0);
        }
        for s in screens {
            let (w, h) = (s.right - s.left, s.bottom - s.top);
            if w <= 0 || h <= 0 {
                continue;
            }
            let (cx, cy, cw, ch) = fill_crop((pw, ph), (w, h));
            GdipDrawImageRectRectI(graphics, picture.image, s.left, s.top, w, h, cx, cy, cw, ch, UnitPixel, attributes, 0, null_mut());
        }
        if !attributes.is_null() {
            GdipDisposeImageAttributes(attributes);
        }
        GdipDeleteGraphics(graphics);
        GdipDisposeImage(target.cast());
    }
    for p in &mut pixels {
        *p |= 0xFF00_0000;
    }
    Some(Wall { width: size.0, height: size.1, pixels, made_for: (source.clone(), key(screens), back) })
}

/// The source the settings name: `None` for the plain color.
pub fn source_of(kind: bevel_core::config::Wallpaper, file: Option<String>) -> Option<Source> {
    use bevel_core::config::Wallpaper;
    match (kind, file) {
        (Wallpaper::Plain, _) => None,
        (Wallpaper::File, Some(path)) => Some(Source::File(Path::new(&path).to_path_buf())),
        _ => Some(Source::Windows2000),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_keeps_the_middle_and_the_screens_shape() {
        // The 3840x2160 picture on a 1920x1080 screen: all of it.
        assert_eq!(fill_crop((3840, 2160), (1920, 1080)), (0, 0, 3840, 2160));
        // On a 4:3 screen the sides go.
        assert_eq!(fill_crop((3840, 2160), (1600, 1200)), (480, 0, 2880, 2160));
        // On a portrait screen, most of the width goes.
        assert_eq!(fill_crop((3840, 2160), (1080, 1920)), (1312, 0, 1215, 2160));
        // On an ultrawide screen, the top and bottom go.
        assert_eq!(fill_crop((3840, 2160), (3440, 1440)), (0, 276, 3840, 1607));
    }
}
