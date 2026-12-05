use crate::{
    editor::{Stroke, Tool},
    image_ops::Region,
};
use image::{Rgba, RgbaImage};
use std::sync::Arc;

#[derive(Clone, Default)]
pub struct Layers {
    pub base: Option<Arc<RgbaImage>>,
    pub marks: Vec<Mark>,
}

pub fn editable(tool: Tool) -> bool {
    matches!(
        tool,
        Tool::Rectangle
            | Tool::FilledRectangle
            | Tool::Ellipse
            | Tool::Arrow
            | Tool::DoubleArrow
            | Tool::Line
            | Tool::Pen
            | Tool::Text
            | Tool::Highlight
            | Tool::Step
    )
}

#[derive(Clone)]
pub struct Mark {
    pub tool: Tool,
    pub path: Vec<(u32, u32)>,
    pub color: Rgba<u8>,
    pub text: String,
    pub width: u32,
}

impl From<Stroke<'_>> for Mark {
    fn from(stroke: Stroke<'_>) -> Self {
        Self {
            tool: stroke.tool,
            path: stroke.path.to_vec(),
            color: stroke.color,
            text: stroke.text.into(),
            width: stroke.width,
        }
    }
}

impl Mark {
    pub fn stroke(&self) -> Stroke<'_> {
        let a = self.path[0];
        let b = *self.path.last().expect("annotation endpoint");
        Stroke {
            tool: self.tool,
            path: &self.path,
            color: self.color,
            text: &self.text,
            width: self.width,
            bounds: Region {
                x: a.0.min(b.0),
                y: a.1.min(b.1),
                width: a.0.abs_diff(b.0) + 1,
                height: a.1.abs_diff(b.1) + 1,
            },
        }
    }

    pub fn hit_bounds(&self) -> Region {
        let mut b = self.stroke().bounds;
        if self.tool == Tool::Text {
            b.width = self.text.chars().count().min(4096) as u32 * self.width.max(2) * 4;
            b.height = self.width.max(2) * 8;
        }
        if self.tool == Tool::Pen {
            let (mut left, mut right, mut top, mut bottom) = (b.x, b.x, b.y, b.y);
            for &(x, y) in &self.path {
                left = left.min(x);
                right = right.max(x);
                top = top.min(y);
                bottom = bottom.max(y);
            }
            b = Region {
                x: left,
                y: top,
                width: right - left + 1,
                height: bottom - top + 1,
            };
        }
        b
    }
}

impl Layers {
    pub fn hit(&self, x: u32, y: u32) -> Option<usize> {
        self.marks.iter().rposition(|mark| {
            let b = mark.hit_bounds();
            let margin = mark.width.max(6);
            x >= b.x.saturating_sub(margin)
                && x < b.x + b.width + margin
                && y >= b.y.saturating_sub(margin)
                && y < b.y + b.height + margin
        })
    }

    pub fn render(&self) -> Result<RgbaImage, String> {
        let mut image = self
            .base
            .as_deref()
            .ok_or("Missing annotation base")?
            .clone();
        for mark in &self.marks {
            image = mark.stroke().apply(&image)?;
        }
        Ok(image)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moving_annotation_rebuilds_from_clean_pixels() {
        let base = Arc::new(RgbaImage::new(12, 12));
        let mut layers = Layers {
            base: Some(base),
            marks: vec![Mark {
                tool: Tool::FilledRectangle,
                path: vec![(1, 1), (3, 3)],
                color: Rgba([255, 0, 0, 255]),
                text: String::new(),
                width: 1,
            }],
        };
        assert_eq!(layers.render().unwrap().get_pixel(2, 2).0, [255, 0, 0, 255]);
        layers.marks[0].path = vec![(7, 7), (9, 9)];
        let rendered = layers.render().unwrap();
        assert_eq!(rendered.get_pixel(2, 2).0, [0; 4]);
        assert_eq!(rendered.get_pixel(8, 8).0, [255, 0, 0, 255]);
    }
}
