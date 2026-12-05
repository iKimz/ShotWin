use crate::image_ops::Region;
use ab_glyph::{Font, FontRef, Glyph, GlyphId, PxScale, ScaleFont, point};
use image::{ImageBuffer, Rgba, RgbaImage, imageops};
use imageproc::{drawing::*, rect::Rect};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Inspect,
    Crop,
    Rectangle,
    FilledRectangle,
    Ellipse,
    Arrow,
    DoubleArrow,
    Line,
    Pen,
    Text,
    Highlight,
    Step,
    Redact,
    Blur,
    Pixelate,
    Erase,
    Ruler,
    Color,
}

pub fn arrowhead(tail: (f32, f32), tip: (f32, f32), width: f32) -> Option<[(f32, f32); 2]> {
    let (dx, dy) = (tip.0 - tail.0, tip.1 - tail.1);
    let distance = dx.hypot(dy);
    if distance == 0.0 {
        return None;
    }
    let head = (width * 4.0).max(12.0).min(distance / 2.0);
    let (ux, uy) = (dx / distance, dy / distance);
    Some([-1.0, 1.0].map(|side| {
        (
            tip.0 - ux * head + side * uy * head / 2.0,
            tip.1 - uy * head - side * ux * head / 2.0,
        )
    }))
}

pub const PIXEL_LIMIT: u64 = 32_000_000;
const HISTORY_BYTES: usize = 128 * 1024 * 1024;

pub struct History<T = RgbaImage> {
    undo: Vec<T>,
    redo: Vec<T>,
}

impl<T> Default for History<T> {
    fn default() -> Self {
        Self {
            undo: vec![],
            redo: vec![],
        }
    }
}

impl<T> History<T> {
    pub fn record_with_size(&mut self, image: T, size: impl Fn(&T) -> usize) {
        self.redo.clear();
        self.undo.push(image);
        let mut bytes = 0;
        let keep = self
            .undo
            .iter()
            .rev()
            .take(20)
            .take_while(|img| {
                bytes += size(img);
                bytes <= HISTORY_BYTES
            })
            .count();
        self.undo.drain(..self.undo.len() - keep);
    }

    pub fn undo(&mut self, image: &mut T) -> bool {
        let Some(previous) = self.undo.pop() else {
            return false;
        };
        self.redo.push(std::mem::replace(image, previous));
        true
    }

    pub fn redo(&mut self, image: &mut T) -> bool {
        let Some(next) = self.redo.pop() else {
            return false;
        };
        self.undo.push(std::mem::replace(image, next));
        true
    }
}

pub struct Stroke<'a> {
    pub tool: Tool,
    pub path: &'a [(u32, u32)],
    pub bounds: Region,
    pub color: Rgba<u8>,
    pub text: &'a str,
    pub width: u32,
}

