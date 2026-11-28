use image::RgbaImage;

#[derive(Clone, Copy)]
pub struct Region {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl Region {
    pub fn crop(self, image: &RgbaImage) -> Option<RgbaImage> {
        if self.width == 0
            || self.height == 0
            || self.x.checked_add(self.width)? > image.width()
            || self.y.checked_add(self.height)? > image.height()
        {
            return None;
        }
        Some(image::imageops::crop_imm(image, self.x, self.y, self.width, self.height).to_image())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn frame(offset: u8) -> RgbaImage {
        RgbaImage::from_fn(10, 80, |_, y| Rgba([offset + y as u8, 0, 0, 255]))
    }

    #[test]
    fn rejects_empty_overflowing_and_out_of_range_regions() {
        for (x, width) in [(0, 0), (u32::MAX, 2), (9, 2)] {
            assert!(
                Region {
                    x,
                    y: 0,
                    width,
                    height: 1
                }
                .crop(&frame(0))
                .is_none()
            );
        }
        assert_eq!(
            Region {
                x: 9,
                y: 79,
                width: 1,
                height: 1
            }
            .crop(&frame(0))
            .unwrap()
            .dimensions(),
            (1, 1)
        );
    }
}
