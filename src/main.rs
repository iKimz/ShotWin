#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod annotations;
mod capture;
mod editor;
mod editor_ui;
use editor_ui::Icon;
mod image_ops;
mod output;
mod overlay;
mod recognition;
mod settings;

use capture::{CaptureResult, Display};
use editor::{History, Stroke, Tool};
use eframe::egui::{self, ColorImage, TextureHandle, ViewportCommand};
use global_hotkey::{
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
    hotkey::{Code, HotKey, Modifiers},
};
use image::{ImageFormat, Rgba, RgbaImage};
use image_ops::Region;
use recognition::Recognition;
use std::{path::PathBuf, sync::mpsc, time::Duration};
use tray_icon::{
    Icon as TrayImage, TrayIcon, TrayIconBuilder,
    menu::{Menu, MenuEvent, MenuItem},
};
use windows_sys::Win32::Foundation::HWND;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Screen,
    Region,
    Window,
    Repeat,
}

const ACTIONS: [(Mode, &str); 4] = [
    (Mode::Screen, "Screen"),
    (Mode::Region, "Region"),
    (Mode::Window, "Window"),
    (Mode::Repeat, "Repeat region"),
];

const KEYS: [(Code, &str); 22] = [
    (Code::Digit0, "0"),
    (Code::Digit1, "1"),
    (Code::Digit2, "2"),
    (Code::Digit3, "3"),
    (Code::Digit4, "4"),
    (Code::Digit5, "5"),
    (Code::Digit6, "6"),
    (Code::Digit7, "7"),
    (Code::Digit8, "8"),
    (Code::Digit9, "9"),
    (Code::F1, "F1"),
    (Code::F2, "F2"),
    (Code::F3, "F3"),
    (Code::F4, "F4"),
    (Code::F5, "F5"),
    (Code::F6, "F6"),
    (Code::F7, "F7"),
    (Code::F8, "F8"),
    (Code::F9, "F9"),
    (Code::F10, "F10"),
    (Code::F11, "F11"),
    (Code::F12, "F12"),
];

fn hotkey(key: usize) -> HotKey {
    HotKey::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), KEYS[key].0)
}
enum Event {
    Hotkey(u32),
    Tray(String),
    Capture(CaptureResult<Option<(RgbaImage, Option<capture::DesktopRect>)>>),
    Recognition(u64, CaptureResult<Recognition>),
    Output(CaptureResult<String>),
}

struct Pin {
    id: egui::ViewportId,
    texture: TextureHandle,
}

struct Shotwin {
    hotkeys: Option<GlobalHotKeyManager>,
    settings: settings::Settings,
    settings_writable: bool,
    _tray: Option<TrayIcon>,
    receiver: mpsc::Receiver<Event>,
    sender: mpsc::Sender<Event>,
    bindings: [Option<usize>; 4],
    last_region: Option<capture::DesktopRect>,
    recent: std::collections::VecDeque<RgbaImage>,
    layers: annotations::Layers,
    selected: Option<usize>,
    draft: Option<annotations::Mark>,
    resize: Option<(u32, u32)>,
    shortcuts_open: bool,
    editor_open: bool,
    quitting: bool,
    image: Option<RgbaImage>,
    texture: Option<TextureHandle>,
    history: History<(RgbaImage, annotations::Layers)>,
    revision: u64,
    tool: Tool,
    color: egui::Color32,
    width: u32,
    sampled: Option<[u8; 4]>,
    path: Vec<(u32, u32)>,
    text: String,
    step: u32,
    zoom: f32,
    language: String,
    recognition: Option<Recognition>,
    recognizing: bool,
    exporting: bool,
    capturing: bool,
    pins: Vec<Pin>,
    pin_counter: u64,
    status: String,
}

impl Shotwin {
    fn new(sender: mpsc::Sender<Event>, receiver: mpsc::Receiver<Event>) -> Self {
        let manager = GlobalHotKeyManager::new().ok();
        let mut bindings = [None; 4];
        let loaded = settings::Settings::load();
        let settings_writable = loaded.is_ok();
        let status = loaded.as_ref().err().map_or_else(
            || "Choose a capture mode. Press Esc to leave a selection.".to_owned(),
            |error| format!("Settings unavailable: {error}"),
        );
        let settings = loaded.unwrap_or_default();
        if let Some(manager) = &manager {
            for (index, &key) in settings.keys().iter().enumerate() {
                if !bindings.contains(&Some(key)) && manager.register(hotkey(key)).is_ok() {
                    bindings[index] = Some(key);
                }
            }
            for index in 0..bindings.len() {
                if bindings[index].is_none() {
                    let preferred_fallback = 18 + index; // F9, F10 and F11
                    bindings[index] = std::iter::once(preferred_fallback)
                        .chain(10..KEYS.len())
                        .filter(|key| {
                            !settings.keys().contains(key) && !bindings.contains(&Some(*key))
                        })
                        .find(|&key| manager.register(hotkey(key)).is_ok());
                }
            }
        }
        let tray = create_tray().ok();
        Self {
            hotkeys: manager,
            settings: settings.clone(),
            settings_writable,
            _tray: tray,
            sender,
            receiver,
            bindings,
            last_region: None,
            recent: Default::default(),
            layers: Default::default(),
            selected: None,
            draft: None,
            resize: None,
            shortcuts_open: false,
            editor_open: false,
            quitting: false,
            image: None,
            texture: None,
            history: History::default(),
            revision: 0,
            tool: Tool::Inspect,
            color: egui::Color32::from_rgb(47, 123, 255),
            width: 4,
            sampled: None,
            path: Vec::new(),
            text: String::new(),
            step: 1,
            zoom: 1.0,
            language: settings.language,
            recognition: None,
            recognizing: false,
            exporting: false,
            capturing: false,
            pins: Vec::new(),
            pin_counter: 0,
            status,
        }
    }

