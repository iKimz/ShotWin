use crate::capture::{CaptureResult, DesktopRect, WindowTarget};
use std::{io, mem, ptr};
use windows_sys::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::Gdi::{
            BLACK_BRUSH, BeginPaint, EndPaint, FillRect, FrameRect, GetStockObject, InvalidateRect,
            PAINTSTRUCT, WHITE_BRUSH,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, VK_ESCAPE},
            WindowsAndMessaging::*,
        },
    },
    w,
};

pub enum Selection {
    Region(DesktopRect),
    Window(WindowTarget),
}

struct State {
    window_mode: bool,
    desktop: DesktopRect,
    start: Option<POINT>,
    outline: Option<DesktopRect>,
    result: Option<CaptureResult<Selection>>,
}

pub fn select(window_mode: bool) -> CaptureResult<Option<Selection>> {
    // SAFETY: this worker owns its Win32 window and message loop. State lives on the worker
    // stack until the window has been destroyed, and is installed during WM_NCCREATE.
    unsafe {
        windows_sys::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(
            windows_sys::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        );
        let desktop = DesktopRect {
            x: GetSystemMetrics(SM_XVIRTUALSCREEN),
            y: GetSystemMetrics(SM_YVIRTUALSCREEN),
            width: GetSystemMetrics(SM_CXVIRTUALSCREEN).max(0) as u32,
            height: GetSystemMetrics(SM_CYVIRTUALSCREEN).max(0) as u32,
        };
        let instance = GetModuleHandleW(ptr::null());
        let class = w!("Shotwin.LiveSelection");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            hCursor: LoadCursorW(ptr::null_mut(), IDC_CROSS),
            lpszClassName: class,
            ..mem::zeroed()
        };
        if RegisterClassW(&wc) == 0 {
            let error = io::Error::last_os_error();
            if error.raw_os_error() != Some(1410) {
                return Err(error.to_string());
            }
        }
        let mut state = State {
            window_mode,
            desktop,
            start: None,
            outline: None,
            result: None,
        };
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED,
            class,
            w!("Shotwin selection"),
            WS_POPUP,
            desktop.x,
            desktop.y,
            desktop.width as i32,
            desktop.height as i32,
            ptr::null_mut(),
            ptr::null_mut(),
            instance,
            (&mut state as *mut State).cast(),
        );
        if hwnd.is_null() {
            return Err(io::Error::last_os_error().to_string());
        }
        if SetLayeredWindowAttributes(hwnd, 0, 105, LWA_ALPHA) == 0 {
            let error = io::Error::last_os_error();
            DestroyWindow(hwnd);
            return Err(error.to_string());
        }
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        // SAFETY: MSG is initialized by GetMessageW before it is read.
        let mut message: MSG = mem::zeroed();
        loop {
            match GetMessageW(&mut message, ptr::null_mut(), 0, 0) {
                -1 => {
                    let error = io::Error::last_os_error();
                    if IsWindow(hwnd) != 0 {
                        DestroyWindow(hwnd);
                    }
                    return Err(error.to_string());
                }
                0 => break,
                _ => {
                    TranslateMessage(&message);
                    DispatchMessageW(&message);
                }
            }
        }
        state.result.transpose()
    }
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    mut msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: HWND and message parameters come from Win32. GWLP_USERDATA always refers to
    // the owning thread's State until this window is destroyed.
    unsafe {
        if msg == WM_NCCREATE {
            let create = &*(lparam as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, create.lpCreateParams as isize);
            return 1;
        }
        let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut State;
        if state_ptr.is_null() {
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        if msg == WM_DESTROY {
            PostQuitMessage(0);
            return 0;
        }
        if matches!(msg, WM_CLOSE | WM_RBUTTONUP)
            || (msg == WM_KEYDOWN && wparam == VK_ESCAPE as usize)
        {
            DestroyWindow(hwnd);
            return 0;
        }
        if msg == WM_CANCELMODE {
            DestroyWindow(hwnd);
            return 0;
        }
        if msg == WM_KEYDOWN {
            use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
                GetAsyncKeyState, VK_DOWN, VK_LEFT, VK_RETURN, VK_RIGHT, VK_SHIFT, VK_UP,
            };
            let delta = match wparam as u16 {
                VK_LEFT => Some((-1, 0)),
                VK_RIGHT => Some((1, 0)),
                VK_UP => Some((0, -1)),
                VK_DOWN => Some((0, 1)),
                _ => None,
            };
            if let Some((dx, dy)) = delta {
                let mut pos = POINT::default();
                let step = if GetAsyncKeyState(i32::from(VK_SHIFT)) < 0 {
                    10
                } else {
                    1
                };
                if GetCursorPos(&mut pos) != 0 {
                    SetCursorPos(
                        pos.x.saturating_add(dx * step),
                        pos.y.saturating_add(dy * step),
                    );
                    msg = WM_MOUSEMOVE;
                }
            } else if wparam == VK_RETURN as usize {
                msg = if !(*state_ptr).window_mode && (*state_ptr).start.is_none() {
                    WM_LBUTTONDOWN
                } else {
                    WM_LBUTTONUP
                };
            }
        }
        // Read the cursor in desktop coordinates, avoiding 16-bit mouse-message coordinates.
        let mut cursor = POINT::default();
        if matches!(msg, WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP)
            && GetCursorPos(&mut cursor) == 0
        {
            return 0;
        }
        let state = &mut *state_ptr;
        match msg {
            WM_PAINT => {
                let mut paint: PAINTSTRUCT = mem::zeroed();
                let dc = BeginPaint(hwnd, &mut paint);
                FillRect(dc, &paint.rcPaint, GetStockObject(BLACK_BRUSH));
                if let Some(outline) = state.outline {
                    let mut rect = RECT {
                        left: outline.x - state.desktop.x,
                        top: outline.y - state.desktop.y,
                        right: outline.x - state.desktop.x + outline.width as i32,
                        bottom: outline.y - state.desktop.y + outline.height as i32,
                    };
                    for _ in 0..3 {
                        FrameRect(dc, &rect, GetStockObject(WHITE_BRUSH));
                        rect.left += 1;
                        rect.top += 1;
                        rect.right -= 1;
                        rect.bottom -= 1;
                    }
                }
                let mut pointer = POINT::default();
                if GetCursorPos(&mut pointer) != 0 {
                    use windows_sys::Win32::Graphics::Gdi::{
                        GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
                        SetBkMode, SetTextColor, TRANSPARENT, TextOutW,
                    };
                    let monitor = MonitorFromPoint(pointer, MONITOR_DEFAULTTONEAREST);
                    let mut info = MONITORINFO {
                        cbSize: mem::size_of::<MONITORINFO>() as u32,
                        ..mem::zeroed()
                    };
                    if GetMonitorInfoW(monitor, &mut info) != 0 {
                        let text = if state.window_mode {
                            "Click a window or press Enter  •  Esc to cancel"
                        } else {
                            "Drag, or use Enter and arrow keys  •  Esc to cancel"
                        };
                        let caption = state.outline.map_or_else(
                            || text.to_owned(),
                            |r| format!("{text}  |  {} × {} px", r.width, r.height),
                        );
                        let caption = caption.encode_utf16().collect::<Vec<_>>();
                        SetTextColor(dc, 0x00ffffff);
                        SetBkMode(dc, TRANSPARENT as i32);
                        TextOutW(
                            dc,
                            info.rcMonitor.left - state.desktop.x + 30,
                            info.rcMonitor.top - state.desktop.y + 32,
                            caption.as_ptr(),
                            caption.len() as i32,
                        );
                    }
                }
                EndPaint(hwnd, &paint);
            }
            WM_LBUTTONDOWN if !state.window_mode => {
                state.start = Some(cursor);
                SetCapture(hwnd);
            }
            WM_MOUSEMOVE if state.window_mode => {
                state.outline = visible_target(hwnd, cursor).map(|(_, rect)| rect);
                InvalidateRect(hwnd, ptr::null(), 0);
            }
            WM_MOUSEMOVE => {
                state.outline = state
                    .start
                    .and_then(|start| DesktopRect::between(start, cursor));
                InvalidateRect(hwnd, ptr::null(), 0);
            }
            WM_LBUTTONUP if state.window_mode => {
                if let Some((target, _)) = visible_target(hwnd, cursor) {
                    state.result = Some(WindowTarget::from_handle(target).map(Selection::Window));
                    DestroyWindow(hwnd);
                }
            }
            WM_LBUTTONUP => {
                if let Some(rect) = state
                    .start
                    .take()
                    .and_then(|start| DesktopRect::between(start, cursor))
                {
                    state.result = Some(Ok(Selection::Region(rect)));
                    DestroyWindow(hwnd);
                } else {
                    ReleaseCapture();
                }
            }
            _ => return DefWindowProcW(hwnd, msg, wparam, lparam),
        }
        0
    }
}

