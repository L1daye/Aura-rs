//! aura — one executable for both the control surface and the CLI.
//!
//! No arguments: hide the console and open the window.
//! Any argument: behave exactly like the `aura-rs` command line tool.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();

    // --tray is what autostart uses: same app as a double-click, but it comes
    // up hidden with only the tray icon showing.
    let tray_start = args.first().map(|a| a.as_str()) == Some("--tray");
    if args.is_empty() || tray_start {
        hide_console();
        free_console_if_owned();
        if tray_start {
            aura_rs::gui::START_HIDDEN.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        if already_running().is_some() {
            // Ask the running instance to come forward instead of starting a
            // second streaming loop. Falls back to a notice if it is not there.
            if !signal_existing() {
                message_box(
                    "aura-rs 已在运行",
                    "已经有一个 aura-rs 在运行，但没能把它叫到前台。\n请从托盘菜单选择「显示窗口」。",
                );
            }
            return;
        }
        // The strip is driven from here once the window stops being repainted.
        // Tell any boot daemon that this session drives the strip now.
        aura_rs::ffi::claim_session_driver();
        aura_rs::cli::start_stream();
        if let Err(e) = aura_rs::gui::launch() {
            // Nothing to write to once the console is hidden.
            let _ = e;
        }
        return;
    }

    // A daemon launched from the Run key or a task would otherwise sit in a
    // console window. Started from a terminal the console belongs to the
    // shell and hide_console() leaves it alone.
    if args.first().map(|a| a.as_str()) == Some("daemon") {
        hide_console();
        free_console_if_owned();
        // Tells a later GUI that this process already drives the LEDs.
        aura_rs::ffi::claim_stream_owner();
    }

    if aura_rs::cli::entry() != 0 {
        std::process::exit(1);
    }
}

/// A GUI launch from Explorer should not leave a console window behind.
///
/// The console is only hidden when this process owns it. Started from an
/// existing terminal the window belongs to the shell, and hiding it would take
/// the user's terminal with it.
#[cfg(windows)]
fn hide_console() {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetConsoleWindow() -> *mut core::ffi::c_void;
        fn GetConsoleProcessList(list: *mut u32, count: u32) -> u32;
    }
    #[link(name = "user32")]
    extern "system" {
        fn ShowWindow(hwnd: *mut core::ffi::c_void, cmd: i32) -> i32;
    }
    const SW_HIDE: i32 = 0;
    unsafe {
        let mut list = [0u32; 4];
        let attached = GetConsoleProcessList(list.as_mut_ptr(), list.len() as u32);
        if attached > 1 {
            return;
        }
        let hwnd = GetConsoleWindow();
        if !hwnd.is_null() {
            ShowWindow(hwnd, SW_HIDE);
        }
    }
}

/// Drop the console process entirely once nothing needs it.
///
/// Hiding the window leaves conhost running with about 27 MB; freeing the
/// console lets Windows retire it. Only done when this process owns the
/// console — started from a terminal it belongs to the shell.
#[cfg(windows)]
fn free_console_if_owned() {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetConsoleProcessList(list: *mut u32, count: u32) -> u32;
        fn FreeConsole() -> i32;
    }
    unsafe {
        let mut list = [0u32; 4];
        let attached = GetConsoleProcessList(list.as_mut_ptr(), list.len() as u32);
        if attached <= 1 {
            FreeConsole();
        }
    }
}

#[cfg(not(windows))]
fn free_console_if_owned() {}

#[cfg(not(windows))]
fn hide_console() {}

/// Named mutex so a second double-click cannot start a second streaming loop.
#[cfg(windows)]
fn already_running() -> Option<()> {
    #[link(name = "kernel32")]
    extern "system" {
        fn CreateMutexW(sa: *mut core::ffi::c_void, owner: i32, name: *const u16) -> *mut core::ffi::c_void;
        fn GetLastError() -> u32;
    }
    const ERROR_ALREADY_EXISTS: u32 = 183;
    let name: Vec<u16> = "Local\\aura-rs-gui\0".encode_utf16().collect();
    let handle = unsafe { CreateMutexW(std::ptr::null_mut(), 0, name.as_ptr()) };
    if handle.is_null() {
        return None;
    }
    // The handle stays open for the process lifetime, which is what holds the name.
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        Some(())
    } else {
        None
    }
}

#[cfg(not(windows))]
fn already_running() -> Option<()> {
    None
}

#[cfg(windows)]
fn message_box(caption: &str, text: &str) {
    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(
            hwnd: *mut core::ffi::c_void,
            text: *const u16,
            caption: *const u16,
            kind: u32,
        ) -> i32;
    }
    const MB_OK: u32 = 0x0;
    const MB_ICONINFORMATION: u32 = 0x40;
    let t: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let c: Vec<u16> = caption.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        MessageBoxW(std::ptr::null_mut(), t.as_ptr(), c.as_ptr(), MB_OK | MB_ICONINFORMATION);
    }
}

#[cfg(not(windows))]
fn message_box(_caption: &str, _text: &str) {}


/// Signal the running instance to show its window.
#[cfg(windows)]
fn signal_existing() -> bool {
    #[link(name = "kernel32")]
    extern "system" {
        fn OpenEventW(access: u32, inherit: i32, name: *const u16) -> *mut core::ffi::c_void;
        fn SetEvent(h: *mut core::ffi::c_void) -> i32;
        fn CloseHandle(h: *mut core::ffi::c_void) -> i32;
    }
    const EVENT_MODIFY_STATE: u32 = 0x0002;
    let name: Vec<u16> = "Local\\aura-rs-show\0".encode_utf16().collect();
    unsafe {
        let h = OpenEventW(EVENT_MODIFY_STATE, 0, name.as_ptr());
        if h.is_null() {
            return false;
        }
        let ok = SetEvent(h) != 0;
        CloseHandle(h);
        ok
    }
}

#[cfg(not(windows))]
fn signal_existing() -> bool {
    false
}
