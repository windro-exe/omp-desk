//! Moving and sizing the window. It has no frame of the system's, so the last picture says what a press on the pointer's
//! place would take hold of, and the press goes to Windows right away. By way of egui it would first wait for a picture,
//! and the window would trail behind the hand by what the hand moved in that time.
use eframe::egui::{Context, CursorIcon, Id, Pos2, Rect, Sense, Ui};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use windows_sys::Win32::{
    Foundation::*,
    System::Threading::GetCurrentThreadId,
    UI::{Input::KeyboardAndMouse::{GetDoubleClickTime, ReleaseCapture}, Input::{RAWINPUTDEVICE, RIDEV_REMOVE, RegisterRawInputDevices}, Shell::{DefSubclassProc, SetWindowSubclass}, WindowsAndMessaging::*},
};

/// What lies under the pointer, in Windows' own numbers; 0 is anything of ours.
static UNDER: AtomicU32 = AtomicU32::new(0);
static WINDOW: AtomicUsize = AtomicUsize::new(0);

/// Listens to the presses on the window.
pub fn start(of: &impl HasWindowHandle) {
    if let Ok(RawWindowHandle::Win32(w)) = of.window_handle().map(|h| h.as_raw()) {
        WINDOW.store(w.hwnd.get() as usize, Ordering::Relaxed);
        // SAFETY: the window is alive and belongs to this thread; `hear` never lets go of anything.
        unsafe { SetWindowSubclass(w.hwnd.get() as HWND, Some(hear), 1, 0) };
    }
    // The raw signals of mouse and keyboard, which winit asks for, are of no use here, and every one makes egui draw, even while
    // Windows moves the window. Generic desktop: 2 is the mouse, 6 the keyboard.
    let all = [2, 6].map(|usage| RAWINPUTDEVICE { usUsagePage: 1, usUsage: usage, dwFlags: RIDEV_REMOVE, hwndTarget: std::ptr::null_mut() });
    // SAFETY: the list outlives the call and its length is given.
    unsafe { RegisterRawInputDevices(all.as_ptr(), 2, size_of::<RAWINPUTDEVICE>() as u32) };
}

unsafe extern "system" fn hear(w: HWND, m: u32, a: WPARAM, b: LPARAM, _: usize, _: usize) -> LRESULT {
    static LAST: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];
    let part = UNDER.load(Ordering::Relaxed);
    // SAFETY: the calls take the window this was called for, on its own thread.
    unsafe {
        if m != WM_LBUTTONDOWN || part == 0 {
            return DefSubclassProc(w, m, a, b);
        }
        let mut p = POINT { x: 0, y: 0 };
        GetCursorPos(&mut p);
        let at = (p.y as u32) << 16 | (p.x as u32 & 0xffff);
        let now = GetMessageTime() as u32;
        // Windows keeps the rest of a press that takes hold, so it never sees two in a row by itself.
        let [then, there] = [&LAST[0], &LAST[1]].map(|l| l.load(Ordering::Relaxed));
        let twice = part == HTCAPTION && there == at && now.wrapping_sub(then) < GetDoubleClickTime();
        LAST[0].store(if twice { 0 } else { now }, Ordering::Relaxed);
        LAST[1].store(at, Ordering::Relaxed);
        ReleaseCapture();
        SendMessageW(w, if twice { WM_NCLBUTTONDBLCLK } else { WM_NCLBUTTONDOWN }, part as WPARAM, at as LPARAM)
    }
}

/// By way of winit the window can end up over the edges of the screen, full in name only.
pub fn full(on: bool) {
    // SAFETY: a message to our own window; one that is gone takes none.
    unsafe { PostMessageW(WINDOW.load(Ordering::Relaxed) as HWND, WM_SYSCOMMAND, if on { SC_MAXIMIZE } else { SC_RESTORE } as WPARAM, 0) };
}
/// Whether the window is being moved or sized right now.
pub fn held() -> bool {
    // SAFETY: the structure is numbers and handles, for which zero is fine, and its size is given.
    unsafe {
        let mut i: GUITHREADINFO = std::mem::zeroed();
        i.cbSize = size_of::<GUITHREADINFO>() as u32;
        GetGUIThreadInfo(GetCurrentThreadId(), &mut i) != 0 && i.flags & GUI_INMOVESIZE != 0
    }
}
/// What is free of buttons at the top moves the window; whatever is drawn later lies over this. An open menu is closed first.
/// It feels clicks alone: egui lets what can be dragged count as touched below a button too.
pub fn strip(ui: &Ui, window: Rect, menu: bool) {
    let free = ui.interact(window.with_max_y(44.0), Id::unique("strip"), Sense::click()).hovered() && !menu;
    UNDER.store(if free { HTCAPTION } else { 0 }, Ordering::Relaxed);
}
/// The edges size it.
pub fn edges(ctx: &Context, window: Rect, q: Pos2) {
    let (l, r, t, b) = (q.x < 5.0, q.x > window.max.x - 5.0, q.y < 5.0, q.y > window.max.y - 5.0);
    let (part, cursor) = match (l, r, t, b) {
        (true, _, true, _) => (HTTOPLEFT, CursorIcon::ResizeNwSe),
        (_, true, _, true) => (HTBOTTOMRIGHT, CursorIcon::ResizeNwSe),
        (true, _, _, true) => (HTBOTTOMLEFT, CursorIcon::ResizeNeSw),
        (_, true, true, _) => (HTTOPRIGHT, CursorIcon::ResizeNeSw),
        (true, ..) => (HTLEFT, CursorIcon::ResizeHorizontal),
        (_, true, ..) => (HTRIGHT, CursorIcon::ResizeHorizontal),
        (_, _, true, _) => (HTTOP, CursorIcon::ResizeVertical),
        (_, _, _, true) => (HTBOTTOM, CursorIcon::ResizeVertical),
        _ => return,
    };
    ctx.set_cursor_icon(cursor);
    UNDER.store(part, Ordering::Relaxed);
}
