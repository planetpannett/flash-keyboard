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
        fn GetKeyboardLayoutList(n: i32, list: *mut usize) -> i32;
        fn GetForegroundWindow() -> *mut c_void;
        fn GetWindowThreadProcessId(h: *mut c_void, pid: *mut u32) -> u32;
        fn PostMessageW(h: *mut c_void, msg: u32, w: usize, l: isize) -> i32;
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

    /// Seconds since anyone last typed or moved the mouse.
    pub fn idle_secs() -> u32 {
        #[repr(C)]
        struct LastInput {
            size: u32,
            time: u32,
        }
        #[link(name = "user32")]
        extern "system" {
            fn GetLastInputInfo(i: *mut LastInput) -> i32;
        }
        #[link(name = "kernel32")]
        extern "system" {
            fn GetTickCount() -> u32;
        }
        let mut i = LastInput { size: 8, time: 0 };
        // SAFETY: the struct has the size it says.
        unsafe {
            if GetLastInputInfo(&mut i) == 0 {
                return 0;
            }
            GetTickCount().wrapping_sub(i.time) / 1000
        }
    }

    pub fn ajazz_running() -> bool {
        process_names().iter().any(|n| super::is_ajazz(n))
    }

    /// The layout in use where the user is typing. A layout handle is (layout, language).
    pub fn windows_layout_is_uk() -> bool {
        // SAFETY: a null window or process id is allowed; nothing is written.
        let id = unsafe {
            let t = GetWindowThreadProcessId(GetForegroundWindow(), std::ptr::null_mut());
            match GetKeyboardLayout(t) {
                0 => GetKeyboardLayout(0),
                v => v,
            }
        };
        super::handle_is_uk(id)
    }

    /// Make Windows type with the UK or US layout, adding it if it isn't installed.
    /// Other layouts are left alone, so it can be changed back in Windows too.
    pub fn set_windows_layout(uk: bool) -> Result<(), String> {
        let want = if uk { "00000809" } else { "00000409" };
        let out = run_powershell(&super::LAYOUT_SCRIPT.replace("WANT", want));
        let tip = out.lines().rev().map(str::trim).find(|l| !l.is_empty()).unwrap_or("").to_string();
        let part = |s: &str| usize::from_str_radix(s, 16).ok();
        let Some((lang, layout)) = tip.split_once(':').and_then(|(a, b)| Some((part(a)?, part(b)?))) else {
            return Err("Windows wouldn't change the keyboard layout. You can change it in Windows Settings, under Language.".into());
        };
        let wanted = (layout & 0xFFFF) << 16 | lang & 0xFFFF;
        // A layout that was just added takes a moment to load.
        for _ in 0..25 {
            let mut list = [0usize; 64];
            // SAFETY: the list is as long as it says it is.
            let n = unsafe { GetKeyboardLayoutList(64, list.as_mut_ptr()) }.clamp(0, 64) as usize;
            if let Some(h) = list[..n].iter().find(|h| **h & 0xFFFF_FFFF == wanted) {
                // Ask every open window to switch (WM_INPUTLANGCHANGEREQUEST).
                // SAFETY: a broadcast message carrying a valid layout handle.
                unsafe { PostMessageW(0xFFFF as *mut c_void, 0x0050, 0, *h as isize) };
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        Err("Windows has the new layout, but isn't using it yet. Sign out of Windows and back in.".into())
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
    pub fn idle_secs() -> u32 {
        0
    }
    pub fn ajazz_running() -> bool {
        false
    }
    use std::sync::atomic::{AtomicBool, Ordering};
    static UK: AtomicBool = AtomicBool::new(true);
    pub fn windows_layout_is_uk() -> bool {
        UK.load(Ordering::Relaxed)
    }
    pub fn set_windows_layout(uk: bool) -> Result<(), String> {
        UK.store(uk, Ordering::Relaxed);
        Ok(())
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

/// UK (0809) and Irish (1809) layouts put the symbols in the same places. The top half of a
/// handle is the layout; the bottom half is the language, used for the odd ones (Fxxx).
#[cfg_attr(not(windows), allow(dead_code))]
fn handle_is_uk(h: usize) -> bool {
    let (layout, lang) = (h >> 16 & 0xFFFF, h & 0xFFFF);
    let id = if layout == 0 || layout >= 0xF000 { lang } else { layout };
    id == 0x0809 || id == 0x1809
}

/// Finds a WANT layout among the user's languages, or adds it to the first one, then makes it
/// the default. Prints its id, such as 0809:00000409 (US keyboard, British English).
#[cfg_attr(not(windows), allow(dead_code))]
const LAYOUT_SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop'
$list = Get-WinUserLanguageList
$tip = $null
foreach ($l in $list) { foreach ($t in $l.InputMethodTips) { if (-not $tip -and $t -match '^[0-9A-Fa-f]{4}:WANT$') { $tip = $t } } }
if (-not $tip) {
  $old = $list[0].InputMethodTips | Where-Object { $_ -match '^[0-9A-Fa-f]{4}:[0-9A-Fa-f]{8}$' } | Select-Object -First 1
  $lang = if ($old) { $old.Split(':')[0] } else { '0809' }
  $tip = $lang + ':WANT'
  $list[0].InputMethodTips.Add($tip)
  Set-WinUserLanguageList $list -Force
}
Set-WinDefaultInputMethodOverride -InputTip $tip
$tip
"#;

/// Ajazz's software runs as DeviceDriver.exe; the installer names its folder after the keyboard.
#[cfg_attr(not(windows), allow(dead_code))]
fn is_ajazz(exe: &str) -> bool {
    let n = exe.to_ascii_lowercase();
    n == "devicedriver.exe" || n.contains("ajazz") || (n.contains("ak820") && !n.contains("ak820-gui"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn layout_handles() {
        assert!(super::handle_is_uk(0x0809_0809));
        assert!(!super::handle_is_uk(0x0409_0809), "US keyboard, British English");
        assert!(super::handle_is_uk(0x0809_0409), "UK keyboard, American English");
        assert!(super::handle_is_uk(0xF0AB_0809));
        assert!(!super::handle_is_uk(0x0409_0409));
    }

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
