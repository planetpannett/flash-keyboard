//! System tray icon and its right-click menu (profiles, undo).
//!
//! Runs on its own thread with a hidden window and message loop, so it keeps
//! working while the main window is hidden.

#![allow(non_snake_case, clippy::upper_case_acronyms)]

use std::cell::RefCell;
use std::collections::VecDeque;
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::sync::{Arc, Mutex};

type HWND = *mut c_void;
type HICON = *mut c_void;
type WndProc = unsafe extern "system" fn(HWND, u32, usize, isize) -> isize;

#[repr(C)]
struct WNDCLASSEXW {
    cbSize: u32,
    style: u32,
    lpfnWndProc: WndProc,
    cbClsExtra: i32,
    cbWndExtra: i32,
    hInstance: *mut c_void,
    hIcon: *mut c_void,
    hCursor: *mut c_void,
    hbrBackground: *mut c_void,
    lpszMenuName: *const u16,
    lpszClassName: *const u16,
    hIconSm: *mut c_void,
}

#[repr(C)]
struct NOTIFYICONDATAW {
    cbSize: u32,
    hWnd: HWND,
    uID: u32,
    uFlags: u32,
    uCallbackMessage: u32,
    hIcon: HICON,
    szTip: [u16; 128],
    dwState: u32,
    dwStateMask: u32,
    szInfo: [u16; 256],
    uVersion: u32,
    szInfoTitle: [u16; 64],
    dwInfoFlags: u32,
    guidItem: [u8; 16],
    hBalloonIcon: HICON,
}

#[repr(C)]
#[derive(Default)]
struct POINT {
    x: i32,
    y: i32,
}

#[repr(C)]
struct MSG {
    hwnd: HWND,
    message: u32,
    wParam: usize,
    lParam: isize,
    time: u32,
    pt: POINT,
    lPrivate: u32,
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(wc: *const WNDCLASSEXW) -> u16;
    fn CreateWindowExW(
        ex: u32,
        class: *const u16,
        name: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: HWND,
        menu: *mut c_void,
        inst: *mut c_void,
        param: *mut c_void,
    ) -> HWND;
    fn DefWindowProcW(hwnd: HWND, msg: u32, w: usize, l: isize) -> isize;
    fn GetMessageW(msg: *mut MSG, hwnd: HWND, min: u32, max: u32) -> i32;
    fn TranslateMessage(msg: *const MSG) -> i32;
    fn DispatchMessageW(msg: *const MSG) -> isize;
    fn PostMessageW(hwnd: HWND, msg: u32, w: usize, l: isize) -> i32;
    fn CreatePopupMenu() -> *mut c_void;
    fn AppendMenuW(menu: *mut c_void, flags: u32, id: usize, text: *const u16) -> i32;
    fn TrackPopupMenu(menu: *mut c_void, flags: u32, x: i32, y: i32, r: i32, hwnd: HWND, rect: *const c_void) -> i32;
    fn DestroyMenu(menu: *mut c_void) -> i32;
    fn GetCursorPos(p: *mut POINT) -> i32;
    fn SetForegroundWindow(hwnd: HWND) -> i32;
    fn CreateIcon(inst: *mut c_void, w: i32, h: i32, planes: u8, bpp: u8, and: *const u8, xor: *const u8) -> HICON;
    fn RegisterWindowMessageW(name: *const u16) -> u32;
    fn FindWindowW(class: *const u16, title: *const u16) -> HWND;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(name: *const u16) -> *mut c_void;
    fn CreateMutexW(attrs: *mut c_void, initial: i32, name: *const u16) -> *mut c_void;
    fn GetLastError() -> u32;
}

#[link(name = "shell32")]
extern "system" {
    fn Shell_NotifyIconW(msg: u32, data: *mut NOTIFYICONDATAW) -> i32;
}

const NIM_ADD: u32 = 0;
const NIM_MODIFY: u32 = 1;
const NIM_DELETE: u32 = 2;
const NIF_MESSAGE: u32 = 0x01;
const NIF_ICON: u32 = 0x02;
const NIF_TIP: u32 = 0x04;

const WM_APP: u32 = 0x8000;
const WM_TRAY: u32 = WM_APP + 1;
const WM_CMD: u32 = WM_APP + 2;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_RBUTTONUP: u32 = 0x0205;
const WM_CONTEXTMENU: u32 = 0x007B;

const MF_STRING: u32 = 0x0000;
const MF_GRAYED: u32 = 0x0001;
const MF_CHECKED: u32 = 0x0008;
const MF_SEPARATOR: u32 = 0x0800;
const TPM_RIGHTBUTTON: u32 = 0x0002;
const TPM_RETURNCMD: u32 = 0x0100;

/// What the user picked in the tray.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrayEvent {
    Open,
    /// Switch to the profile with this name.
    Profile(String),
    Undo,
    Exit,
}