fn visible_target(overlay: HWND, cursor: POINT) -> Option<(HWND, DesktopRect)> {
    // SAFETY: reads window z-order and bounds from Win32. No external window is modified.
    unsafe {
        let mut hwnd = GetWindow(overlay, GW_HWNDNEXT);
        while !hwnd.is_null() {
            let mut rect = RECT::default();
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid != std::process::id()
                && !is_cloaked(hwnd)
                && IsWindowVisible(hwnd) != 0
                && IsIconic(hwnd) == 0
                && GetWindowTextLengthW(hwnd) > 0
                && GetWindowRect(hwnd, &mut rect) != 0
                && cursor.x >= rect.left
                && cursor.x < rect.right
                && cursor.y >= rect.top
                && cursor.y < rect.bottom
            {
                return DesktopRect::between(
                    POINT {
                        x: rect.left,
                        y: rect.top,
                    },
                    POINT {
                        x: rect.right,
                        y: rect.bottom,
                    },
                )
                .map(|rect| (hwnd, rect));
            }
            hwnd = GetWindow(hwnd, GW_HWNDNEXT);
        }
        None
    }
}

fn is_cloaked(hwnd: HWND) -> bool {
    use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
    let mut value = 0_u32;
    // SAFETY: value is the documented DWORD output buffer for DWMWA_CLOAKED.
    unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED as u32,
            (&mut value as *mut u32).cast(),
            4,
        ) >= 0
            && value != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        sync::mpsc,
        thread,
        time::{Duration, Instant},
    };

    #[test]
    #[ignore = "requires an unlocked interactive Windows desktop and briefly moves the pointer"]
    fn live_region_can_be_selected_and_captured() {
        let (sender, receiver) = mpsc::channel();
        let worker = thread::spawn(move || {
            sender.send(select(false)).unwrap();
        });
        let deadline = Instant::now() + Duration::from_secs(3);
        // SAFETY: test manipulates only the Shotwin selector and restores the original pointer.
        unsafe {
            let hwnd = loop {
                let hwnd = FindWindowW(w!("Shotwin.LiveSelection"), ptr::null());
                if !hwnd.is_null() {
                    let mut pid = 0;
                    GetWindowThreadProcessId(hwnd, &mut pid);
                    if pid == std::process::id() {
                        break hwnd;
                    }
                }
                assert!(Instant::now() < deadline, "selector did not open");
                thread::sleep(Duration::from_millis(20));
            };
            struct RestorePointer(POINT);
            impl Drop for RestorePointer {
                fn drop(&mut self) {
                    // SAFETY: saved screen coordinates came from GetCursorPos.
                    unsafe { SetCursorPos(self.0.x, self.0.y) };
                }
            }
            let mut original = POINT::default();
            assert_ne!(GetCursorPos(&mut original), 0);
            let _restore = RestorePointer(original);
            assert_ne!(SetCursorPos(80, 80), 0);
            SendMessageW(hwnd, WM_LBUTTONDOWN, 0, 0);
            assert_ne!(SetCursorPos(180, 140), 0);
            SendMessageW(hwnd, WM_LBUTTONUP, 0, 0);
        }
        let picked = receiver
            .recv_timeout(Duration::from_secs(4))
            .expect("region result")
            .unwrap();
        worker.join().unwrap();
        let Some(Selection::Region(region)) = picked else {
            panic!("expected region");
        };
        assert_eq!(
            (region.x, region.y, region.width, region.height),
            (80, 80, 100, 60)
        );
        thread::sleep(Duration::from_millis(150));
        assert_eq!(
            crate::capture::desktop(region).unwrap().dimensions(),
            (100, 60)
        );
    }
}