    fn start(&mut self, ctx: &egui::Context, mode: Mode) {
        if self.capturing {
            return;
        }
        let last_region = self.last_region;
        if mode == Mode::Repeat && last_region.is_none() {
            self.status = "Capture a region first.".into();
            return;
        }
        let screen = if mode == Mode::Screen {
            match Display::at_cursor() {
                Ok(display) => Some(display),
                Err(error) => {
                    self.status = error;
                    return;
                }
            }
        } else {
            None
        };
        self.capturing = true;
        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        for pin in &self.pins {
            ctx.send_viewport_cmd_to(pin.id, ViewportCommand::Visible(false));
        }
        let repaint = ctx.clone();
        let sender = self.sender.clone();
        std::thread::spawn(move || {
            let capture = std::panic::catch_unwind(|| {
                std::thread::sleep(Duration::from_millis(160));
                match mode {
                    Mode::Screen => screen
                        .expect("screen target")
                        .capture()
                        .map(|image| Some((image, None))),
                    Mode::Repeat => {
                        let area = last_region.expect("repeat target");
                        capture::desktop(area).map(|image| Some((image, Some(area))))
                    }
                    Mode::Region | Mode::Window => {
                        let Some(selection) = overlay::select(mode == Mode::Window)? else {
                            return Ok(None);
                        };
                        std::thread::sleep(Duration::from_millis(120));
                        match selection {
                            overlay::Selection::Window(target) => {
                                target.capture().map(|image| Some((image, None)))
                            }
                            overlay::Selection::Region(area) => {
                                capture::desktop(area).map(|image| Some((image, Some(area))))
                            }
                        }
                    }
                }
            })
            .unwrap_or_else(|_| Err("Capture worker stopped unexpectedly.".into()));
            let _ = sender.send(Event::Capture(capture));
            repaint.request_repaint();
        });
    }

    fn finish_capture(
        &mut self,
        ctx: &egui::Context,
        result: CaptureResult<Option<(RgbaImage, Option<capture::DesktopRect>)>>,
    ) {
        self.capturing = false;
        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(ViewportCommand::Focus);
        for pin in &self.pins {
            ctx.send_viewport_cmd_to(pin.id, ViewportCommand::Visible(true));
        }
        match result {
            Ok(Some((image, area))) => {
                if area.is_some() {
                    self.last_region = area;
                }
                self.open_image(image);
            }
            Ok(None) => self.status = "Capture cancelled.".into(),
            Err(error) => self.status = format!("Capture failed: {error}"),
        }
    }

    fn open_image(&mut self, image: RgbaImage) {
        if let Some(previous) = self.image.take() {
            self.recent.push_front(previous);
            while self.recent.len() > 8
                || self.recent.iter().map(|i| i.as_raw().len()).sum::<usize>() > 128 * 1024 * 1024
            {
                self.recent.pop_back();
            }
        }
        self.set_capture(image);
    }

    fn image_sources(&mut self, ui: &mut egui::Ui) {
        if ui.button("Open image…").on_hover_text("Ctrl+O").clicked() {
            self.import(false);
        }
        if ui.button("Paste image").on_hover_text("Ctrl+V").clicked() {
            self.import(true);
        }
        let mut restore = None;
        ui.add_enabled_ui(!self.recent.is_empty(), |ui| {
            ui.menu_button("History", |ui| {
                for (index, image) in self.recent.iter().enumerate() {
                    if ui
                        .button(format!(
                            "{} · {} × {} px",
                            index + 1,
                            image.width(),
                            image.height()
                        ))
                        .clicked()
                    {
                        restore = Some(index);
                        ui.close();
                    }
                }
            });
        });
        if let Some(image) = restore.and_then(|index| self.recent.remove(index)) {
            self.open_image(image);
            self.status = "Image restored from history.".into();
        }
    }

    fn import(&mut self, paste: bool) {
        let result = if paste {
            output::paste_image()
        } else {
            let Some(path) = rfd::FileDialog::new()
                .add_filter("Images", &["png", "jpg", "jpeg", "webp"])
                .pick_file()
            else {
                return;
            };
            output::open_image(&path)
        };
        match result {
            Ok(image) => self.open_image(image),
            Err(error) => self.status = format!("Could not open image: {error}"),
        }
    }

    fn set_capture(&mut self, image: RgbaImage) {
        self.editor_open = true;
        self.image = Some(image);
        self.history = History::default();
        self.layers = Default::default();
        self.selected = None;
        self.resize = None;
        self.step = 1;
        self.tool = Tool::Inspect;
        self.zoom = 1.0;
        self.changed();
        self.status = "Capture ready · Ctrl+C copies · Ctrl+S saves to Desktop.".into();
    }

    fn changed(&mut self) {
        self.texture = None;
        self.recognition = None;
        self.sampled = None;
        self.revision += 1;
        self.path.clear();
    }

    fn commit(&mut self, image: RgbaImage) {
        self.commit_layers(image, Default::default());
    }

    fn commit_layers(&mut self, image: RgbaImage, layers: annotations::Layers) {
        if let Some(previous) = self.image.replace(image) {
            self.history.record_with_size(
                (previous, std::mem::replace(&mut self.layers, layers)),
                |(image, layers)| {
                    image.as_raw().len()
                        + layers.base.as_ref().map_or(0, |base| base.as_raw().len())
                },
            );
        }
        self.selected = None;
        self.changed();
    }