impl Stroke<'_> {
    pub fn apply(&self, image: &RgbaImage) -> Result<RgbaImage, String> {
        let Self {
            tool,
            bounds,
            color,
            text,
            width,
            path,
        } = *self;
        let Some((&start, &end)) = path.first().zip(path.last()) else {
            return Err("Draw on the image to apply the selected tool.".into());
        };
        if tool == Tool::Crop {
            return bounds.crop(image).ok_or_else(|| "Invalid crop.".into());
        }
        let mut output = image.clone();
        let rect = Rect::at(bounds.x as i32, bounds.y as i32).of_size(bounds.width, bounds.height);
        let point = |p: (u32, u32)| (p.0 as f32, p.1 as f32);
        let startf = point(start);
        let endf = point(end);
        let line = |img: &mut RgbaImage, a: (f32, f32), b: (f32, f32)| {
            for offset in 0..width.max(1) {
                let d = offset as f32 - (width.saturating_sub(1) as f32 / 2.0);
                draw_line_segment_mut(img, (a.0 + d, a.1), (b.0 + d, b.1), color);
                draw_line_segment_mut(img, (a.0, a.1 + d), (b.0, b.1 + d), color);
            }
        };
        match tool {
            Tool::Rectangle => {
                for inset in 0..width.min(bounds.width.min(bounds.height).div_ceil(2)) {
                    draw_hollow_rect_mut(
                        &mut output,
                        Rect::at(rect.left() + inset as i32, rect.top() + inset as i32)
                            .of_size(bounds.width - 2 * inset, bounds.height - 2 * inset),
                        color,
                    );
                }
            }
            Tool::FilledRectangle => draw_filled_rect_mut(&mut output, rect, color),
            Tool::Ellipse => {
                let rx = (bounds.width as i32 - 1) / 2;
                let ry = (bounds.height as i32 - 1) / 2;
                for inset in 0..width.min(rx.min(ry).max(0) as u32 + 1) {
                    draw_hollow_ellipse_mut(
                        &mut output,
                        (rect.left() + rx, rect.top() + ry),
                        rx - inset as i32,
                        ry - inset as i32,
                        color,
                    );
                }
            }
            Tool::Pen => {
                for pair in path.windows(2) {
                    line(&mut output, point(pair[0]), point(pair[1]));
                }
            }
            Tool::Arrow | Tool::DoubleArrow | Tool::Line | Tool::Ruler => {
                line(&mut output, startf, endf);
                let dx = endf.0 - startf.0;
                let dy = endf.1 - startf.1;
                let distance = dx.hypot(dy);
                if matches!(tool, Tool::Arrow | Tool::DoubleArrow)
                    && let Some(corners) = arrowhead(startf, endf, width as f32)
                {
                    for corner in corners {
                        line(&mut output, endf, corner);
                    }
                }
                if tool == Tool::DoubleArrow
                    && let Some(corners) = arrowhead(endf, startf, width as f32)
                {
                    for corner in corners {
                        line(&mut output, startf, corner);
                    }
                }
                if tool == Tool::Ruler {
                    label(
                        &mut output,
                        &format!("{distance:.1} px"),
                        start,
                        color,
                        26.0,
                    )?;
                }
            }
            Tool::Text => label(&mut output, text, start, color, 28.0)?,
            Tool::Step => {
                draw_filled_circle_mut(&mut output, (start.0 as i32, start.1 as i32), 17, color);
                label(
                    &mut output,
                    text,
                    (start.0.saturating_sub(7), start.1.saturating_sub(11)),
                    Rgba([255, 255, 255, 255]),
                    23.0,
                )?;
            }
            Tool::Redact => draw_filled_rect_mut(&mut output, rect, Rgba([0, 0, 0, 255])),
            Tool::Erase => {
                let x = bounds.x.saturating_sub(1);
                let y = bounds.y.saturating_sub(1);
                draw_filled_rect_mut(&mut output, rect, *image.get_pixel(x, y));
            }
            Tool::Highlight => {
                for y in bounds.y..bounds.y + bounds.height {
                    for x in bounds.x..bounds.x + bounds.width {
                        let pixel = output.get_pixel_mut(x, y);
                        for channel in 0..3 {
                            pixel[channel] = ((u16::from(pixel[channel]) * 2
                                + u16::from(color[channel]))
                                / 3) as u8;
                        }
                    }
                }
            }
            Tool::Blur | Tool::Pixelate => {
                let patch = bounds.crop(image).ok_or("Invalid effect area.")?;
                let patch = if tool == Tool::Blur {
                    imageops::blur(&patch, 7.0)
                } else {
                    let small = imageops::resize(
                        &patch,
                        (bounds.width / 12).max(1),
                        (bounds.height / 12).max(1),
                        imageops::FilterType::Triangle,
                    );
                    imageops::resize(
                        &small,
                        bounds.width,
                        bounds.height,
                        imageops::FilterType::Nearest,
                    )
                };
                imageops::replace(&mut output, &patch, bounds.x.into(), bounds.y.into());
            }
            Tool::Crop | Tool::Color | Tool::Inspect => {
                return Err("This tool does not draw.".into());
            }
        }
        Ok(output)
    }
}

