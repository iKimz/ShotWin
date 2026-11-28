use crate::editor::{self, Stroke, Tool};
use eframe::egui::{
    self, Align2, Color32, FontId, Pos2, Rect, Response, Shape, StrokeKind, Ui, Vec2, pos2, vec2,
};

#[derive(Clone, Copy)]
pub enum Icon {
    Tool(Tool),
    Capture,
    Back,
    Copy,
    Save,
    SaveAs,
    Pin,
    Undo,
    Redo,
    Image,
}

pub fn button(ui: &mut Ui, icon: Icon, label: &str, selected: bool) -> Response {
    let response = ui.add(
        egui::Button::new("")
            .min_size(vec2(32.0, 32.0))
            .selected(selected),
    );
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), selected, label)
    });
    let color = ui.style().interact(&response).text_color();
    draw_icon(
        ui.painter(),
        Rect::from_center_size(response.rect.center(), Vec2::splat(20.0)),
        icon,
        color,
    );
    response.on_hover_text(label)
}

fn draw_icon(p: &egui::Painter, rect: Rect, icon: Icon, ink: Color32) {
    let at = |x: f32, y: f32| rect.min + vec2(x, y);
    let s = egui::Stroke::new(1.45, ink);
    let line = |points: &[(f32, f32)]| {
        p.add(Shape::line(
            points.iter().map(|&(x, y)| at(x, y)).collect(),
            s,
        ));
    };
    let box_at = |x, y, w, h| Rect::from_min_size(at(x, y), vec2(w, h));
    let outline = |x, y, w, h| p.rect_stroke(box_at(x, y, w, h), 1.5, s, StrokeKind::Inside);
    let cross = || {
        line(&[(8., 10.), (12., 10.)]);
        line(&[(10., 8.), (10., 12.)]);
    };
    match icon {
        Icon::Capture | Icon::Tool(Tool::Crop) => {
            for &(x, y, sx, sy) in &[
                (3., 3., 1., 1.),
                (17., 3., -1., 1.),
                (3., 17., 1., -1.),
                (17., 17., -1., -1.),
            ] {
                line(&[(x, y + 4. * sy), (x, y), (x + 4. * sx, y)]);
            }
            if matches!(icon, Icon::Capture) {
                cross();
            }
        }
        Icon::Back => line(&[(9., 4.), (3., 10.), (9., 16.), (3., 10.), (17., 10.)]),
        Icon::Copy => {
            line(&[(7., 15.), (3., 15.), (3., 3.), (13., 3.), (13., 6.)]);
            outline(7., 6., 10., 11.);
        }
        Icon::Save | Icon::SaveAs => {
            line(&[
                (3., 17.),
                (3., 3.),
                (14., 3.),
                (17., 6.),
                (17., 17.),
                (3., 17.),
            ]);
            line(&[(7., 3.), (7., 7.), (13., 7.), (13., 3.)]);
            if matches!(icon, Icon::SaveAs) {
                line(&[(8., 13.), (13., 13.)]);
                line(&[(10.5, 10.5), (10.5, 15.5)]);
            } else {
                outline(6., 11., 8., 6.);
            }
        }
        Icon::Pin => {
            line(&[
                (8., 3.),
                (16., 7.),
                (13., 8.),
                (12., 12.),
                (14., 15.),
                (5., 11.),
                (8., 9.),
                (9., 5.),
                (8., 3.),
            ]);
            line(&[(9., 13.), (6., 18.)]);
        }
        Icon::Undo | Icon::Redo => {
            let mirror = |x| {
                if matches!(icon, Icon::Redo) {
                    20. - x
                } else {
                    x
                }
            };
            line(&[
                (mirror(3.), 8.),
                (mirror(11.), 8.),
                (mirror(15.), 9.),
                (mirror(17.), 12.),
                (mirror(16.), 15.),
                (mirror(12.), 16.),
            ]);
            line(&[(mirror(7.), 4.), (mirror(3.), 8.), (mirror(7.), 12.)]);
        }
        Icon::Image => {
            outline(2., 3., 16., 14.);
            p.circle_filled(at(7., 7.), 1.3, ink);
            line(&[(3., 15.), (8., 11.), (11., 13.), (15., 8.), (17., 10.)]);
        }
        Icon::Tool(tool) => match tool {
            Tool::Inspect => line(&[(5., 3.), (15., 10.), (10., 11.), (8., 16.), (5., 3.)]),
            Tool::Arrow | Tool::DoubleArrow | Tool::Line => {
                line(&[(4., 15.), (16., 5.)]);
                if tool != Tool::Line {
                    line(&[(10., 5.), (16., 5.), (16., 11.)]);
                }
                if tool == Tool::DoubleArrow {
                    line(&[(4., 9.), (4., 15.), (10., 15.)]);
                }
            }
            Tool::Rectangle => {
                outline(3., 4., 14., 12.);
            }
            Tool::FilledRectangle => {
                p.rect_filled(box_at(3., 4., 14., 12.), 1.5, ink);
            }
            Tool::Ellipse => {
                p.add(Shape::ellipse_stroke(at(10., 10.), vec2(7.5, 6.), s));
            }
            Tool::Pen | Tool::Highlight => {
                line(&[
                    (4., 12.),
                    (13., 3.),
                    (17., 7.),
                    (8., 16.),
                    (3., 17.),
                    (4., 12.),
                ]);
                line(&[(11., 5.), (15., 9.)]);
                if tool == Tool::Highlight {
                    line(&[(3., 19.), (17., 19.)]);
                }
            }
            Tool::Text => {
                line(&[(4., 6.), (4., 4.), (16., 4.), (16., 6.)]);
                line(&[(10., 4.), (10., 16.)]);
                line(&[(7., 16.), (13., 16.)]);
            }
            Tool::Step => {
                p.circle_stroke(at(10., 10.), 7.5, s);
                line(&[(8., 8.), (10., 6.), (10., 14.)]);
                line(&[(8., 14.), (12., 14.)]);
            }
            Tool::Redact => {
                outline(2., 4., 16., 12.);
                p.rect_filled(box_at(5., 8., 10., 4.), 0., ink);
            }
            Tool::Blur => {
                for &(x, y, radius) in &[
                    (6., 6., 1.),
                    (10., 5., 0.8),
                    (14., 6., 1.),
                    (5., 11., 0.8),
                    (10., 10., 2.),
                    (15., 11., 0.8),
                    (7., 15., 0.8),
                    (13., 15., 0.8),
                ] {
                    p.circle_filled(at(x, y), radius, ink);
                }
            }
            Tool::Pixelate => {
                for y in 0..3 {
                    for x in 0..3 {
                        let tile = box_at(3. + 5. * x as f32, 3. + 5. * y as f32, 3.5, 3.5);
                        if (x + y) % 2 == 0 {
                            p.rect_filled(tile, 0., ink);
                        } else {
                            p.rect_stroke(tile, 0., s, StrokeKind::Inside);
                        }
                    }
                }
            }
            Tool::Erase => {
                line(&[
                    (3., 12.),
                    (11., 4.),
                    (17., 10.),
                    (11., 16.),
                    (7., 16.),
                    (3., 12.),
                ]);
                line(&[(7., 8.), (13., 14.)]);
                line(&[(11., 16.), (18., 16.)]);
            }
            Tool::Ruler => {
                outline(2., 6., 16., 8.);
                for x in [5., 8., 11., 14.] {
                    line(&[(x, 6.), (x, if x == 8. { 11. } else { 9. })]);
                }
            }
            Tool::Color => {
                line(&[
                    (4., 13.),
                    (12., 5.),
                    (15., 8.),
                    (7., 16.),
                    (3., 17.),
                    (4., 13.),
                ]);
                line(&[(10., 4.), (16., 10.)]);
                line(&[(12., 4.), (15., 2.), (18., 5.), (16., 8.)]);
            }
            Tool::Crop => unreachable!("handled with capture icon"),
        },
    }
}