    fn save(&mut self, ctx: &egui::Context, destination: Option<(PathBuf, ImageFormat)>) {
        if self.exporting {
            return;
        }
        let Some(image) = self.image.clone() else {
            return;
        };
        let result = destination.map_or_else(
            || desktop_path().map(|dir| (dir.join(filename()), ImageFormat::Png)),
            Ok,
        );
        let (path, format) = match result {
            Ok(value) => value,
            Err(error) => {
                self.status = format!("Save failed: {error}");
                return;
            }
        };
        self.exporting = true;
        let sender = self.sender.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = output::save(&image, &path, format)
                .map(|()| format!("Saved {}", path.display()))
                .map_err(|error| format!("Save failed: {error}"));
            let _ = sender.send(Event::Output(result));
            ctx.request_repaint();
        });
    }

    fn save_as(&mut self, ctx: &egui::Context) {
        let Some(path) = rfd::FileDialog::new()
            .set_file_name(filename())
            .add_filter("PNG image", &["png"])
            .add_filter("JPEG image", &["jpg", "jpeg"])
            .add_filter("WebP image", &["webp"])
            .save_file()
        else {
            return;
        };
        let format = match ImageFormat::from_path(&path) {
            Ok(format @ (ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP)) => format,
            _ => {
                self.status = "Use a .png, .jpg or .webp filename.".into();
                return;
            }
        };
        self.save(ctx, Some((path, format)));
    }

    fn copy(&mut self, hwnd: HWND) {
        if let Some(image) = &self.image {
            self.status = match output::copy_image(hwnd, image) {
                Ok(()) => "Image copied to the clipboard.".into(),
                Err(error) => format!("Copy failed: {error}"),
            };
        }
    }

    fn recognize(&mut self, ctx: &egui::Context, qr: bool) {
        if self.recognizing {
            return;
        }
        let Some(image) = self.image.clone() else {
            return;
        };
        self.recognizing = true;
        let (sender, repaint, revision, locale) = (
            self.sender.clone(),
            ctx.clone(),
            self.revision,
            self.language.clone(),
        );
        std::thread::spawn(move || {
            let result = std::panic::catch_unwind(|| {
                if qr {
                    recognition::qr(&image)
                } else {
                    recognition::ocr(&image, locale.trim())
                }
            })
            .unwrap_or_else(|_| Err("Recognition worker stopped unexpectedly.".into()));
            let _ = sender.send(Event::Recognition(revision, result));
            repaint.request_repaint();
        });
    }

    fn redact_recognition(&mut self) {
        let Some((found, image)) = self.recognition.as_ref().zip(self.image.as_ref()) else {
            return;
        };
        let mut redacted = image.clone();
        for b in &found.boxes {
            let left = b.x.saturating_sub(2);
            let top = b.y.saturating_sub(2);
            let right = (b.x + b.width + 2).min(redacted.width());
            let bottom = (b.y + b.height + 2).min(redacted.height());
            for y in top..bottom {
                for x in left..right {
                    redacted.put_pixel(x, y, Rgba([0, 0, 0, 255]));
                }
            }
        }
        self.commit(redacted);
        self.status = "Detected text boxes covered. Inspect the image before sharing.".into();
    }

    fn pin(&mut self, ctx: &egui::Context) {
        if self.pins.len() >= 8 {
            self.status = "Close a pin before opening another.".into();
            return;
        }
        if let Some(image) = &self.image {
            self.pin_counter += 1;
            self.pins.push(Pin {
                id: egui::ViewportId::from_hash_of(("pin", self.pin_counter)),
                texture: image_texture(ctx, image),
            });
        }
    }

    fn pins(&mut self, ctx: &egui::Context) {
        self.pins.retain(|pin| {
            let mut closed = false;
            ctx.show_viewport_immediate(
                pin.id,
                egui::ViewportBuilder::default()
                    .with_title("Shotwin · Pinned image")
                    .with_inner_size([400., 280.])
                    .with_always_on_top(),
                |ui, _| {
                    closed |= ui.ctx().input(|i| i.viewport().close_requested());
                    egui::Frame::central_panel(ui.style()).show(ui, |ui| {
                        let size = fitted(pin.texture.size_vec2(), ui.available_size(), 1.0);
                        ui.image((pin.texture.id(), size));
                    });
                },
            );
            !closed
        });
    }

    fn rebind(&mut self, index: usize, key: usize) {
        if !self.settings_writable {
            return;
        }
        let previous = self.bindings[index];
        if self.settings.keys()[index] == key && previous == Some(key) {
            return;
        }
        if self
            .bindings
            .iter()
            .enumerate()
            .any(|(i, &bound)| i != index && (bound == Some(key) || self.settings.keys()[i] == key))
        {
            self.status = "Another Shotwin capture mode uses that shortcut.".into();
            return;
        }
        let Some(manager) = &self.hotkeys else {
            self.status = "Windows shortcuts are unavailable.".into();
            return;
        };
        let next = hotkey(key);
        if previous != Some(key)
            && let Err(error) = manager.register(next)
        {
            self.status = format!("Shortcut unavailable: {error}");
            return;
        }
        let mut settings = self.settings.clone();
        if index == 3 {
            settings.repeat = key;
        } else {
            settings.shortcuts[index] = key;
        }
        settings.language = self.language.trim().to_owned();
        if let Err(error) = settings.save() {
            if previous != Some(key) {
                let _ = manager.unregister(next);
            }
            self.status = format!("Could not save settings: {error}");
            return;
        }
        let cleanup = previous
            .filter(|&old| old != key)
            .map_or(Ok(()), |old| manager.unregister(hotkey(old)));
        self.bindings[index] = Some(key);
        self.settings = settings;
        self.status = match cleanup {
            Ok(()) => format!("{} now uses Ctrl+Shift+{}.", ACTIONS[index].1, KEYS[key].1),
            Err(error) => {
                format!("Shortcut saved. Restart Shotwin to release the old shortcut: {error}")
            }
        };
    }

    fn capture_controls(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.horizontal_wrapped(|ui| {
            for (mode, name) in ACTIONS {
                if ui
                    .add_enabled(
                        mode != Mode::Repeat || self.last_region.is_some(),
                        egui::Button::new(name),
                    )
                    .clicked()
                {
                    self.start(ctx, mode);
                    ui.close();
                }
            }
            if ui.button("Shortcuts").clicked() {
                self.shortcuts_open = true;
            }
        });

        if self.shortcuts_open {
            let mut open = true;
            let mut requested = None;
            let shortcuts = self.settings.keys();
            let bindings = self.bindings;
            let writable = self.settings_writable;
            egui::Window::new("Capture shortcuts")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label("Choose a Ctrl+Shift shortcut for each capture mode.");
                    ui.label("If Windows reserves a key, Shotwin uses a fallback when available.");
                    if !writable {
                        ui.colored_label(
                            egui::Color32::YELLOW,
                            "Settings could not be loaded; shortcut changes are disabled.",
                        );
                    }
                    ui.add_enabled_ui(writable, |ui| {
                        for (index, (_, name)) in ACTIONS.into_iter().enumerate() {
                            ui.horizontal(|ui| {
                                ui.label(name);
                                egui::ComboBox::from_id_salt(("shortcut", index))
                                    .selected_text(format!(
                                        "Ctrl+Shift+{}",
                                        KEYS[shortcuts[index]].1
                                    ))
                                    .show_ui(ui, |ui| {
                                        for (key, (_, label)) in KEYS.into_iter().enumerate() {
                                            if ui
                                                .selectable_label(
                                                    key == shortcuts[index],
                                                    format!("Ctrl+Shift+{label}"),
                                                )
                                                .clicked()
                                            {
                                                requested = Some((index, key));
                                            }
                                        }
                                    });
                            });
                            let active = bindings[index];
                            if active != Some(shortcuts[index]) {
                                ui.small(match active {
                                    Some(key) => format!(
                                        "Currently active: Ctrl+Shift+{} (preferred key busy).",
                                        KEYS[key].1
                                    ),
                                    None => "No shortcut is currently active for this mode.".into(),
                                });
                            }
                        }
                    });
                });
            self.shortcuts_open = open;
            if let Some((index, key)) = requested {
                self.rebind(index, key);
            }
        }
    }

    fn close_editor(&mut self) {
        self.editor_open = false;
        self.resize = None;
        self.path.clear();
        self.status = "Ready to capture again.".into();
    }

    fn editor_toolbar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, hwnd: HWND) {
        ui.horizontal_wrapped(|ui| {
            if editor_ui::button(ui, Icon::Back, "Back to Capture", false).clicked() {
                self.close_editor();
                return;
            }
            let capture = editor_ui::button(ui, Icon::Capture, "New capture", false);
            egui::Popup::menu(&capture).show(|ui| self.capture_controls(ui, ctx));
            if editor_ui::button(ui, Icon::Copy, "Copy (Ctrl+C)", false).clicked() {
                self.copy(hwnd);
            }
            if editor_ui::button(ui, Icon::Save, "Save to Desktop (Ctrl+S)", false).clicked() {
                self.save(ctx, None);
            }
            if editor_ui::button(ui, Icon::SaveAs, "Save as…", false).clicked() {
                self.save_as(ctx);
            }
            if editor_ui::button(ui, Icon::Pin, "Pin", false).clicked() {
                self.pin(ctx);
            }
            if editor_ui::button(ui, Icon::Undo, "Undo (Ctrl+Z)", false).clicked() {
                self.undo(false);
            }
            if editor_ui::button(ui, Icon::Redo, "Redo (Ctrl+Y)", false).clicked() {
                self.undo(true);
            }
            let image = editor_ui::button(ui, Icon::Image, "Image options", false);
            egui::Popup::menu(&image).show(|ui| {
                for (label, transform) in [
                    (
                        "Rotate left",
                        image::imageops::rotate270 as fn(&RgbaImage) -> RgbaImage,
                    ),
                    ("Rotate right", image::imageops::rotate90),
                    ("Flip horizontally", image::imageops::flip_horizontal),
                ] {
                    if ui.button(label).clicked() {
                        let edited = transform(self.image.as_ref().expect("active image"));
                        self.commit(edited);
                        self.status = format!("{label} applied.");
                        ui.close();
                    }
                }
                if ui.button("Add gradient background").clicked() {
                    match editor::background(self.image.as_ref().expect("image")) {
                        Ok(image) => self.commit(image),
                        Err(error) => self.status = error.into(),
                    }
                    ui.close();
                }
                if ui.button("Resize image…").clicked() {
                    self.resize = self.image.as_ref().map(RgbaImage::dimensions);
                    ui.close();
                }
                if ui.button("Read text (OCR)").clicked() {
                    self.recognize(ctx, false);
                    ui.close();
                }
                if ui.button("Read QR code").clicked() {
                    self.recognize(ctx, true);
                    ui.close();
                }
                ui.label("OCR language tag (optional)");
                ui.text_edit_singleline(&mut self.language);
            });
        });
    }

    fn tool_palette(&mut self, ui: &mut egui::Ui, hwnd: HWND) {
        const GROUPS: &[(&str, &[(Tool, &str)])] = &[
            (
                "Navigate",
                &[(Tool::Inspect, "Inspect"), (Tool::Crop, "Crop")],
            ),
            (
                "Annotate",
                &[
                    (Tool::Arrow, "Arrow"),
                    (Tool::DoubleArrow, "Double arrow"),
                    (Tool::Line, "Line"),
                    (Tool::Rectangle, "Rectangle"),
                    (Tool::FilledRectangle, "Filled rectangle"),
                    (Tool::Ellipse, "Ellipse"),
                    (Tool::Pen, "Pen"),
                    (Tool::Text, "Text"),
                    (Tool::Step, "Step"),
                    (Tool::Highlight, "Highlight"),
                ],
            ),
            (
                "Conceal",
                &[
                    (Tool::Redact, "Redact"),
                    (Tool::Blur, "Blur"),
                    (Tool::Pixelate, "Pixelate"),
                    (Tool::Erase, "Erase"),
                ],
            ),
            (
                "Measure",
                &[(Tool::Ruler, "Ruler"), (Tool::Color, "Color picker")],
            ),
        ];
        egui::Frame::group(ui.style())
            .inner_margin(5)
            .show(ui, |ui| {
                ui.with_layout(
                    egui::Layout::left_to_right(egui::Align::Min).with_main_wrap(true),
                    |ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(7.0, 4.0);
                        for &(group, tools) in GROUPS {
                            ui.push_id(group, |ui| {
                                egui::Frame::new()
                                    .corner_radius(5)
                                    .inner_margin(3)
                                    .fill(ui.visuals().faint_bg_color)
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 2.0;
                                            for &(tool, label) in tools {
                                                if editor_ui::button(
                                                    ui,
                                                    Icon::Tool(tool),
                                                    label,
                                                    self.tool == tool,
                                                )
                                                .clicked()
                                                {
                                                    self.tool = tool;
                                                    self.path.clear();
                                                }
                                            }
                                        });
                                    });
                            });
                        }
                    },
                );
            });
        ui.horizontal_wrapped(|ui| {
            if matches!(
                self.tool,
                Tool::Arrow
                    | Tool::DoubleArrow
                    | Tool::Line
                    | Tool::Rectangle
                    | Tool::FilledRectangle
                    | Tool::Ellipse
                    | Tool::Pen
                    | Tool::Text
                    | Tool::Step
                    | Tool::Highlight
                    | Tool::Ruler
            ) {
                ui.label("Ink");
                ui.color_edit_button_srgba(&mut self.color);
            }
            if matches!(
                self.tool,
                Tool::Arrow
                    | Tool::DoubleArrow
                    | Tool::Line
                    | Tool::Rectangle
                    | Tool::Ellipse
                    | Tool::Pen
                    | Tool::Ruler
            ) {
                ui.add(egui::Slider::new(&mut self.width, 1..=20).text("Stroke"));
            }
            if self.tool == Tool::Text {
                ui.add(
                    egui::TextEdit::singleline(&mut self.text)
                        .hint_text("Text to place")
                        .char_limit(200),
                );
            }
            if let Some([r, g, b, _]) = self.sampled {
                let hex = format!("#{r:02X}{g:02X}{b:02X}");
                if ui
                    .button(&hex)
                    .on_hover_text("Copy sampled color")
                    .clicked()
                {
                    self.status = match output::copy_text(hwnd, &hex) {
                        Ok(()) => format!("Copied {hex}."),
                        Err(error) => format!("Copy failed: {error}"),
                    };
                }
            }
            ui.add(
                egui::Slider::new(&mut self.zoom, 1.0..=8.0)
                    .suffix("×")
                    .text("Fit scale"),
            );
            if ui.button("Fit").clicked() {
                self.zoom = 1.0;
            }
        });
    }

    fn annotation_controls(&mut self, ui: &mut egui::Ui) {
        let (Some(index), Some(draft), Some(image)) = (self.selected, &mut self.draft, &self.image)
        else {
            return;
        };
        if self.tool != Tool::Inspect || !self.editor_open {
            return;
        }
        let original = &self.layers.marks[index];
        let bounds = if original.tool == Tool::Pen {
            original.hit_bounds()
        } else {
            original.stroke().bounds
        };
        let mut target = if original.tool == Tool::Pen {
            draft.hit_bounds()
        } else {
            draft.stroke().bounds
        };
        let (width, height) = image.dimensions();
        let mut apply = false;
        let mut delete = false;
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("{:?}", draft.tool));
            ui.label("X");
            ui.add(egui::DragValue::new(&mut target.x).range(0..=width - 1));
            ui.label("Y");
            ui.add(egui::DragValue::new(&mut target.y).range(0..=height - 1));
            if !matches!(draft.tool, Tool::Text | Tool::Step) {
                ui.label("W × H");
                ui.add(egui::DragValue::new(&mut target.width).range(1..=width - target.x));
                ui.add(egui::DragValue::new(&mut target.height).range(1..=height - target.y));
            }
            let mut color = egui::Color32::from_rgba_unmultiplied(
                draft.color[0],
                draft.color[1],
                draft.color[2],
                draft.color[3],
            );
            if ui.color_edit_button_srgba(&mut color).changed() {
                draft.color = Rgba(color.to_srgba_unmultiplied());
            }
            if matches!(draft.tool, Tool::Text | Tool::Step) {
                ui.text_edit_singleline(&mut draft.text);
            }
            apply = ui.button("Apply").clicked();
            delete = ui.button("Delete annotation").clicked();
        });
        target.width = target.width.min(width - target.x);
        target.height = target.height.min(height - target.y);
        draft.path = original
            .path
            .iter()
            .map(|&(x, y)| {
                let scale = |value: u32, start: u32, from: u32, to: u32| {
                    (u64::from(value.saturating_sub(start)) * u64::from(to - 1)
                        / u64::from(from.saturating_sub(1).max(1))) as u32
                };
                (
                    target.x + scale(x, bounds.x, bounds.width, target.width),
                    target.y + scale(y, bounds.y, bounds.height, target.height),
                )
            })
            .collect();
        if apply || delete {
            let mut layers = self.layers.clone();
            if delete {
                layers.marks.remove(index);
            } else {
                layers.marks[index] = draft.clone();
            }
            match layers.render() {
                Ok(image) => {
                    self.commit_layers(image, layers);
                    self.status = if delete {
                        "Annotation deleted."
                    } else {
                        "Annotation updated."
                    }
                    .into();
                }
                Err(error) => self.status = error,
            }
        }
    }

    fn resize_dialog(&mut self, ctx: &egui::Context) {
        let (Some((mut width, mut height)), Some(image)) = (self.resize, &self.image) else {
            return;
        };
        let mut open = true;
        let mut apply = false;
        let mut export = false;
        let mut estimate = false;
        egui::Window::new("Resize image")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(format!(
                    "Current size: {} × {} px",
                    image.width(),
                    image.height()
                ));
                ui.horizontal(|ui| {
                    ui.label("Width");
                    ui.add(
                        egui::DragValue::new(&mut width)
                            .range(1..=32_000)
                            .suffix(" px"),
                    );
                    ui.label("Height");
                    ui.add(
                        egui::DragValue::new(&mut height)
                            .range(1..=32_000)
                            .suffix(" px"),
                    );
                });
                ui.weak("Resizing flattens annotations. Undo restores the editable version.");
                ui.horizontal(|ui| {
                    apply = ui.button("Apply").clicked();
                    export = ui.button("Apply and Save As…").clicked();
                    estimate = ui.button("Estimate PNG size").clicked();
                });
            });
        self.resize = open.then_some((width, height));
        if estimate {
            self.status = match output::resize_image(image, width, height).and_then(|image| {
                let mut bytes = std::io::Cursor::new(Vec::new());
                image
                    .write_to(&mut bytes, ImageFormat::Png)
                    .map_err(|error| error.to_string())?;
                Ok(bytes.position())
            }) {
                Ok(bytes) => format!(
                    "PNG at {width} × {height} px: {:.1} KiB.",
                    bytes as f64 / 1024.
                ),
                Err(error) => error,
            };
        }
        if apply || export {
            match output::resize_image(image, width, height) {
                Ok(resized) => {
                    self.resize = None;
                    self.commit(resized);
                    self.status = format!("Resized to {width} × {height} px.");
                    if export {
                        self.save_as(ctx);
                    }
                }
                Err(error) => self.status = error,
            }
        }
    }

    fn undo(&mut self, redo: bool) {
        if let Some(image) = self.image.take() {
            let mut state = (image, std::mem::take(&mut self.layers));
            let changed = if redo {
                self.history.redo(&mut state)
            } else {
                self.history.undo(&mut state)
            };
            self.image = Some(state.0);
            self.layers = state.1;
            if changed {
                self.selected = None;
                self.changed();
                self.status = if redo {
                    "Edit restored."
                } else {
                    "Edit undone."
                }
                .into();
            }
        }
    }

    fn canvas(&mut self, ui: &mut egui::Ui, available: egui::Vec2) {
        let Some(image) = &self.image else {
            ui.centered_and_justified(|ui| {
                ui.vertical_centered(|ui| {
                    ui.heading("Capture what you need");
                    ui.label("Select Region, Window, or Screen above.");
                    ui.add_space(12.0);
                    ui.weak("Ctrl+C copies the result. Ctrl+S saves it to Desktop.");
                });
            });
            return;
        };
        let texture = self
            .texture
            .get_or_insert_with(|| image_texture(ui.ctx(), image));
        let size = fitted(
            egui::vec2(image.width() as f32, image.height() as f32),
            (available - egui::vec2(40.0, 40.0)).max(egui::vec2(1.0, 1.0)),
            self.zoom,
        );
        let workspace = available.max(size + egui::vec2(40.0, 40.0));
        let (rect, _) = ui.allocate_exact_size(workspace, egui::Sense::hover());
        let image_rect = egui::Rect::from_center_size(rect.center(), size);
        ui.painter()
            .rect_filled(rect, 5.0, ui.visuals().extreme_bg_color);
        ui.painter()
            .rect_filled(image_rect, 0.0, ui.visuals().faint_bg_color);
        let response = ui.put(
            image_rect,
            egui::Image::new((texture.id(), size))
                .alt_text("Captured image")
                .sense(if matches!(self.tool, Tool::Inspect | Tool::Color) {
                    egui::Sense::click()
                } else {
                    egui::Sense::click_and_drag()
                }),
        );
        if self.tool == Tool::Inspect {
            if response.clicked()
                && let Some(pos) = response.interact_pointer_pos()
            {
                let pixel = (pos - response.rect.min) / response.rect.size()
                    * egui::vec2(image.width() as f32, image.height() as f32);
                self.selected = self.layers.hit(pixel.x as u32, pixel.y as u32);
                self.draft = self.selected.map(|index| self.layers.marks[index].clone());
            }
            if let Some(mark) = self.selected.and_then(|index| self.layers.marks.get(index)) {
                let b = mark.hit_bounds();
                let scale =
                    response.rect.size() / egui::vec2(image.width() as f32, image.height() as f32);
                let outline = egui::Rect::from_min_size(
                    response.rect.min + egui::vec2(b.x as f32, b.y as f32) * scale,
                    egui::vec2(b.width as f32, b.height as f32) * scale,
                )
                .expand(4.);
                ui.painter().rect_stroke(
                    outline,
                    2.,
                    egui::Stroke::new(1.5, egui::Color32::LIGHT_BLUE),
                    egui::StrokeKind::Outside,
                );
            }
            return;
        }
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.path.clear();
            return;
        }
        let size = egui::vec2(image.width() as f32, image.height() as f32);
        let to_pixel = |pointer: egui::Pos2| -> (u32, u32) {
            let d = pointer - response.rect.min;
            let p = d / response.rect.size() * size;
            (
                p.x.clamp(0.0, size.x - 1.) as u32,
                p.y.clamp(0.0, size.y - 1.) as u32,
            )
        };
        if response.drag_started() || response.clicked() {
            self.path.clear();
            if let Some(origin) =
                ui.input(|i| i.pointer.press_origin().or(i.pointer.interact_pos()))
            {
                self.path.push(to_pixel(origin));
            }
        }
        if let Some(pos) = response.interact_pointer_pos() {
            let point = to_pixel(pos);
            if !self.path.is_empty() && self.path.last() != Some(&point) {
                self.path.push(point);
            }
            if self.tool == Tool::Color && response.clicked() {
                let [r, g, b, a] = image.get_pixel(point.0, point.1).0;
                self.sampled = Some([r, g, b, a]);
                self.status = format!(
                    "Pixel {}, {} · #{r:02X}{g:02X}{b:02X} · RGBA {r}, {g}, {b}, {a}",
                    point.0, point.1
                );
                self.path.clear();
                return;
            }
        }
        let Some((&a, &b)) = self.path.first().zip(self.path.last()) else {
            return;
        };
        let bounds = Region {
            x: a.0.min(b.0),
            y: a.1.min(b.1),
            width: a.0.abs_diff(b.0) + 1,
            height: a.1.abs_diff(b.1) + 1,
        };
        let text = if self.tool == Tool::Step {
            self.step.to_string()
        } else {
            self.text.clone()
        };
        let stroke = Stroke {
            tool: self.tool,
            path: &self.path,
            bounds,
            color: Rgba(self.color.to_srgba_unmultiplied()),
            text: &text,
            width: self.width,
        };
        if !(response.drag_stopped() || response.clicked()) {
            if response.dragged() {
                editor_ui::preview(ui.painter(), response.rect, size, &stroke);
            }
            return;
        }
        match stroke.apply(image) {
            Ok(image) => {
                if self.tool == Tool::Step {
                    self.step += 1;
                }
                if annotations::editable(self.tool) {
                    let mut layers = self.layers.clone();
                    if layers.base.is_none() {
                        layers.base = self.image.clone().map(std::sync::Arc::new);
                    }
                    layers.marks.push(annotations::Mark::from(stroke));
                    self.commit_layers(image, layers);
                } else {
                    self.commit(image);
                }
                self.status = format!("{:?} applied.", self.tool);
            }
            Err(error) => {
                self.path.clear();
                self.status = error;
            }
        }
    }
}

