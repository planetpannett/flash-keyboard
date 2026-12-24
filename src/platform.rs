//! The Windows-only bits. On other systems (used for development) they do nothing.

#[cfg(windows)]
mod win {
    use std::ffi::c_void;
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};

    const NO_WINDOW: u32 = 0x0800_0000;

    #[repr(C)]
    struct ProcessEntry {
        size: u32,
        usage: u32,
        pid: u32,
        heap: usize,
        module: u32,
        threads: u32,
        parent: u32,
        pri: i32,
        flags: u32,
        exe: [u16; 260],
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> *mut c_void;
        fn Process32FirstW(h: *mut c_void, e: *mut ProcessEntry) -> i32;
        fn Process32NextW(h: *mut c_void, e: *mut ProcessEntry) -> i32;
        fn CloseHandle(h: *mut c_void) -> i32;
    }
    #[link(name = "user32")]
    extern "system" {
        fn GetKeyboardLayout(thread: u32) -> usize;
        fn FindWindowW(class: *const u16, title: *const u16) -> *mut c_void;
        fn ShowWindow(h: *mut c_void, cmd: i32) -> i32;
        fn IsIconic(h: *mut c_void) -> i32;
        fn SetForegroundWindow(h: *mut c_void) -> i32;
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn process_names() -> Vec<String> {
        let mut out = Vec::new();
        // SAFETY: a process snapshot read with a correctly sized entry, then closed.
        unsafe {
            let h = CreateToolhelp32Snapshot(2, 0);
            if h as isize == -1 {
                return out;
            }
            let mut e: ProcessEntry = std::mem::zeroed();
            e.size = std::mem::size_of::<ProcessEntry>() as u32;
            let mut ok = Process32FirstW(h, &mut e);
            while ok != 0 {
                let n = e.exe.iter().position(|c| *c == 0).unwrap_or(e.exe.len());
                out.push(String::from_utf16_lossy(&e.exe[..n]));
                ok = Process32NextW(h, &mut e);
            }
            CloseHandle(h);
        }
        out
    }

    pub fn ajazz_running() -> bool {
        process_names().iter().any(|n| super::is_ajazz(n))
    }

    /// UK (0x0809) and Irish (0x1809) layouts put the symbols in the same places.
    pub fn windows_layout_is_uk() -> bool {
        // SAFETY: no pointers involved.
        let id = unsafe { GetKeyboardLayout(0) } & 0xFFFF;
        id == 0x0809 || id == 0x1809
    }

    pub fn show_app_window(show: bool) {
        // SAFETY: NUL-terminated title; the handle is only used if it was found.
        unsafe {
            let h = FindWindowW(std::ptr::null(), wide(super::WINDOW_TITLE).as_ptr());
            if h.is_null() {
                return;
            }
            if !show {
                ShowWindow(h, 0);
                return;
            }
            ShowWindow(h, if IsIconic(h) != 0 { 9 } else { 5 });
            SetForegroundWindow(h);
        }
    }

    const RUN: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

    pub fn set_autostart(on: bool) -> bool {
        let mut c = Command::new("reg.exe");
        if on {
            let Ok(exe) = std::env::current_exe() else { return false };
            let v = format!("\\\"{}\\\" /minimized", exe.display());
            c.raw_arg(format!("add {RUN} /v FlashKeyboard /t REG_SZ /d \"{v}\" /f"));
        } else {
            c.raw_arg(format!("delete {RUN} /v FlashKeyboard /f"));
        }
        let ok = c.creation_flags(NO_WINDOW).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
        // Deleting something that isn't there is fine.
        ok || !on
    }

    pub fn run_powershell(script: &str) -> String {
        let utf16: Vec<u8> = script.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
        Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-EncodedCommand"])
            .arg(crate::store::base64(&utf16))
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(NO_WINDOW)
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default()
    }

    pub fn pick_picture() -> Option<std::path::PathBuf> {
        rfd::FileDialog::new()
            .set_title("Choose a picture or GIF")
            .add_filter("Pictures and GIFs", &["gif", "png", "jpg", "jpeg", "bmp", "webp"])
            .pick_file()
    }
    pub fn pick_import() -> Option<std::path::PathBuf> {
        rfd::FileDialog::new().set_title("Import profiles").add_filter("Flash Keyboard profiles", &["flashkeyboard"]).pick_file()
    }
    pub fn pick_export() -> Option<std::path::PathBuf> {
        rfd::FileDialog::new()
            .set_title("Export profiles")
            .set_file_name("My profiles.flashkeyboard")
            .add_filter("Flash Keyboard profiles", &["flashkeyboard"])
            .save_file()
    }
}

#[cfg(windows)]
pub use win::*;

#[cfg(not(windows))]
mod other {
    use std::path::PathBuf;
    pub fn ajazz_running() -> bool {
        false
    }
    pub fn windows_layout_is_uk() -> bool {
        true
    }
    pub fn set_autostart(_on: bool) -> bool {
        true
    }
    pub fn pick_picture() -> Option<PathBuf> {
        None
    }
    pub fn pick_import() -> Option<PathBuf> {
        None
    }
    pub fn pick_export() -> Option<PathBuf> {
        None
    }
}

#[cfg(not(windows))]
pub use other::*;

pub const WINDOW_TITLE: &str = "Flash Keyboard";

/// Ajazz's software runs as DeviceDriver.exe; the installer names its folder after the keyboard.
#[cfg_attr(not(windows), allow(dead_code))]
fn is_ajazz(exe: &str) -> bool {
    let n = exe.to_ascii_lowercase();
    n == "devicedriver.exe" || n.contains("ajazz") || (n.contains("ak820") && !n.contains("ak820-gui"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn spots_the_ajazz_software() {
        for n in ["DeviceDriver.exe", "AJAZZ Driver.exe", "AK820 Pro.exe"] {
            assert!(super::is_ajazz(n), "{n}");
        }
        for n in ["FlashKeyboard.exe", "ak820-gui.exe", "explorer.exe"] {
            assert!(!super::is_ajazz(n), "{n}");
        }
    }
}