fn label(
    image: &mut RgbaImage,
    text: &str,
    position: (u32, u32),
    color: Rgba<u8>,
    size: f32,
) -> Result<(), String> {
    if text.trim().is_empty() {
        return Err("Enter text first.".into());
    }
    let thai = text.chars().any(is_thai);
    let data = if thai {
        thai_font()
    } else {
        static SEGOE: std::sync::OnceLock<Result<Vec<u8>, String>> = std::sync::OnceLock::new();
        SEGOE
            .get_or_init(|| windows_font("segoeui.ttf"))
            .as_ref()
            .map(Vec::as_slice)
            .map_err(Clone::clone)
    }?;
    let font = FontRef::try_from_slice(data).map_err(|error| error.to_string())?;
    let face = harfrust::FontRef::new(data).map_err(|error| error.to_string())?;
    let shaper_data = harfrust::ShaperData::new(&face);
    let shaper = shaper_data.shaper(&face).build();
    let px_scale = PxScale::from(size);
    let units_to_pixels = size / font.height_unscaled();
    let baseline = position.1 as f32 + font.as_scaled(px_scale).ascent();
    let mut x = position.0 as f32;
    for run in script_runs(text) {
        let mut buffer = harfrust::UnicodeBuffer::new();
        buffer.push_str(run);
        buffer.guess_segment_properties();
        let glyphs = shaper.shape(buffer, harfrust::ShapeOptions::new());
        for (info, offset) in glyphs.glyph_infos().iter().zip(glyphs.glyph_positions()) {
            let glyph = Glyph {
                id: GlyphId(info.glyph_id as u16),
                scale: px_scale,
                position: point(
                    x + offset.x_offset as f32 * units_to_pixels,
                    baseline - offset.y_offset as f32 * units_to_pixels,
                ),
            };
            x += offset.x_advance as f32 * units_to_pixels;
            if let Some(glyph) = font.outline_glyph(glyph) {
                let bounds = glyph.px_bounds();
                glyph.draw(|dx, dy, coverage| {
                    let px = bounds.min.x as i64 + i64::from(dx);
                    let py = bounds.min.y as i64 + i64::from(dy);
                    if px >= 0
                        && py >= 0
                        && px < i64::from(image.width())
                        && py < i64::from(image.height())
                    {
                        use image::Pixel;
                        let mut ink = color;
                        ink[3] = (f32::from(ink[3]) * coverage).round() as u8;
                        image.get_pixel_mut(px as u32, py as u32).blend(&ink);
                    }
                });
            }
        }
    }

    Ok(())
}

fn is_thai(c: char) -> bool {
    ('\u{0E00}'..='\u{0E7F}').contains(&c)
}

fn script_runs(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = text;
    std::iter::from_fn(move || {
        let thai = is_thai(rest.chars().next()?);
        let end = rest
            .char_indices()
            .find_map(|(i, c)| (is_thai(c) != thai).then_some(i))
            .unwrap_or(rest.len());
        let (run, remaining) = rest.split_at(end);
        rest = remaining;
        Some(run)
    })
}

fn windows_font(name: &str) -> Result<Vec<u8>, String> {
    let root = std::env::var_os("WINDIR").ok_or("Windows font directory is unavailable.")?;
    std::fs::read(std::path::PathBuf::from(root).join("Fonts").join(name))
        .map_err(|error| error.to_string())
}

pub fn thai_font() -> Result<&'static [u8], String> {
    static THAI: std::sync::OnceLock<Result<Vec<u8>, String>> = std::sync::OnceLock::new();
    THAI.get_or_init(|| windows_font("tahoma.ttf").or_else(|_| windows_font("LeelawUI.ttf")))
        .as_ref()
        .map(Vec::as_slice)
        .map_err(Clone::clone)
}