impl eframe::App for Shotwin {
    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        while let Ok(event) = self.receiver.try_recv() {
            match event {
                Event::Hotkey(id) => {
                    if let Some(index) = self
                        .bindings
                        .iter()
                        .position(|key| key.is_some_and(|key| hotkey(key).id() == id))
                    {
                        self.start(ctx, ACTIONS[index].0);
                    }
                }
                Event::Tray(id) => match id.as_str() {
                    "open" if !self.capturing => {
                        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                        ctx.send_viewport_cmd(ViewportCommand::Focus);
                    }
                    "exit" if !self.capturing => {
                        self.quitting = true;
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }
                    "screen" => self.start(ctx, Mode::Screen),
                    "region" => self.start(ctx, Mode::Region),
                    "window" => self.start(ctx, Mode::Window),
                    _ => {}
                },
                Event::Capture(result) => self.finish_capture(ctx, result),
                Event::Recognition(revision, result) => {
                    self.recognizing = false;
                    if revision != self.revision {
                        continue;
                    }
                    match result {
                        Ok(found) => {
                            self.status = if found.text.is_empty() {
                                "No text recognized."
                            } else {
                                "Review the recognized text before copying or redacting."
                            }
                            .into();
                            self.recognition = Some(found);
                        }
                        Err(error) => self.status = error,
                    }
                }
                Event::Output(result) => {
                    self.exporting = false;
                    self.status = result.unwrap_or_else(|error| error);
                }
            }
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        use eframe::egui::Key;
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let ctx = ui.ctx().clone();
        if self.editor_open && !self.quitting && ui.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.close_editor();
        }
        let hwnd = frame
            .window_handle()
            .ok()
            .and_then(|handle| match handle.as_raw() {
                RawWindowHandle::Win32(handle) => Some(handle.hwnd.get() as HWND),
                _ => None,
            })
            .unwrap_or(std::ptr::null_mut());
        if !self.capturing && !ctx.text_edit_focused() {
            if ui.input(|i| i.modifiers.ctrl && i.key_pressed(Key::O)) {
                self.import(false);
            }
            if ui.input(|i| {
                i.modifiers.ctrl && i.key_pressed(Key::V)
                    || i.events.iter().any(|e| matches!(e, egui::Event::Paste(_)))
            }) {
                self.import(true);
            }
        }
        if self.editor_open && !self.capturing && !ctx.text_edit_focused() {
            if ui.input(|i| {
                i.modifiers.ctrl && i.key_pressed(Key::C) || i.events.contains(&egui::Event::Copy)
            }) {
                self.copy(hwnd);
            }
            if ui.input(|i| i.modifiers.ctrl && i.key_pressed(Key::S)) {
                self.save(&ctx, None);
            }
            if ui.input(|i| i.modifiers.ctrl && i.key_pressed(Key::Z)) {
                self.undo(false);
            }
            if ui.input(|i| i.modifiers.ctrl && i.key_pressed(Key::Y)) {
                self.undo(true);
            }
        }
        egui::Frame::central_panel(ui.style())
            .inner_margin(14)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.heading("Shotwin");
                    if let Some(image) = self.image.as_ref().filter(|_| self.editor_open) {
                        ui.weak(format!("{} × {} px", image.width(), image.height()));
                    }
                });
                ui.add_space(6.0);
                ui.add_enabled_ui(!self.capturing, |ui| {
                    if self.editor_open {
                        self.editor_toolbar(ui, &ctx, hwnd);
                        ui.separator();
                        self.tool_palette(ui, hwnd);
                    } else {
                        self.capture_controls(ui, &ctx);
                    }
                });
                if !self.editor_open
                    && self.image.is_some()
                    && ui.button("Resume editing").clicked()
                {
                    self.editor_open = true;
                    self.status = "Capture ready · Ctrl+C copies · Ctrl+S saves to Desktop.".into();
                }
                ui.horizontal_wrapped(|ui| self.image_sources(ui));
                self.annotation_controls(ui);
                self.resize_dialog(&ctx);
                ui.label(&self.status);
                ui.separator();
                if self.editor_open
                    && let Some(found) = &self.recognition
                {
                    let mut redact = false;
                    ui.collapsing("Recognition result", |ui| {
                        egui::ScrollArea::vertical()
                            .max_height(110.)
                            .show(ui, |ui| {
                                ui.label(&found.text);
                            });
                        if ui.button("Copy recognized text").clicked() {
                            self.status = match output::copy_text(hwnd, &found.text) {
                                Ok(()) => "Text copied.".into(),
                                Err(error) => error.to_string(),
                            };
                        }
                        redact = ui
                            .add_enabled(
                                !found.boxes.is_empty(),
                                egui::Button::new("Cover detected text"),
                            )
                            .clicked();
                    });
                    if redact {
                        self.redact_recognition();
                    }
                }
                if self.editor_open {
                    let available = ui.available_size();
                    egui::ScrollArea::both()
                        .auto_shrink([false; 2])
                        .show(ui, |ui| self.canvas(ui, available));
                } else {
                    ui.vertical_centered(|ui| {
                        ui.add_space(32.0);
                        ui.heading("Ready for your next capture");
                        ui.label("Choose Screen, Region, or Window.");
                    });
                }
            });
        self.pins(&ctx);
    }
}

