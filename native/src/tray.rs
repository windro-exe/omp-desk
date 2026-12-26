//! The icon by the clock and one window for each profile. The icon has a thread and a hidden window of its own, so it answers while omp's window is away.
use std::sync::{OnceLock, atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering}};
use windows_sys::Win32::{
    Foundation::*,
    System::{LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
    UI::{Shell::*, WindowsAndMessaging::*},
};

/// What was asked for by the icon or a second start; the window takes it when it next wakes.
/// Started with Windows: only the icon, until it is pressed. eframe shows every window with its first picture, so it is
/// hidden right after.
pub static HIDE: AtomicBool = AtomicBool::new(false);
pub static SHOW: AtomicBool = AtomicBool::new(false);
pub static QUIT: AtomicBool = AtomicBool::new(false);
/// It quits only to be replaced, so its work goes on afterwards.
pub static BACK: AtomicBool = AtomicBool::new(false);
static WAKE: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();
static OURS: AtomicUsize = AtomicUsize::new(0);
static AGAIN: AtomicU32 = AtomicU32::new(0);
const CALL: u32 = WM_APP + 1;
const COME: u32 = WM_APP + 2;
const LEAVE: u32 = WM_APP + 3;

fn wide(t: &str) -> Vec<u16> {
    t.encode_utf16().chain([0]).collect()
}
/// The same for every start on one profile, and no other.
fn name() -> Vec<u16> {
    let h = crate::sessions::agent_dir().display().to_string().to_lowercase().bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    wide(&format!("omp-desk-{h:x}"))
}
/// Whether this is the first start. A later one brings the first one's window to the front instead.
pub fn first() -> bool {
    let name = name();
    // SAFETY: the texts end in a zero and live until each call returns. The lock is held until the program ends.
    unsafe {
        CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        if GetLastError() != ERROR_ALREADY_EXISTS {
            return true;
        }
        // The first one may still be on its way.
        for _ in 0..30 {
            let w = FindWindowW(name.as_ptr(), std::ptr::null());
            if !w.is_null() {
                let mut pid = 0;
                GetWindowThreadProcessId(w, &mut pid);
                AllowSetForegroundWindow(pid);
                PostMessageW(w, COME, 0, 0);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        false
    }
}
/// The window of another start of the app on this profile.
fn other() -> Option<HWND> {
    // SAFETY: the text ends in a zero and lives until the call returns.
    unsafe {
        let w = FindWindowW(name().as_ptr(), std::ptr::null());
        let mut pid = 0;
        GetWindowThreadProcessId(w, &mut pid);
        (!w.is_null() && pid != std::process::id()).then_some(w)
    }
}
pub fn running() -> bool {
    other().is_some()
}
/// Asks the running app to end, and waits for it. True once there is none.
pub fn leave() -> bool {
    for i in 0..80 {
        let Some(w) = other() else { return true };
        if i == 0 {
            // SAFETY: a window that has just gone takes no message.
            unsafe { PostMessageW(w, LEAVE, 0, 0) };
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    false
}
fn icon(w: HWND, what: NOTIFY_ICON_MESSAGE) {
    // SAFETY: the structure is all numbers and arrays, for which zero is fine, and its size is given.
    unsafe {
        let mut n: NOTIFYICONDATAW = std::mem::zeroed();
        n.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        n.hWnd = w;
        n.uID = 1;
        n.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        n.uCallbackMessage = CALL;
        // The program's own icon, in the size the bar asks for.
        n.hIcon = LoadImageW(GetModuleHandleW(std::ptr::null()), 1 as _, IMAGE_ICON, GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON), LR_SHARED) as _;
        n.szTip[..3].copy_from_slice(&wide("omp")[..3]);
        Shell_NotifyIconW(what, &n);
    }
}
pub fn ask(what: &AtomicBool) {
    what.store(true, Ordering::Relaxed);
    if let Some(wake) = WAKE.get() {
        wake();
    }
}
unsafe extern "system" fn hear(w: HWND, m: u32, a: WPARAM, b: LPARAM) -> LRESULT {
    match m {
        COME => ask(&SHOW),
        LEAVE => {
            BACK.store(true, Ordering::Relaxed);
            ask(&QUIT);
        }
        CALL if b as u32 == WM_LBUTTONDBLCLK => ask(&SHOW),
        CALL if b as u32 == WM_RBUTTONUP => {
            // SAFETY: the menu is made, shown and thrown away here, on the thread its window belongs to.
            let chosen = unsafe {
                let menu = CreatePopupMenu();
                AppendMenuW(menu, MF_STRING, 1, wide("Open omp").as_ptr());
                AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
                AppendMenuW(menu, MF_STRING, 2, wide("Quit").as_ptr());
                let mut at = POINT { x: 0, y: 0 };
                GetCursorPos(&mut at);
                // Without this the menu stays open when you click elsewhere.
                SetForegroundWindow(w);
                let c = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON, at.x, at.y, 0, w, std::ptr::null());
                DestroyMenu(menu);
                c
            };
            match chosen {
                1 => ask(&SHOW),
                2 => ask(&QUIT),
                _ => {}
            }
        }
        // The bar was started anew and forgot its icons.
        m if m == AGAIN.load(Ordering::Relaxed) && m != 0 => icon(w, NIM_ADD),
        // SAFETY: handed on as it came.
        _ => return unsafe { DefWindowProcW(w, m, a, b) },
    }
    0
}
/// Puts the icon up. `wake` makes the window look at what was asked, even while it is hidden.
pub fn start(wake: impl Fn() + Send + Sync + 'static) {
    let _ = WAKE.set(Box::new(wake));
    std::thread::spawn(|| {
        let name = name();
        // SAFETY: `name` outlives the loop, and the class, the window and its messages stay on this thread.
        unsafe {
            let class = WNDCLASSW { lpfnWndProc: Some(hear), hInstance: GetModuleHandleW(std::ptr::null()), lpszClassName: name.as_ptr(), ..std::mem::zeroed() };
            RegisterClassW(&class);
            AGAIN.store(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()), Ordering::Relaxed);
            let w = CreateWindowExW(0, name.as_ptr(), wide("omp").as_ptr(), 0, 0, 0, 0, 0, std::ptr::null_mut(), std::ptr::null_mut(), class.hInstance, std::ptr::null());
            if w.is_null() {
                return;
            }
            OURS.store(w as usize, Ordering::Relaxed);
            icon(w, NIM_ADD);
            let mut m: MSG = std::mem::zeroed();
            while GetMessageW(&mut m, std::ptr::null_mut(), 0, 0) > 0 {
                TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
    });
}
/// Takes the icon away; it would stand there until the pointer passes over it.
pub fn end() {
    let w = OURS.swap(0, Ordering::Relaxed);
    if w != 0 {
        icon(w as HWND, NIM_DELETE);
    }
}
/// Whether the icon is there to bring the window back.
pub fn up() -> bool {
    OURS.load(Ordering::Relaxed) != 0
}