/// What the right-click menu shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TrayMenu {
    pub status: String,
    pub profiles: Vec<String>,
    pub active: Option<String>,
    pub can_undo: bool,
}

#[derive(Clone)]
pub struct TrayHandle {
    hwnd: isize,
    queue: Arc<Mutex<VecDeque<TrayMenu>>>,
}

impl TrayHandle {
    pub fn set_menu(&self, cmd: TrayMenu) {
        if let Ok(mut q) = self.queue.lock() {
            q.push_back(cmd);
        }
        unsafe {
            PostMessageW(self.hwnd as HWND, WM_CMD, 0, 0);
        }
    }
}

struct State {
    hwnd: HWND,
    queue: Arc<Mutex<VecDeque<TrayMenu>>>,
    on_event: Arc<dyn Fn(TrayEvent) + Send + Sync>,
    taskbar_created: u32,
    show_request: u32,
    added: bool,
    menu: TrayMenu,
    icon: HICON,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn copy_into(dst: &mut [u16], s: &str) {
    let w: Vec<u16> = s.encode_utf16().take(dst.len() - 1).collect();
    dst[..w.len()].copy_from_slice(&w);
    dst[w.len()] = 0;
}

const TRAY_RGBA: &[u8] = include_bytes!("../assets/tray_32.rgba");

/// Build a 32x32 icon from the logo.
fn make_icon() -> HICON {
    // RGBA -> BGRA for a 32-bit icon (straight alpha); AND mask unused.
    let bgra: Vec<u8> = TRAY_RGBA.chunks(4).flat_map(|c| [c[2], c[1], c[0], c[3]]).collect();
    let and = [0u8; 128];
    unsafe { CreateIcon(null_mut(), 32, 32, 1, 32, and.as_ptr(), bgra.as_ptr()) }
}

fn base_nid(s: &State) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: s.hwnd,
        uID: 1,
        uFlags: 0,
        uCallbackMessage: WM_TRAY,
        hIcon: null_mut(),
        szTip: [0; 128],
        dwState: 0,
        dwStateMask: 0,
        szInfo: [0; 256],
        uVersion: 0,
        szInfoTitle: [0; 64],
        dwInfoFlags: 0,
        guidItem: [0; 16],
        hBalloonIcon: null_mut(),
    }
}

fn apply_icon(s: &mut State) {
    let mut nid = base_nid(s);
    nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    nid.hIcon = s.icon;
    let tip = match &s.menu.active {
        Some(p) => format!("Flash Keyboard: {p}"),
        None => "Flash Keyboard".into(),
    };
    copy_into(&mut nid.szTip, &tip);
    let ok = unsafe { Shell_NotifyIconW(if s.added { NIM_MODIFY } else { NIM_ADD }, &mut nid) };
    if ok != 0 {
        s.added = true;
    } else if s.added {
        // Explorer may have restarted: add it again.
        s.added = unsafe { Shell_NotifyIconW(NIM_ADD, &mut nid) } != 0;
    }
}

fn remove_icon(s: &mut State) {
    if s.added {
        let mut nid = base_nid(s);
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &mut nid);
        }
        s.added = false;
    }
}