fn fitted(size: egui::Vec2, available: egui::Vec2, zoom: f32) -> egui::Vec2 {
    let scale = (available.x.max(1.) / size.x)
        .min(available.y.max(1.) / size.y)
        .min(1.0);
    size * scale * zoom
}

fn image_texture(ctx: &egui::Context, image: &RgbaImage) -> TextureHandle {
    let max = ctx.input(|i| i.max_texture_side).min(8192) as u32;
    let resized = (image.width() > max || image.height() > max).then(|| {
        let scale = (max as f32 / image.width() as f32).min(max as f32 / image.height() as f32);
        image::imageops::thumbnail(
            image,
            (image.width() as f32 * scale).max(1.) as u32,
            (image.height() as f32 * scale).max(1.) as u32,
        )
    });
    let preview = resized.as_ref().unwrap_or(image);
    ctx.load_texture(
        "capture",
        ColorImage::from_rgba_unmultiplied(
            [preview.width() as usize, preview.height() as usize],
            preview.as_raw(),
        ),
        egui::TextureOptions::NEAREST,
    )
}

fn filename() -> String {
    format!(
        "Shotwin-{}.png",
        chrono::Local::now().format("%Y%m%d-%H%M%S")
    )
}

fn desktop_path() -> CaptureResult<PathBuf> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt, ptr};
    use windows_sys::Win32::{
        System::Com::CoTaskMemFree,
        UI::Shell::{FOLDERID_Desktop, SHGetKnownFolderPath},
    };
    // SAFETY: SHGetKnownFolderPath initializes a CoTaskMem path on success and the buffer is
    // copied before being released.
    unsafe {
        let mut raw = ptr::null_mut();
        let hr = SHGetKnownFolderPath(&FOLDERID_Desktop, 0, ptr::null_mut(), &mut raw);
        if hr < 0 || raw.is_null() {
            return Err(format!(
                "Windows Desktop folder is unavailable (0x{hr:08X})."
            ));
        }
        let n = (0..)
            .find(|&n| *raw.add(n) == 0)
            .expect("null-terminated path");
        let path = PathBuf::from(OsString::from_wide(std::slice::from_raw_parts(raw, n)));
        CoTaskMemFree(raw.cast());
        Ok(path)
    }
}