pub fn preview(p: &egui::Painter, rect: Rect, pixel_size: Vec2, stroke: &Stroke<'_>) {
    let Some((&first, &last)) = stroke.path.first().zip(stroke.path.last()) else {
        return;
    };
    let scale = rect.size() / pixel_size;
    let to_pos = |(x, y)| rect.min + vec2(x, y) * scale;
    let point = |(x, y): (u32, u32)| (x as f32, y as f32);
    let a = to_pos(point(first));
    let b = to_pos(point(last));
    let bounds = Rect::from_two_pos(a, b).expand2(scale / 2.0);
    let ink = Color32::from_rgba_unmultiplied(
        stroke.color[0],
        stroke.color[1],
        stroke.color[2],
        stroke.color[3],
    );
    let pen = egui::Stroke::new((stroke.width as f32 * scale.x).max(1.0), ink);
    let p = p.with_clip_rect(p.clip_rect().intersect(rect));
    match stroke.tool {
        Tool::Line | Tool::Arrow | Tool::DoubleArrow | Tool::Ruler => {
            p.line_segment([a, b], pen);
            if matches!(stroke.tool, Tool::Arrow | Tool::DoubleArrow) {
                let heads = [(first, last), (last, first)].into_iter();
                for (tail, tip) in heads.take(if stroke.tool == Tool::DoubleArrow {
                    2
                } else {
                    1
                }) {
                    if let Some(corners) =
                        editor::arrowhead(point(tail), point(tip), stroke.width as f32)
                    {
                        for corner in corners {
                            p.line_segment([to_pos(point(tip)), to_pos(corner)], pen);
                        }
                    }
                }
            }
            if stroke.tool == Tool::Ruler {
                let distance =
                    (first.0.abs_diff(last.0) as f32).hypot(first.1.abs_diff(last.1) as f32);
                badge(&p, a, &format!("{distance:.1} px"));
            }
        }
        Tool::Pen => {
            for pair in stroke.path.windows(2) {
                p.line_segment([to_pos(point(pair[0])), to_pos(point(pair[1]))], pen);
            }
        }
        Tool::Rectangle => {
            p.rect_stroke(bounds, 0., pen, StrokeKind::Inside);
        }
        Tool::FilledRectangle => {
            p.rect_filled(bounds, 0., ink);
        }
        Tool::Ellipse => {
            p.add(Shape::ellipse_stroke(
                bounds.center(),
                bounds.size() / 2.0,
                pen,
            ));
        }
        Tool::Highlight => {
            p.rect_filled(bounds, 0., ink.gamma_multiply(0.33));
        }
        Tool::Redact => {
            p.rect_filled(bounds, 0., Color32::BLACK);
        }
        Tool::Text => {
            p.text(
                a,
                Align2::LEFT_TOP,
                stroke.text,
                FontId::proportional((28.0 * scale.x).max(6.0)),
                ink,
            );
        }
        Tool::Step => {
            p.circle_filled(a, (17.0 * scale.x).max(3.0), ink);
            p.text(
                a,
                Align2::CENTER_CENTER,
                stroke.text,
                FontId::proportional((23.0 * scale.x).max(6.0)),
                Color32::WHITE,
            );
        }
        Tool::Blur | Tool::Pixelate | Tool::Crop | Tool::Erase => {
            let border = [
                bounds.left_top(),
                bounds.right_top(),
                bounds.right_bottom(),
                bounds.left_bottom(),
                bounds.left_top(),
            ];
            p.add(Shape::line(
                border.to_vec(),
                egui::Stroke::new(3.0, Color32::from_black_alpha(180)),
            ));
            p.extend(Shape::dashed_line(
                &border,
                egui::Stroke::new(1.5, Color32::WHITE),
                5.0,
                4.0,
            ));
            let name = match stroke.tool {
                Tool::Blur => "Blur",
                Tool::Pixelate => "Pixelate",
                Tool::Crop => "Crop",
                _ => "Erase",
            };
            badge(&p, bounds.min, name);
        }
        Tool::Inspect | Tool::Color => {}
    }
}

