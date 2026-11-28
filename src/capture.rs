use image::RgbaImage;
use windows_sys::Win32::{Foundation::POINT, UI::WindowsAndMessaging::GetCursorPos};
use xcap::{Monitor, Window};

pub type CaptureResult<T> = Result<T, String>;

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Display {
    id: u32,
    origin: (i32, i32),
    size: (u32, u32),
}

impl Display {
    fn from_monitor(m: &Monitor) -> xcap::XCapResult<Self> {
        Ok(Self {
            id: m.id()?,
            origin: (m.x()?, m.y()?),
            size: (m.width()?, m.height()?),
        })
    }

    pub fn at_cursor() -> CaptureResult<Self> {
        let mut point = POINT { x: 0, y: 0 };
        // SAFETY: point is writable for the duration of the Win32 call.
        if unsafe { GetCursorPos(&mut point) } == 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let monitor = Monitor::from_point(point.x, point.y).map_err(|error| error.to_string())?;
        Self::from_monitor(&monitor).map_err(|error| error.to_string())
    }

    pub fn capture(self) -> CaptureResult<RgbaImage> {
        let result = (|| {
            let m = Monitor::from_point(self.origin.0, self.origin.1)?;
            if Self::from_monitor(&m)? != self {
                return Ok(None);
            }
            let image = m.capture_image()?;
            Ok::<_, xcap::XCapError>((image.dimensions() == self.size).then_some(image))
        })();
        result
            .map_err(|error| error.to_string())?
            .ok_or_else(|| "Display layout changed. Start a new capture.".to_owned())
    }
}

#[derive(Clone)]
pub struct WindowTarget {
    id: u32,
    pid: u32,
}

impl WindowTarget {
    pub fn from_handle(hwnd: windows_sys::Win32::Foundation::HWND) -> CaptureResult<Self> {
        use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;
        let mut pid = 0;
        // SAFETY: hwnd is from the live selector and pid points to writable stack storage.
        if unsafe { GetWindowThreadProcessId(hwnd, &mut pid) } == 0 || pid == std::process::id() {
            return Err("The selected window is no longer available.".into());
        }
        Ok(Self {
            id: hwnd as usize as u32,
            pid,
        })
    }
    pub fn capture(self) -> CaptureResult<RgbaImage> {
        let target = Window::all()
            .map_err(|error| error.to_string())?
            .into_iter()
            .find(|w| {
                w.id().ok() == Some(self.id)
                    && w.pid().ok() == Some(self.pid)
                    && w.is_minimized().ok() == Some(false)
            })
            .ok_or_else(|| "The selected window is no longer available.".to_owned())?;
        target.capture_image().map_err(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires an unlocked interactive Windows desktop"]
    fn captures_display_under_cursor() {
        let display = Display::at_cursor().expect("interactive display");
        let image = display.capture().expect("WGC monitor frame");
        assert_eq!(image.dimensions(), display.size);
        assert!(image.width() > 0 && image.height() > 0);
    }
}

#[derive(Clone, Copy)]
pub struct DesktopRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl DesktopRect {
    pub fn between(a: POINT, b: POINT) -> Option<Self> {
        let width = a.x.abs_diff(b.x);
        let height = a.y.abs_diff(b.y);
        (width > 0 && height > 0).then_some(Self {
            x: a.x.min(b.x),
            y: a.y.min(b.y),
            width,
            height,
        })
    }

    fn intersection(self, other: Self) -> Option<Self> {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        let right = (i64::from(self.x) + i64::from(self.width))
            .min(i64::from(other.x) + i64::from(other.width));
        let bottom = (i64::from(self.y) + i64::from(self.height))
            .min(i64::from(other.y) + i64::from(other.height));
        if right <= i64::from(x) || bottom <= i64::from(y) {
            return None;
        }
        Some(Self {
            x,
            y,
            width: (right - i64::from(x)) as u32,
            height: (bottom - i64::from(y)) as u32,
        })
    }
}

impl Display {
    fn rect(self) -> DesktopRect {
        DesktopRect {
            x: self.origin.0,
            y: self.origin.1,
            width: self.size.0,
            height: self.size.1,
        }
    }

    pub fn contains(self, area: DesktopRect) -> Option<crate::image_ops::Region> {
        let overlap = self.rect().intersection(area)?;
        if overlap.width != area.width || overlap.height != area.height {
            return None;
        }
        Some(crate::image_ops::Region {
            x: (area.x - self.origin.0) as u32,
            y: (area.y - self.origin.1) as u32,
            width: area.width,
            height: area.height,
        })
    }
}

pub fn desktop(extent: DesktopRect) -> CaptureResult<RgbaImage> {
    let displays = Monitor::all()
        .and_then(|items| {
            items
                .iter()
                .map(Display::from_monitor)
                .collect::<xcap::XCapResult<Vec<_>>>()
        })
        .map_err(|error| error.to_string())?;
    if u64::from(extent.width) * u64::from(extent.height) > crate::editor::PIXEL_LIMIT {
        return Err("Selected desktop area exceeds the capture budget.".into());
    }
    let mut output = RgbaImage::new(extent.width, extent.height);
    let mut found = false;
    for display in displays {
        let Some(overlap) = display.rect().intersection(extent) else {
            continue;
        };
        let image = display.capture()?;
        let patch = display
            .contains(overlap)
            .and_then(|region| region.crop(&image))
            .ok_or("Display layout changed.")?;
        image::imageops::replace(
            &mut output,
            &patch,
            i64::from(overlap.x) - i64::from(extent.x),
            i64::from(overlap.y) - i64::from(extent.y),
        );
        found = true;
    }
    if !found {
        return Err("Selection does not intersect a display.".into());
    }
    Ok(output)
}
