use image::{ImageEncoder, ImageFormat, RgbaImage};
use std::{io, path::Path, ptr};
use windows_sys::Win32::{
    Foundation::{GlobalFree, HGLOBAL, HWND},
    System::{
        DataExchange::{
            CloseClipboard, EmptyClipboard, OpenClipboard, RegisterClipboardFormatW,
            SetClipboardData,
        },
        Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
    },
};
use windows_sys::w;

pub fn save(
    image: &RgbaImage,
    path: &Path,
    format: ImageFormat,
) -> Result<(), Box<dyn std::error::Error>> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    if format == ImageFormat::Jpeg {
        let mut matte = RgbaImage::from_pixel(image.width(), image.height(), image::Rgba([255; 4]));
        image::imageops::overlay(&mut matte, image, 0, 0);
        image::codecs::jpeg::JpegEncoder::new_with_quality(file.as_file_mut(), 90)
            .encode_image(&image::DynamicImage::ImageRgba8(matte).into_rgb8())?;
    } else {
        image.write_to(file.as_file_mut(), format)?;
    }
    file.as_file().sync_all()?;
    file.persist_noclobber(path)?;
    Ok(())
}

struct Clipboard;
impl Drop for Clipboard {
    fn drop(&mut self) {
        // SAFETY: constructed only after this thread opens the clipboard.
        unsafe { CloseClipboard() };
    }
}

struct Payload(HGLOBAL);

impl Payload {
    fn new(data: &[u8]) -> io::Result<Self> {
        // SAFETY: allocate a movable global block and copy exactly its allocated byte length.
        unsafe {
            let handle = GlobalAlloc(GMEM_MOVEABLE, data.len());
            if handle.is_null() {
                return Err(io::Error::last_os_error());
            }
            let payload = Self(handle);
            let dest = GlobalLock(handle);
            if dest.is_null() {
                return Err(io::Error::last_os_error());
            }
            ptr::copy_nonoverlapping(data.as_ptr(), dest.cast(), data.len());
            GlobalUnlock(handle);
            Ok(payload)
        }
    }

    fn publish(mut self, format: u32) -> io::Result<()> {
        // SAFETY: the caller holds the clipboard open and this handle owns initialized format bytes.
        if unsafe { SetClipboardData(format, self.0) }.is_null() {
            return Err(io::Error::last_os_error());
        }
        self.0 = ptr::null_mut();
        Ok(())
    }
}

impl Drop for Payload {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: the handle has not been transferred to the OS.
            unsafe { GlobalFree(self.0) };
        }
    }
}

fn publish(owner: HWND, formats: Vec<(u32, Payload)>) -> io::Result<()> {
    // SAFETY: constant is a null-terminated UTF-16 registered format name.
    let privacy =
        unsafe { RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing")) };
    if privacy == 0 {
        return Err(io::Error::last_os_error());
    }
    let privacy_payload = Payload::new(&0_u32.to_le_bytes())?;
    // SAFETY: owner is the current UI window and capture operations run on its UI thread.
    if owner.is_null() || unsafe { OpenClipboard(owner) } == 0 {
        return Err(io::Error::new(
            io::ErrorKind::WouldBlock,
            "Clipboard is unavailable. Try again.",
        ));
    }
    let _guard = Clipboard;
    // SAFETY: clipboard is open under the guard.
    if unsafe { EmptyClipboard() } == 0 {
        return Err(io::Error::last_os_error());
    }
    privacy_payload.publish(privacy)?;
    let mut failures = Vec::new();
    for (format, data) in formats {
        if let Err(error) = data.publish(format) {
            failures.push(error.to_string());
        }
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "Clipboard did not accept all formats: {}",
            failures.join("; ")
        )))
    }
}

pub fn copy_text(owner: HWND, text: &str) -> io::Result<()> {
    let data: Vec<u8> = text
        .replace('\0', "�")
        .encode_utf16()
        .chain(std::iter::once(0))
        .flat_map(u16::to_le_bytes)
        .collect();
    publish(owner, vec![(13, Payload::new(&data)?)]) // CF_UNICODETEXT
}

pub fn copy_image(owner: HWND, image: &RgbaImage) -> Result<(), Box<dyn std::error::Error>> {
    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new(&mut png).write_image(
        image.as_raw(),
        image.width(),
        image.height(),
        image::ExtendedColorType::Rgba8,
    )?;
    // SAFETY: constant is a null-terminated UTF-16 registered format name.
    let format = unsafe { RegisterClipboardFormatW(w!("PNG")) };
    if format == 0 {
        return Err(io::Error::last_os_error().into());
    }
    let dib = bitmap_v5(image);
    publish(
        owner,
        vec![(format, Payload::new(&png)?), (17, Payload::new(&dib)?)],
    )?; // CF_DIBV5
    Ok(())
}

fn bitmap_v5(image: &RgbaImage) -> Vec<u8> {
    let mut data = vec![0; 124];
    for (offset, value) in [
        (0, 124),
        (4, image.width()),
        (8, (-(image.height() as i32)) as u32),
        (16, 3),
        (20, image.as_raw().len() as u32),
        (40, 0x00ff0000),
        (44, 0x0000ff00),
        (48, 0x000000ff),
        (52, 0xff000000),
        (56, 0x73524742),
        (108, 4),
    ] {
        data[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    data[12..14].copy_from_slice(&1_u16.to_le_bytes());
    data[14..16].copy_from_slice(&32_u16.to_le_bytes());
    data.reserve(image.as_raw().len());
    for pixel in image.pixels() {
        data.extend([pixel[2], pixel[1], pixel[0], pixel[3]]);
    }
    data
}

#[cfg(test)]
mod tests {
    #[test]
    fn bitmap_is_top_down_bgra() {
        let image = image::RgbaImage::from_pixel(1, 2, image::Rgba([1, 2, 3, 4]));
        let data = super::bitmap_v5(&image);
        assert_eq!(i32::from_le_bytes(data[8..12].try_into().unwrap()), -2);
        assert_eq!(&data[124..], &[3, 2, 1, 4, 3, 2, 1, 4]);
    }
}