fn badge(p: &egui::Painter, at: Pos2, label: &str) {
    let galley = p.layout_no_wrap(label.into(), FontId::proportional(12.0), Color32::WHITE);
    let at = pos2(at.x + 4.0, at.y + 4.0);
    p.rect_filled(
        Rect::from_min_size(at, galley.size() + vec2(12.0, 6.0)),
        4.0,
        Color32::from_black_alpha(225),
    );
    p.galley(at + vec2(6.0, 3.0), galley, Color32::WHITE);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image_ops::Region;
    use image::Rgba;

    #[test]
    fn line_and_area_effect_use_different_drag_previews() {
        let render = |tool| {
            let ctx = egui::Context::default();
            let rect = Rect::from_min_size(Pos2::ZERO, vec2(160.0, 120.0));
            let input = egui::RawInput {
                screen_rect: Some(rect),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                let stroke = Stroke {
                    tool,
                    path: &[(10, 10), (140, 100)],
                    bounds: Region {
                        x: 10,
                        y: 10,
                        width: 131,
                        height: 91,
                    },
                    color: Rgba([47, 123, 255, 255]),
                    text: "",
                    width: 4,
                };
                preview(ui.painter(), rect, rect.size(), &stroke);
            });
            output.textures_delta.clear();
            output.shapes
        };
        let lines = |shapes: &[egui::epaint::ClippedShape]| {
            shapes
                .iter()
                .filter(|shape| matches!(shape.shape, Shape::LineSegment { .. }))
                .count()
        };
        assert_eq!(lines(&render(Tool::Line)), 1);
        assert!(lines(&render(Tool::Blur)) > 4);
        assert!(lines(&render(Tool::Pixelate)) > 4);
    }
}
