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
        fn LoadLibraryW(name: *const u16) -> *mut c_void;
        fn GetProcAddress(dll: *mut c_void, name: *const u8) -> *mut c_void;
    }
    #[link(name = "user32")]
    extern "system" {
        fn GetKeyboardLayout(thread: u32) -> usize;
        fn GetKeyboardLayoutList(n: i32, list: *mut usize) -> i32;
        fn GetForegroundWindow() -> *mut c_void;
        fn GetWindowThreadProcessId(h: *mut c_void, pid: *mut u32) -> u32;
        fn LoadKeyboardLayoutW(id: *const u16, flags: u32) -> usize;
        fn PostMessageW(h: *mut c_void, msg: u32, w: usize, l: isize) -> i32;
        fn FindWindowW(class: *const u16, title: *const u16) -> *mut c_void;
        fn ShowWindow(h: *mut c_void, cmd: i32) -> i32;
        fn IsIconic(h: *mut c_void) -> i32;
        fn IsWindowVisible(h: *mut c_void) -> i32;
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

    /// Maker and product numbers of every keyboard, mouse and similar device. Reads the list
    /// Windows already has: nothing is opened and nothing is sent to any device, so it can't
    /// hold up typing.
    pub fn devices() -> Option<Vec<(u16, u16)>> {
        #[repr(C)]
        #[derive(Clone, Copy)]
        struct RawDevice {
            handle: *mut c_void,
            kind: u32,
        }
        #[link(name = "user32")]
        extern "system" {
            fn GetRawInputDeviceList(list: *mut RawDevice, n: *mut u32, size: u32) -> u32;
            fn GetRawInputDeviceInfoW(h: *mut c_void, what: u32, data: *mut u16, len: *mut u32) -> u32;
        }
        const NAME: u32 = 0x2000_0007;
        let size = std::mem::size_of::<RawDevice>() as u32;
        let mut n = 0u32;
        // SAFETY: the first call only asks how many there are; the second gets a list that long.
        // Names are read into a buffer whose length is passed along.
        unsafe {
            if GetRawInputDeviceList(std::ptr::null_mut(), &mut n, size) != 0 {
                return None;
            }
            // Room for a few more, in case one is plugged in between the calls.
            n += 8;
            let mut list = vec![RawDevice { handle: std::ptr::null_mut(), kind: 0 }; n as usize];
            let got = GetRawInputDeviceList(list.as_mut_ptr(), &mut n, size);
            if got == u32::MAX {
                return None;
            }
            let mut name = [0u16; 512];
            let ids = list[..got as usize].iter().filter_map(|d| {
                let mut len = name.len() as u32;
                let k = GetRawInputDeviceInfoW(d.handle, NAME, name.as_mut_ptr(), &mut len);
                let k = if k == u32::MAX { 0 } else { (k as usize).min(name.len()) };
                super::device_ids(&String::from_utf16_lossy(&name[..k]))
            });
            Some(ids.collect())
        }
    }

    pub fn app_window_visible() -> bool {
        // SAFETY: a NUL-terminated title; a null handle is allowed.
        unsafe { IsWindowVisible(FindWindowW(std::ptr::null(), wide(super::WINDOW_TITLE).as_ptr())) != 0 }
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

    fn layouts() -> Vec<usize> {
        let mut list = [0usize; 64];
        // SAFETY: the list is as long as it says it is.
        let n = unsafe { GetKeyboardLayoutList(64, list.as_mut_ptr()) }.clamp(0, 64) as usize;
        list[..n].to_vec()
    }

    /// `InstallLayoutOrTip` or `SetDefaultLayoutOrTip` from input.dll, Windows' own functions
    /// for adding a keyboard layout and making it the default.
    fn input_dll(function: &std::ffi::CStr, tip: &str) -> bool {
        // SAFETY: both functions take a NUL-terminated wide string and flags, and return a BOOL.
        unsafe {
            let dll = LoadLibraryW(wide("input.dll").as_ptr());
            if dll.is_null() {
                return false;
            }
            let f = GetProcAddress(dll, function.as_ptr().cast());
            if f.is_null() {
                return false;
            }
            let f: extern "system" fn(*const u16, u32) -> i32 = std::mem::transmute(f);
            f(wide(tip).as_ptr(), 0) != 0
        }
    }

    /// Make Windows type with the UK or US layout, adding it if it isn't installed.
    /// Other layouts are left alone, so it can be changed back in Windows too.
    pub fn set_windows_layout(uk: bool) -> Result<(), String> {
        let id: usize = if uk { 0x0809 } else { 0x0409 };
        let find = || layouts().into_iter().find(|h| h >> 16 & 0xFFFF == id);
        let mut tried = Vec::new();
        let have = find();
        // Add it under the language already in use, so Windows itself stays in that language.
        // SAFETY: no pointers involved.
        let lang = have.unwrap_or_else(|| unsafe { GetKeyboardLayout(0) }) & 0xFFFF;
        let tip = format!("{lang:04x}:{id:08x}");
        if have.is_none() && !input_dll(c"InstallLayoutOrTip", &tip) {
            tried.push("add".to_string());
        }
        if !input_dll(c"SetDefaultLayoutOrTip", &tip) {
            tried.push("default".to_string());
        }
        if !tried.is_empty() {
            // The other way in: Windows' language commands.
            let (_, e) = powershell(&super::LAYOUT_SCRIPT.replace("TIP", &tip));
            if e.is_empty() {
                tried.clear();
            } else {
                tried.push(e);
            }
        }
        // A layout that was just added takes a moment to load.
        for n in 0..20 {
            if let Some(h) = find() {
                // Ask every open window to switch (WM_INPUTLANGCHANGEREQUEST).
                // SAFETY: a broadcast message carrying a valid layout handle.
                unsafe { PostMessageW(0xFFFF as *mut c_void, 0x0050, 0, h as isize) };
                return if tried.is_empty() { Ok(()) } else { Err(format!("Changed for now, but Windows may go back after a restart. Reason: {}", tried.join(", "))) };
            }
            if n == 10 {
                // SAFETY: a NUL-terminated layout id; loads it for this sign-in.
                unsafe { LoadKeyboardLayoutW(wide(&format!("{id:08x}")).as_ptr(), 0x80) };
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        Err(format!("Windows wouldn't change the layout to {tip}. Reason: {}", if tried.is_empty() { "it didn't load".into() } else { tried.join(", ") }))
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
        powershell(script).0
    }

    /// Runs hidden. Returns what it printed and, if it failed, the reason in one line.
    fn powershell(script: &str) -> (String, String) {
        let utf16: Vec<u8> = script.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
        let out = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-EncodedCommand"])
            .arg(crate::store::base64(&utf16))
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(NO_WINDOW)
            .output();
        match out {
            Ok(o) => {
                let text = String::from_utf8_lossy(&o.stdout).into_owned();
                let e = if o.status.success() {
                    String::new()
                } else {
                    text.lines().find_map(|l| l.strip_prefix("ERROR ")).unwrap_or("PowerShell stopped").trim().to_string()
                };
                (text, e)
            }
            Err(e) => (String::new(), format!("PowerShell didn't start: {e}")),
        }
    }

    pub fn pick_picture() -> Option<std::path::PathBuf> {
        rfd::FileDialog::new()
            .set_title("Choose a picture or GIF")
            .add_filter("Pictures and GIFs", &["gif", "png", "jpg", "jpeg", "bmp", "webp"])
            .pick_file()
    }
    /// What to type in the Run box to open an app the user picks: its short name if Windows
    /// knows it by that (chrome, excel), otherwise its whole location.
    pub fn pick_app() -> Option<String> {
        let start = std::env::var("ProgramData").map(|d| format!(r"{d}\Microsoft\Windows\Start Menu\Programs")).unwrap_or_default();
        let f = rfd::FileDialog::new().set_title("Choose an app").set_directory(start).add_filter("Apps", &["exe", "lnk"]).pick_file()?;
        let path = f.to_string_lossy().into_owned();
        let file = f.file_name()?.to_string_lossy().into_owned();
        Some(if app_path(&file).is_some_and(|p| p.eq_ignore_ascii_case(&path)) { file.trim_end_matches(".exe").to_string() } else { path })
    }

    /// Where Windows looks for an app typed by name.
    fn app_path(file: &str) -> Option<String> {
        #[link(name = "advapi32")]
        extern "system" {
            fn RegGetValueW(root: isize, key: *const u16, name: *const u16, flags: u32, kind: *mut u32, data: *mut u16, size: *mut u32) -> i32;
        }
        let key = wide(&format!(r"Software\Microsoft\Windows\CurrentVersion\App Paths\{file}"));
        // HKEY_CURRENT_USER, then HKEY_LOCAL_MACHINE.
        [0x8000_0001u32, 0x8000_0002].into_iter().find_map(|root| {
            let mut buf = [0u16; 1024];
            let mut size = std::mem::size_of_val(&buf) as u32;
            // SAFETY: NUL-terminated names, and a buffer whose size in bytes is passed along.
            // 2 = text values only; Windows ends the text with a NUL.
            let r = unsafe { RegGetValueW(root as i32 as isize, key.as_ptr(), std::ptr::null(), 2, std::ptr::null_mut(), buf.as_mut_ptr(), &mut size) };
            let end = buf.iter().position(|c| *c == 0)?;
            (r == 0 && end > 0).then(|| String::from_utf16_lossy(&buf[..end]).trim_matches('"').to_string())
        })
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
    pub fn devices() -> Option<Vec<(u16, u16)>> {
        None
    }
    pub fn app_window_visible() -> bool {
        true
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
    pub fn pick_app() -> Option<String> {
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

/// The numbers in a device name such as `HID#VID_0C45&PID_8009&MI_00#...` (USB) or
/// `HID#{...}_Dev_VID&020c45_PID&8009_REV...` (Bluetooth).
#[cfg_attr(not(windows), allow(dead_code))]
fn device_ids(name: &str) -> Option<(u16, u16)> {
    let name = name.to_ascii_uppercase();
    let number = |tag: &str| {
        let rest = name.split_once(tag)?.1.get(1..)?;
        let hex: String = rest.chars().take_while(char::is_ascii_hexdigit).collect();
        u16::from_str_radix(hex.get(hex.len().checked_sub(4)?..)?, 16).ok()
    };
    Some((number("VID")?, number("PID")?))
}

/// UK (0809) and Irish (1809) layouts put the symbols in the same places. The top half of a
/// handle is the layout; the bottom half is the language, used for the odd ones (Fxxx).
#[cfg_attr(not(windows), allow(dead_code))]
fn handle_is_uk(h: usize) -> bool {
    let (layout, lang) = (h >> 16 & 0xFFFF, h & 0xFFFF);
    let id = if layout == 0 || layout >= 0xF000 { lang } else { layout };
    id == 0x0809 || id == 0x1809
}

/// Adds the TIP layout (such as 0809:00000409, a US keyboard in British English) to the user's
/// first language unless it's there, and makes it the default.
#[cfg_attr(not(windows), allow(dead_code))]
const LAYOUT_SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop'
try {
  $list = Get-WinUserLanguageList
  if (-not ($list.InputMethodTips -contains 'TIP')) {
    $list[0].InputMethodTips.Add('TIP')
    Set-WinUserLanguageList $list -Force
  }
  Set-WinDefaultInputMethodOverride -InputTip 'TIP'
} catch { "ERROR $($_.Exception.Message -replace '\s+', ' ')"; exit 1 }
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
    fn device_names() {
        assert_eq!(super::device_ids(r"\\?\HID#VID_0C45&PID_8009&MI_00#8&1a2b&0&0000#{884b96c3}"), Some((0x0C45, 0x8009)));
        assert_eq!(super::device_ids(r"\\?\HID#VID_0c45&PID_fdfd&MI_03&Col01#8&1#{4d1e55b2}"), Some((0x0C45, 0xFDFD)));
        assert_eq!(super::device_ids(r"\\?\HID#{00001812-0000-1000-8000-00805f9b34fb}_Dev_VID&020c45_PID&8009_REV&0100#x"), Some((0x0C45, 0x8009)));
        for odd in ["", r"\\?\ROOT#RDP_KBD#0000", "VID", "VID_12&PID_3", "VID_ZZZZ&PID_0001"] {
            assert_eq!(super::device_ids(odd), None, "{odd}");
        }
    }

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