#[test]
#[ignore = "local fixture started by the live window smoke test"]
fn window_fixture() {
    if std::env::var_os("SHOTWIN_WINDOW_TEST_FIXTURE").is_none() {
        return;
    }
    // SAFETY: both inputs are static null-terminated UTF-16 strings.
    unsafe {
        MessageBoxW(
            ptr::null_mut(),
            w!("Synthetic Shotwin test window"),
            w!("Shotwin capture smoke fixture"),
            MB_OK | MB_SETFOREGROUND | MB_TOPMOST,
        );
    }
}

#[test]
#[ignore = "requires an unlocked interactive Windows desktop and briefly moves the pointer"]
fn live_window_can_be_selected_and_captured() {
    use std::process::{Child, Command, Stdio};
    use std::{
        sync::mpsc,
        thread,
        time::{Duration, Instant},
    };
    struct Fixture(Child);
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let fixture = Fixture(
        Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", "overlay::window_fixture"])
            .env("SHOTWIN_WINDOW_TEST_FIXTURE", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let (sender, receiver) = mpsc::channel();
    // SAFETY: restrict clicks to the Shotwin overlay and restore the cursor after use.
    unsafe {
        let find = |class, title, expected_pid| {
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                let hwnd = FindWindowW(class, title);
                if !hwnd.is_null() {
                    let mut pid = 0;
                    GetWindowThreadProcessId(hwnd, &mut pid);
                    if pid == expected_pid {
                        break hwnd;
                    }
                }
                assert!(Instant::now() < deadline, "test window unavailable");
                thread::sleep(Duration::from_millis(20));
            }
        };
        let target = find(
            ptr::null(),
            w!("Shotwin capture smoke fixture"),
            fixture.0.id(),
        );
        let mut bounds = RECT::default();
        assert_ne!(GetWindowRect(target, &mut bounds), 0);
        let mut original = POINT::default();
        assert_ne!(GetCursorPos(&mut original), 0);
        let worker = thread::spawn(move || {
            sender.send(select(true)).unwrap();
        });
        let overlay = find(w!("Shotwin.LiveSelection"), ptr::null(), std::process::id());
        let x = bounds.left + (bounds.right - bounds.left) / 2;
        let y = bounds.top + (bounds.bottom - bounds.top) / 2;
        assert_ne!(SetCursorPos(x, y), 0);
        SendMessageW(overlay, WM_LBUTTONUP, 0, 0);
        SetCursorPos(original.x, original.y);
        if let Ok(result) = receiver.recv_timeout(Duration::from_secs(5)) {
            worker.join().unwrap();
            let Some(Selection::Window(window)) = result.unwrap() else {
                panic!("expected window");
            };
            let image = window.capture().expect("WGC window frame");
            assert!(image.width() > 0 && image.height() > 0);
        } else {
            SendMessageW(overlay, WM_CLOSE, 0, 0);
            worker.join().unwrap();
            panic!("Window selection did not complete.");
        }
    }
}