/// Runs a modal menu loop, so it must be called with no STATE borrow held.
fn show_menu(hwnd: HWND, m: &TrayMenu) -> Option<TrayEvent> {
    const FIRST_PROFILE: usize = 1000;
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return None;
        }
        // "&" would underline the next letter in a menu.
        let add = |flags: u32, id: usize, text: &str| {
            let w = wide(&text.replace('&', "&&"));
            AppendMenuW(menu, flags, id, w.as_ptr());
        };
        add(MF_STRING | MF_GRAYED, 100, &m.status);
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        if m.profiles.is_empty() {
            add(MF_STRING | MF_GRAYED, 101, "No profiles saved yet");
        }
        for (i, p) in m.profiles.iter().enumerate() {
            let on = if m.active.as_ref() == Some(p) { MF_CHECKED } else { 0 };
            add(MF_STRING | on, FIRST_PROFILE + i, p);
        }
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        add(MF_STRING | if m.can_undo { 0 } else { MF_GRAYED }, 2, "Undo last send");
        add(MF_STRING, 1, "Open Flash Keyboard");
        add(MF_STRING, 3, "Exit");
        let mut pt = POINT::default();
        GetCursorPos(&mut pt);
        // Required so the menu closes when clicking elsewhere.
        SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.x, pt.y, 0, hwnd, null());
        DestroyMenu(menu);
        match cmd {
            1 => Some(TrayEvent::Open),
            2 => Some(TrayEvent::Undo),
            3 => Some(TrayEvent::Exit),
            c if c as usize >= FIRST_PROFILE => m.profiles.get(c as usize - FIRST_PROFILE).cloned().map(TrayEvent::Profile),
            _ => None,
        }
    }
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, w: usize, l: isize) -> isize {
    let mut event: Option<(TrayEvent, Arc<dyn Fn(TrayEvent) + Send + Sync>)> = None;
    let mut menu_request: Option<(HWND, TrayMenu, Arc<dyn Fn(TrayEvent) + Send + Sync>)> = None;
    let handled = STATE.with(|cell| {
        let mut guard = cell.borrow_mut();
        let Some(s) = guard.as_mut() else { return false };
        if msg == WM_CMD {
            if let Some(m) = s.queue.lock().ok().and_then(|mut q| q.drain(..).last()) {
                s.menu = m;
                apply_icon(s);
            }
            return true;
        }
        if msg == WM_TRAY {
            let kind = (l as u32) & 0xFFFF;
            if kind == WM_LBUTTONUP {
                event = Some((TrayEvent::Open, s.on_event.clone()));
            } else if kind == WM_RBUTTONUP || kind == WM_CONTEXTMENU {
                menu_request = Some((s.hwnd, s.menu.clone(), s.on_event.clone()));
            }
            return true;
        }
        if msg == s.show_request && s.show_request != 0 {
            // A second copy of Flash Keyboard asked us to show the window.
            event = Some((TrayEvent::Open, s.on_event.clone()));
            return true;
        }
        if msg == s.taskbar_created && s.taskbar_created != 0 {
            s.added = false;
            apply_icon(s);
            return true;
        }
        false
    });
    // Menu and callbacks run outside the RefCell borrow.
    if let Some((h, m, f)) = menu_request {
        if let Some(e) = show_menu(h, &m) {
            event = Some((e, f));
        }
    }
    if let Some((e, f)) = event {
        if e == TrayEvent::Exit {
            STATE.with(|cell| {
                if let Some(s) = cell.borrow_mut().as_mut() {
                    remove_icon(s);
                }
            });
        }
        f(e);
    }
    if handled {
        0
    } else {
        DefWindowProcW(hwnd, msg, w, l)
    }
}

/// Start the tray thread. `on_event` runs on the tray thread.
pub fn start(on_event: Arc<dyn Fn(TrayEvent) + Send + Sync>) -> Option<TrayHandle> {
    let queue: Arc<Mutex<VecDeque<TrayMenu>>> = Arc::new(Mutex::new(VecDeque::new()));
    let q2 = queue.clone();
    let (tx, rx) = std::sync::mpsc::channel::<isize>();
    std::thread::spawn(move || unsafe {
        let inst = GetModuleHandleW(null());
        let class = wide("FlashKeyboardTrayWindow");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: wnd_proc,
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: inst,
            hIcon: null_mut(),
            hCursor: null_mut(),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: class.as_ptr(),
            hIconSm: null_mut(),
        };
        RegisterClassExW(&wc);
        let title = wide("FlashKeyboardTray");
        // A hidden top-level window (not message-only, so it hears TaskbarCreated).
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            title.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            inst,
            null_mut(),
        );
        if hwnd.is_null() {
            let _ = tx.send(0);
            return;
        }
        let taskbar_created = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr());
        let show_request = RegisterWindowMessageW(wide(SHOW_MESSAGE).as_ptr());
        let icon = make_icon();
        STATE.with(|cell| {
            *cell.borrow_mut() = Some(State {
                hwnd,
                queue: q2,
                on_event,
                taskbar_created,
                show_request,
                added: false,
                menu: TrayMenu::default(),
                icon,
            });
        });
        let _ = tx.send(hwnd as isize);
        let mut msg = MSG {
            hwnd: null_mut(),
            message: 0,
            wParam: 0,
            lParam: 0,
            time: 0,
            pt: POINT::default(),
            lPrivate: 0,
        };
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    });
    let hwnd = rx.recv().ok()?;
    if hwnd == 0 {
        return None;
    }
    Some(TrayHandle { hwnd, queue })
}

const SHOW_MESSAGE: &str = "FlashKeyboardShowWindow";

/// True if another copy of Flash Keyboard is already running. Keeps a named
/// mutex open for the life of this process.
pub fn already_running() -> bool {
    const ERROR_ALREADY_EXISTS: u32 = 183;
    unsafe {
        let name = wide("Local\\FlashKeyboardSingleInstance");
        let h = CreateMutexW(null_mut(), 0, name.as_ptr());
        !h.is_null() && GetLastError() == ERROR_ALREADY_EXISTS
    }
}

/// Ask the running copy to show its window. Returns false if it has no tray
/// window to talk to.
pub fn signal_existing_instance() -> bool {
    unsafe {
        let class = wide("FlashKeyboardTrayWindow");
        let hwnd = FindWindowW(class.as_ptr(), null());
        if hwnd.is_null() {
            return false;
        }
        let msg = RegisterWindowMessageW(wide(SHOW_MESSAGE).as_ptr());
        PostMessageW(hwnd, msg, 0, 0) != 0
    }
}