pub fn background(image: &RgbaImage) -> Result<RgbaImage, &'static str> {
    let (width, height) = (image.width() + 96, image.height() + 96);
    if u64::from(width) * u64::from(height) > PIXEL_LIMIT {
        return Err("Image exceeds the editing budget.");
    }
    let mut output = ImageBuffer::from_fn(width, height, |_x, y| {
        let v = (y * 70 / height) as u8;
        Rgba([25 + v, 55 + v, 108 + v, 255])
    });
    imageops::overlay(&mut output, image, 48, 48);
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thai_annotation_renders_marks_and_survives_png_export() {
        let font = FontRef::try_from_slice(thai_font().unwrap()).unwrap();
        let text = "Shotwin สวัสดีค่ะ น้ำ";
        assert!(text.chars().all(|c| font.glyph_id(c).0 != 0));
        let mut marked = RgbaImage::new(440, 80);
        let mut unmarked = marked.clone();
        label(&mut marked, text, (6, 6), Rgba([0, 0, 0, 255]), 40.0).unwrap();
        label(
            &mut unmarked,
            "Shotwin สวสดคะ นำ",
            (6, 6),
            Rgba([0, 0, 0, 255]),
            40.0,
        )
        .unwrap();
        assert!(marked.pixels().any(|pixel| pixel[3] != 0));
        assert_ne!(marked, unmarked);

        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("thai.png");
        crate::output::save(&marked, &path, image::ImageFormat::Png).unwrap();
        assert_eq!(image::open(&path).unwrap().into_rgba8(), marked);
    }
    #[test]
    fn filled_rectangle_covers_interior_and_keeps_outside() {
        let image = RgbaImage::new(12, 12);
        let ink = Rgba([8, 40, 70, 255]);
        let result = Stroke {
            tool: Tool::FilledRectangle,
            path: &[(2, 3), (7, 8)],
            bounds: Region {
                x: 2,
                y: 3,
                width: 6,
                height: 6,
            },
            color: ink,
            text: "",
            width: 1,
        }
        .apply(&image)
        .unwrap();
        assert_eq!(*result.get_pixel(4, 5), ink);
        assert_eq!(*result.get_pixel(8, 8), Rgba([0; 4]));
    }

    #[test]
    fn double_arrow_draws_both_heads() {
        let image = RgbaImage::new(50, 25);
        let ink = Rgba([8, 40, 70, 255]);
        let render = |tool| {
            Stroke {
                tool,
                path: &[(5, 12), (44, 12)],
                bounds: Region {
                    x: 5,
                    y: 12,
                    width: 40,
                    height: 1,
                },
                color: ink,
                text: "",
                width: 1,
            }
            .apply(&image)
            .unwrap()
        };
        let double = render(Tool::DoubleArrow);
        assert_eq!(*double.get_pixel(32, 6), ink);
        assert_eq!(*double.get_pixel(17, 6), ink);
        assert_eq!(*render(Tool::Arrow).get_pixel(17, 6), Rgba([0; 4]));
    }

    #[test]
    fn solid_redaction_flattens_and_undo_restores_original() {
        let original = RgbaImage::from_pixel(4, 4, Rgba([11, 22, 33, 90]));
        let stroke = Stroke {
            tool: Tool::Redact,
            path: &[(1, 1), (2, 2)],
            bounds: Region {
                x: 1,
                y: 1,
                width: 2,
                height: 2,
            },
            color: Rgba([255, 255, 255, 255]),
            text: "",
            width: 1,
        };
        let mut edited = stroke.apply(&original).unwrap();
        assert_eq!(*edited.get_pixel(1, 1), Rgba([0, 0, 0, 255]));
        assert_eq!(edited.get_pixel(0, 0), original.get_pixel(0, 0));
        let mut history = History::default();
        history.record_with_size(original.clone(), |i| i.as_raw().len());
        assert!(history.undo(&mut edited));
        assert_eq!(edited, original);
        assert!(history.redo(&mut edited));
        assert_eq!(*edited.get_pixel(1, 1), Rgba([0, 0, 0, 255]));
    }
}
