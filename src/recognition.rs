use crate::image_ops::Region;
use image::{DynamicImage, GrayImage, RgbaImage};
use windows::{
    Globalization::Language,
    Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap},
    Media::Ocr::OcrEngine,
    Security::Cryptography::CryptographicBuffer,
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
    core::HSTRING,
};

pub struct Recognition {
    pub text: String,
    pub boxes: Vec<Region>,
}

pub fn ocr(image: &RgbaImage, language: &str) -> Result<Recognition, String> {
    // SAFETY: this worker thread balances successful WinRT initialization with RoUninitialize.
    unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.map_err(|err| err.to_string())?;
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe { RoUninitialize() }
        }
    }
    let _apartment = Apartment;
    recognize(image, language).map_err(|error| format!("Windows OCR unavailable: {error}. Use the MSIX build and install the desired OCR language in Windows Settings."))
}

fn recognize(image: &RgbaImage, language: &str) -> windows::core::Result<Recognition> {
    let engine = if language.is_empty() {
        OcrEngine::TryCreateFromUserProfileLanguages()?
    } else {
        let language = Language::CreateLanguage(&HSTRING::from(language))?;
        OcrEngine::TryCreateFromLanguage(&language)?
    };
    let max = OcrEngine::MaxImageDimension()?;
    let mut result = Recognition {
        text: String::new(),
        boxes: Vec::new(),
    };
    let step = max.saturating_sub(32).max(1) as usize;
    for y in (0..image.height()).step_by(step) {
        for x in (0..image.width()).step_by(step) {
            let width = (image.width() - x).min(max);
            let height = (image.height() - y).min(max);
            let pixels = image::imageops::crop_imm(image, x, y, width, height).to_image();
            let bytes = DynamicImage::ImageRgba8(pixels).into_luma8();
            let buffer = CryptographicBuffer::CreateFromByteArray(bytes.as_raw())?;
            let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
                &buffer,
                BitmapPixelFormat::Gray8,
                width as i32,
                height as i32,
            )?;
            let recognized = engine.RecognizeAsync(&bitmap)?.join()?;
            for line in recognized.Lines()? {
                let mut words = Vec::new();
                for word in line.Words()? {
                    let r = word.BoundingRect()?;
                    let left = r.X.floor().max(0.0) as u32 + x;
                    let top = r.Y.floor().max(0.0) as u32 + y;
                    let right = ((r.X + r.Width).ceil().max(0.0) as u32 + x).min(image.width());
                    let bottom = ((r.Y + r.Height).ceil().max(0.0) as u32 + y).min(image.height());
                    if left >= right || top >= bottom {
                        continue;
                    }
                    let duplicate = result.boxes.iter().any(|p| {
                        p.x.abs_diff(left) <= 4
                            && p.y.abs_diff(top) <= 4
                            && p.width.abs_diff(right - left) <= 4
                            && p.height.abs_diff(bottom - top) <= 4
                    });
                    if duplicate {
                        continue;
                    }
                    result.boxes.push(Region {
                        x: left,
                        y: top,
                        width: right - left,
                        height: bottom - top,
                    });
                    words.push(word.Text()?.to_string_lossy());
                }
                if !words.is_empty() {
                    result.text.push_str(&words.join(" "));
                    result.text.push('\n');
                }
            }
        }
    }
    Ok(result)
}

pub fn qr(image: &RgbaImage) -> Result<Recognition, String> {
    let grayscale: GrayImage = image::imageops::grayscale(image);
    let mut prepared = rqrr::PreparedImage::prepare(grayscale);
    let mut decoded = Vec::new();
    for grid in prepared.detect_grids() {
        if let Ok((_, text)) = grid.decode()
            && !decoded.contains(&text)
        {
            decoded.push(text);
        }
    }
    if decoded.is_empty() {
        return Err("No readable QR code was found.".into());
    }
    Ok(Recognition {
        text: decoded.join("\n"),
        boxes: Vec::new(),
    })
}