fn create_tray() -> Result<TrayIcon, Box<dyn std::error::Error>> {
    let menu = Menu::new();
    for (id, label) in [
        ("open", "Open Shotwin"),
        ("screen", "Screen"),
        ("region", "Region"),
        ("window", "Window"),
        ("exit", "Exit"),
    ] {
        menu.append(&MenuItem::with_id(id, label, true, None))?;
    }
    let pixels = image::load_from_memory(include_bytes!("../packaging/Assets/StoreLogo.png"))?
        .resize_exact(32, 32, image::imageops::FilterType::Lanczos3)
        .to_rgba8();
    Ok(TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("Shotwin")
        .with_icon(TrayImage::from_rgba(pixels.into_raw(), 32, 32)?)
        .build()?)
}

fn app_icon() -> egui::IconData {
    let icon = image::load_from_memory(include_bytes!("../packaging/Assets/StoreLogo.png"))
        .expect("Embedded Shotwin icon must be a valid PNG")
        .to_rgba8();
    egui::IconData {
        width: icon.width(),
        height: icon.height(),
        rgba: icon.into_raw(),
    }
}

fn main() {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_icon(app_icon())
            .with_inner_size([1060., 740.])
            .with_min_inner_size([550., 440.]),
        ..Default::default()
    };
    let result = eframe::run_native(
        "Shotwin",
        options,
        Box::new(|creation| {
            let (sender, receiver) = mpsc::channel();
            let ctx = creation.egui_ctx.clone();
            if let Ok(data) = editor::thai_font() {
                let mut fonts = egui::FontDefinitions::default();
                let name = "shotwin-thai".to_owned();
                fonts.font_data.insert(
                    name.clone(),
                    std::sync::Arc::new(egui::FontData::from_static(data)),
                );
                for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                    fonts.families.entry(family).or_default().push(name.clone());
                }
                ctx.set_fonts(fonts);
            }
            let hotkey_sender = sender.clone();
            let hotkey_ctx = ctx.clone();
            GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
                if event.state == HotKeyState::Pressed {
                    let _ = hotkey_sender.send(Event::Hotkey(event.id));
                    hotkey_ctx.request_repaint();
                }
            }));
            let tray_sender = sender.clone();
            MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |event: MenuEvent| {
                let _ = tray_sender.send(Event::Tray(event.id.0));
                ctx.request_repaint();
            })));
            Ok(Box::new(Shotwin::new(sender, receiver)))
        }),
    );
    if let Err(error) = result {
        rfd::MessageDialog::new()
            .set_title("Shotwin")
            .set_description(error.to_string())
            .show();
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_valid_png_without_replacing_existing_file() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("capture.png");
        let image = RgbaImage::from_pixel(2, 1, Rgba([10, 20, 30, 255]));
        output::save(&image, &path, ImageFormat::Png).unwrap();
        assert_eq!(image::open(&path).unwrap().into_rgba8(), image);
        assert!(output::save(&RgbaImage::new(1, 1), &path, ImageFormat::Png).is_err());
        assert_eq!(image::open(&path).unwrap().into_rgba8(), image);
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 1);
    }

    #[test]
    fn desktop_filename_has_local_timestamp_shape() {
        let name = filename();
        let stamp = name
            .strip_prefix("Shotwin-")
            .unwrap()
            .strip_suffix(".png")
            .unwrap();
        assert!(chrono::NaiveDateTime::parse_from_str(stamp, "%Y%m%d-%H%M%S").is_ok());
    }
}
