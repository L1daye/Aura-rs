//! Minimal Win32 FFI surface needed to talk to the ASUS Aura HID controller.
//! Hand-declared so the crate stays dependency-free and the ABI is explicit.

#![allow(non_snake_case, non_camel_case_types, dead_code)]

use core::ffi::c_void;

pub type HANDLE = *mut c_void;
pub type BOOL = i32;
pub type DWORD = u32;
pub type UINT = u32;
pub type ULONG = u32;
pub type USHORT = u16;
pub type UCHAR = u8;
pub type WCHAR = u16;
pub type LPCWSTR = *const u16;
pub type LPWSTR = *mut u16;

pub const FILE_SHARE_READ: DWORD = 0x0000_0001;
pub const FILE_SHARE_WRITE: DWORD = 0x0000_0002;
pub const OPEN_EXISTING: DWORD = 3;
pub const GENERIC_READ: DWORD = 0x8000_0000;
pub const GENERIC_WRITE: DWORD = 0x4000_0000;
pub const FILE_FLAG_OVERLAPPED: DWORD = 0x4000_0000;
pub const INVALID_HANDLE_VALUE: HANDLE = -1isize as HANDLE;

pub const DIGCF_PRESENT: DWORD = 0x0000_0002;
pub const DIGCF_DEVICEINTERFACE: DWORD = 0x0000_0010;

pub const ERROR_NO_MORE_ITEMS: DWORD = 259;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct GUID {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl GUID {
    pub const fn new(d1: u32, d2: u16, d3: u16, d4: [u8; 8]) -> Self {
        GUID { data1: d1, data2: d2, data3: d3, data4: d4 }
    }
}

/// GUID_DEVINTERFACE_HID = {4D1E55B2-F16F-11CF-88CB-001111000030}
pub const GUID_DEVINTERFACE_HID: GUID =
    GUID::new(0x4D1E_55B2, 0xF16F, 0x11CF, [0x88, 0xCB, 0x00, 0x11, 0x11, 0x00, 0x00, 0x30]);

#[repr(C)]
pub struct SP_DEVICE_INTERFACE_DATA {
    pub cbSize: DWORD,
    pub InterfaceClassGuid: GUID,
    pub Flags: DWORD,
    pub Reserved: usize,
}

#[repr(C)]
pub struct HIDD_ATTRIBUTES {
    pub Size: ULONG,
    pub VendorID: USHORT,
    pub ProductID: USHORT,
    pub VersionNumber: USHORT,
}

#[repr(C)]
#[derive(Default)]
pub struct HIDP_CAPS {
    pub Usage: USHORT,
    pub UsagePage: USHORT,
    pub InputReportByteLength: USHORT,
    pub OutputReportByteLength: USHORT,
    pub FeatureReportByteLength: USHORT,
    pub Reserved: [USHORT; 17],
    pub NumberLinkCollectionNodes: USHORT,
    pub NumberInputButtonCaps: USHORT,
    pub NumberInputValueCaps: USHORT,
    pub NumberInputDataIndices: USHORT,
    pub NumberOutputButtonCaps: USHORT,
    pub NumberOutputValueCaps: USHORT,
    pub NumberOutputDataIndices: USHORT,
    pub NumberFeatureButtonCaps: USHORT,
    pub NumberFeatureValueCaps: USHORT,
    pub NumberFeatureDataIndices: USHORT,
}

#[link(name = "setupapi")]
extern "system" {
    pub fn SetupDiGetClassDevsW(
        ClassGuid: *const GUID,
        Enumerator: LPCWSTR,
        hwndParent: HANDLE,
        Flags: DWORD,
    ) -> HANDLE;
    pub fn SetupDiEnumDeviceInterfaces(
        DeviceInfoSet: HANDLE,
        DeviceInfoData: *const c_void,
        InterfaceClassGuid: *const GUID,
        MemberIndex: DWORD,
        DeviceInterfaceData: *mut SP_DEVICE_INTERFACE_DATA,
    ) -> BOOL;
    pub fn SetupDiGetDeviceInterfaceDetailW(
        DeviceInfoSet: HANDLE,
        DeviceInterfaceData: *const SP_DEVICE_INTERFACE_DATA,
        DeviceInterfaceDetailData: *mut c_void,
        DeviceInterfaceDetailDataSize: DWORD,
        RequiredSize: *mut DWORD,
        DeviceInfoData: *mut c_void,
    ) -> BOOL;
    pub fn SetupDiDestroyDeviceInfoList(DeviceInfoSet: HANDLE) -> BOOL;
}

#[link(name = "hid")]
extern "system" {
    pub fn HidD_GetHidGuid(HidGuid: *mut GUID);
    pub fn HidD_GetAttributes(HidDeviceObject: HANDLE, Attributes: *mut HIDD_ATTRIBUTES) -> BOOL;
    pub fn HidD_GetPreparsedData(HidDeviceObject: HANDLE, PreparsedData: *mut *mut c_void) -> BOOL;
    pub fn HidD_FreePreparsedData(PreparsedData: *mut c_void) -> BOOL;
    pub fn HidP_GetCaps(PreparsedData: *mut c_void, Capabilities: *mut HIDP_CAPS) -> i32;
    pub fn HidD_GetProductString(HidDeviceObject: HANDLE, Buffer: *mut c_void, BufferLength: ULONG)
        -> BOOL;
    pub fn HidD_GetManufacturerString(
        HidDeviceObject: HANDLE,
        Buffer: *mut c_void,
        BufferLength: ULONG,
    ) -> BOOL;
    pub fn HidD_GetSerialNumberString(
        HidDeviceObject: HANDLE,
        Buffer: *mut c_void,
        BufferLength: ULONG,
    ) -> BOOL;
}

/// Read a REG_SZ value. Used for the SMBIOS strings Windows already
/// parsed, so the GUI can name the board without pulling in WMI.
pub fn registry_string(subkey: &str, value: &str) -> Option<String> {
    const HKEY_LOCAL_MACHINE: usize = 0x8000_0002;
    registry_string_at(HKEY_LOCAL_MACHINE, subkey, value)
}

/// The current user's hive. The autostart Run key lives under HKCU, so reading
/// it through [registry_string] (HKLM) always came back empty — which silently
/// pushed every autostart install down to the slower Startup-folder tier.
fn registry_string_current_user(subkey: &str, value: &str) -> Option<String> {
    const HKEY_CURRENT_USER: usize = 0x8000_0001;
    registry_string_at(HKEY_CURRENT_USER, subkey, value)
}

fn registry_string_at(root: usize, subkey: &str, value: &str) -> Option<String> {
    #[link(name = "advapi32")]
    extern "system" {
        fn RegGetValueW(
            hkey: usize,
            subkey: *const u16,
            value: *const u16,
            flags: u32,
            ty: *mut u32,
            data: *mut core::ffi::c_void,
            cb: *mut u32,
        ) -> i32;
    }
    const RRF_RT_REG_SZ: u32 = 0x0000_0002;

    let sk = wide(subkey);
    let v = wide(value);
    let mut buf = [0u16; 512];
    let mut cb = (buf.len() * 2) as u32;
    let rc = unsafe {
        RegGetValueW(
            root,
            sk.as_ptr(),
            v.as_ptr(),
            RRF_RT_REG_SZ,
            core::ptr::null_mut(),
            buf.as_mut_ptr() as *mut core::ffi::c_void,
            &mut cb,
        )
    };
    if rc != 0 {
        return None;
    }
    let s = from_wide(&buf);
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN_VALUE: &str = "aura-rs";
const TASK_NAME: &str = "aura-rs";

/// Last failure reason, so callers can show something better than "failed".
pub static AUTOSTART_ERROR: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

fn note(msg: String) {
    if let Ok(mut g) = AUTOSTART_ERROR.lock() {
        match g.as_mut() {
            Some(prev) => {
                prev.push_str("；");
                prev.push_str(&msg);
            }
            None => *g = Some(msg.clone()),
        }
    }
    // Also keep a durable record next to the executable, so a failed attempt
    // can be diagnosed without reproducing it.
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let line = format!("{} {msg}\r\n", now_stamp());
            let _ = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(dir.join("aura-autostart.log"))
                .and_then(|mut f| std::io::Write::write_all(&mut f, line.as_bytes()));
        }
    }
}

fn now_stamp() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("[{secs}]")
}

#[link(name = "advapi32")]
extern "system" {
    fn RegSetKeyValueW(
        hkey: usize,
        subkey: *const u16,
        value: *const u16,
        ty: u32,
        data: *const core::ffi::c_void,
        cb: u32,
    ) -> i32;
    fn RegDeleteKeyValueW(hkey: usize, subkey: *const u16, value: *const u16) -> i32;
}

fn run_key_present() -> bool {
    registry_string_current_user(RUN_KEY, RUN_VALUE).is_some()
}

fn run_key_write() -> bool {
    const HKEY_CURRENT_USER: usize = 0x8000_0001;
    const REG_SZ: u32 = 1;
    let wscript = std::env::var("SystemRoot")
        .map(|r| format!("{r}\\System32\\wscript.exe"))
        .unwrap_or_else(|_| "wscript.exe".to_string());
    let vbs = launcher_vbs()
        .map(|p| p.display().to_string())
        .unwrap_or_default();
    // Through the shim, so the app gets no console window.
    let cmd = wide(&format!("\"{wscript}\" \"{vbs}\""));
    let sk = wide(RUN_KEY);
    let v = wide(RUN_VALUE);
    let cb = (cmd.len() * 2) as u32;
    let rc = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            sk.as_ptr(),
            v.as_ptr(),
            REG_SZ,
            cmd.as_ptr() as *const core::ffi::c_void,
            cb,
        )
    };
    if rc != 0 && rc != 5 {
        note(format!("RegSetKeyValueW rc={rc}"));
    } else if rc == 5 {
        note("RegSetKeyValueW 拒绝访问(5)".to_string());
    }
    rc == 0
}

fn run_key_delete() -> bool {
    const HKEY_CURRENT_USER: usize = 0x8000_0001;
    let sk = wide(RUN_KEY);
    let v = wide(RUN_VALUE);
    unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, sk.as_ptr(), v.as_ptr()) == 0 }
}

fn schtasks(args: &[&str]) -> bool {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    std::process::Command::new("schtasks")
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map(|s| {
            if !s.success() {
                note(format!("schtasks {:?} 退出码 {:?}", args.first(), s.code()));
            }
            s.success()
        })
        .unwrap_or_else(|e| {
            note(format!("schtasks 启动失败: {e}"));
            false
        })
}

fn task_present() -> bool {
    schtasks(&["/Query", "/TN", TASK_NAME])
}

const BOOT_TASK: &str = "aura-rs-boot";

#[link(name = "kernel32")]
extern "system" {
    fn CreateMutexW(sa: *mut core::ffi::c_void, owner: i32, name: *const u16) -> HANDLE;
    fn OpenMutexW(access: u32, inherit: i32, name: *const u16) -> HANDLE;
}

#[repr(C)]
struct SecurityAttributes {
    n_length: u32,
    descriptor: *mut core::ffi::c_void,
    inherit: i32,
}

#[link(name = "advapi32")]
extern "system" {
    fn ConvertStringSecurityDescriptorToSecurityDescriptorW(
        sddl: *const u16,
        revision: u32,
        out: *mut *mut core::ffi::c_void,
        size: *mut u32,
    ) -> i32;
}

/// Take ownership of the LED stream for this process's lifetime.
///
/// The handle is deliberately leaked: closing it would release the name, and
/// the name is what tells a later GUI that a boot-time daemon already drives
/// the lights. `Global\` so it works across sessions, and the DACL has to let
/// an ordinary user *open* it — an object created by SYSTEM is otherwise
/// invisible to the desktop session, and the GUI would stream on top of the
/// daemon and make the strip stutter.
pub fn claim_stream_owner() {
    claim_global_mutex("Global\\aura-rs-stream");
}

/// Marks that this desktop session drives the strip itself.
///
/// The boot daemon watches for it and stands down, so the two never interleave
/// once somebody logs in.
pub fn claim_session_driver() {
    claim_global_mutex("Global\\aura-rs-session");
}

pub fn session_driver_present() -> bool {
    const SYNCHRONIZE: u32 = 0x0010_0000;
    let name = wide("Global\\aura-rs-session");
    unsafe {
        let h = OpenMutexW(SYNCHRONIZE, 0, name.as_ptr());
        if h.is_null() {
            false
        } else {
            CloseHandle(h);
            true
        }
    }
}

fn claim_global_mutex(key: &str) {
    let name = wide(key);
    // D:(A;;GA;;;WD) — full access for Everyone.
    let sddl = wide("D:(A;;GA;;;WD)");
    unsafe {
        let mut sd: *mut core::ffi::c_void = core::ptr::null_mut();
        let mut size = 0u32;
        let ok = ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl.as_ptr(),
            1,
            &mut sd,
            &mut size,
        );
        let sa = SecurityAttributes {
            n_length: core::mem::size_of::<SecurityAttributes>() as u32,
            descriptor: if ok != 0 { sd } else { core::ptr::null_mut() },
            inherit: 0,
        };
        let h = CreateMutexW(
            if ok != 0 {
                &sa as *const _ as *mut core::ffi::c_void
            } else {
                core::ptr::null_mut()
            },
            0,
            name.as_ptr(),
        );
        if !h.is_null() {
            core::mem::forget(h);
        }
    }
}

/// True when another process (normally the boot daemon) already streams.
pub fn stream_owner_present() -> bool {
    const SYNCHRONIZE: u32 = 0x0010_0000;
    let name = wide("Global\\aura-rs-stream");
    unsafe {
        let h = OpenMutexW(SYNCHRONIZE, 0, name.as_ptr());
        if h.is_null() {
            false
        } else {
            CloseHandle(h);
            true
        }
    }
}

/// The daemon running as SYSTEM must be told where the user's defaults live.
fn user_defaults_path() -> String {
    std::env::var_os("LOCALAPPDATA")
        .map(|d| {
            let mut p = std::path::PathBuf::from(d);
            p.push("aura-rs");
            p.push("defaults.txt");
            p.display().to_string()
        })
        .unwrap_or_default()
}

/// Is the boot-time (pre-logon) task registered?
pub fn boot_start_present() -> bool {
    schtasks(&["/Query", "/TN", BOOT_TASK])
}

/// Register or remove the boot-time task.
///
/// `ONSTART` + `SYSTEM` is the only way to light the board before anyone logs
/// in. It needs elevation, so the UI reports the failure instead of retrying.
pub fn set_boot_start(enable: bool) -> bool {
    if let Ok(mut g) = AUTOSTART_ERROR.lock() {
        *g = None;
    }
    if enable {
        let exe = std::env::current_exe()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        let cfg = user_defaults_path();
        let tr = format!("\"{exe}\" daemon --config \"{cfg}\"");
        let ok = schtasks(&[
            "/Create",
            "/TN",
            BOOT_TASK,
            "/TR",
            &tr,
            "/SC",
            "ONSTART",
            "/RU",
            "SYSTEM",
            "/RL",
            "HIGHEST",
            "/F",
        ]);
        if !ok {
            note("创建开机任务失败（需要管理员权限）".to_string());
        }
        ok && boot_start_present()
    } else {
        schtasks(&["/Delete", "/TN", BOOT_TASK, "/F"]);
        !boot_start_present()
    }
}

/// `%APPDATA%\Microsoft\Windows\Start Menu\Programs\Startup\<name>`
fn startup_folder(name: &str) -> Option<std::path::PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    let mut p = std::path::PathBuf::from(appdata);
    p.push("Microsoft");
    p.push("Windows");
    p.push("Start Menu");
    p.push("Programs");
    p.push("Startup");
    p.push(name);
    Some(p)
}

/// `%LOCALAPPDATA%\aura-rs\launch.vbs` — the silent shim the Run key points at.
///
/// `wscript.exe` is a GUI-subsystem binary, so the app it starts gets no
/// console window at all. The Startup folder is only a fallback: Explorer runs
/// its entries long after logon (measured ~28 s), while the Run key fires
/// within a second or two.
fn launcher_vbs() -> Option<std::path::PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA")?;
    let mut p = std::path::PathBuf::from(local);
    p.push("aura-rs");
    p.push("launch.vbs");
    Some(p)
}

fn launcher_body() -> String {
    let exe = std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_default();
    let marker = std::env::var_os("LOCALAPPDATA")
        .map(|d| {
            let mut p = std::path::PathBuf::from(d);
            p.push("aura-rs");
            p.push("startup.txt");
            p.display().to_string()
        })
        .unwrap_or_default();
    // `--tray` starts the GUI with its window hidden: the tray icon is how the
    // user reaches it, and the GUI streams the lights just like the daemon.
    // 0 = hidden window, False = do not wait.
    format!(
        "Set s = CreateObject(\"WScript.Shell\")\r\n\
         On Error Resume Next\r\n\
         CreateObject(\"Scripting.FileSystemObject\").CreateTextFile(\"{marker}\", True).WriteLine \"launched \" & Now\r\n\
         s.Run \"\"\"{exe}\"\" --tray\", 0, False\r\n"
    )
}

fn launcher_write() -> bool {
    let Some(path) = launcher_vbs() else { return false };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    match std::fs::write(&path, launcher_body()) {
        Ok(()) => path.exists(),
        Err(e) => {
            note(format!("启动脚本写入失败: {e}"));
            false
        }
    }
}

/// Fallback tier: the same shim copied into the Startup folder.
fn startup_write() -> bool {
    let Some(path) = startup_folder("aura-rs.vbs") else { return false };
    let ok = match std::fs::write(&path, launcher_body()) {
        Ok(()) => path.exists(),
        Err(e) => {
            note(format!("启动文件夹写入失败: {e}"));
            false
        }
    };
    ok
}

fn startup_present() -> bool {
    ["aura-rs.vbs", "aura-rs.cmd"]
        .iter()
        .filter_map(|n| startup_folder(n))
        .any(|p| p.exists())
}

fn startup_remove() {
    for p in ["aura-rs.vbs", "aura-rs.cmd"]
        .iter()
        .filter_map(|n| startup_folder(n))
        .chain(launcher_vbs())
    {
        let _ = std::fs::remove_file(p);
    }
}

/// Which mechanism actually took, with the path, so the UI can prove it.
pub fn autostart_detail() -> String {
    if run_key_present() {
        return "注册表 Run 键（登录即启动）".to_string();
    }
    for name in ["aura-rs.vbs", "aura-rs.cmd"] {
        if let Some(p) = startup_folder(name) {
            if p.exists() {
                return format!("启动文件夹 {}", p.display());
            }
        }
    }
    if task_present() {
        return "计划任务 aura-rs".to_string();
    }
    "未启用".to_string()
}

/// Autostart state, whichever mechanism took.
pub fn autostart_enabled() -> bool {
    run_key_present() || startup_present() || task_present()
}

/// Register or remove autostart.
///
/// Three mechanisms because they need different rights: a script in the user's
/// Startup folder needs nothing, `HKCU\...\Run` needs nothing but can be
/// refused by policy, and a root-folder `ONLOGON` task needs elevation. Cheapest
/// first, first success wins, so the checkbox behaves the same whether the app
/// was double-clicked or launched from an elevated shell.
pub fn set_autostart(enable: bool) -> bool {
    if let Ok(mut g) = AUTOSTART_ERROR.lock() {
        *g = None;
    }
    if enable {
        // Run key first: it fires within a second or two of logon, where the
        // Startup folder is handled by Explorer much later (~28 s measured).
        let shim = launcher_write();
        if run_key_write() && run_key_present() {
            // Retire the older Startup-folder entries so the app cannot start
            // twice.
            for name in ["aura-rs.vbs", "aura-rs.cmd"] {
                if let Some(p) = startup_folder(name) {
                    let _ = std::fs::remove_file(p);
                }
            }
            return true;
        }
        if shim && startup_write() && startup_present() {
            return true;
        }
        if schtasks(&[
            "/Create",
            "/TN",
            TASK_NAME,
            "/TR",
            &format!(
                "\"{}\" daemon",
                std::env::current_exe()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default()
            ),
            "/SC",
            "ONLOGON",
            "/F",
        ]) && task_present()
        {
            return true;
        }
        false
    } else {
        startup_remove();
        run_key_delete();
        schtasks(&["/Delete", "/TN", TASK_NAME, "/F"]);
        !autostart_enabled()
    }
}

#[link(name = "winmm")]
extern "system" {
    /// Raise the system timer resolution; without this `Sleep(16)` overshoots
    /// to the default 15.6 ms tick and 60 fps silently becomes ~45 fps.
    pub fn timeBeginPeriod(period: u32) -> u32;
}

#[link(name = "kernel32")]
extern "system" {
    pub fn CreateFileW(
        lpFileName: LPCWSTR,
        dwDesiredAccess: DWORD,
        dwShareMode: DWORD,
        lpSecurityAttributes: *mut c_void,
        dwCreationDisposition: DWORD,
        dwFlagsAndAttributes: DWORD,
        hTemplateFile: HANDLE,
    ) -> HANDLE;
    pub fn CloseHandle(hObject: HANDLE) -> BOOL;
    pub fn WriteFile(
        hFile: HANDLE,
        lpBuffer: *const u8,
        nNumberOfBytesToWrite: DWORD,
        lpNumberOfBytesWritten: *mut DWORD,
        lpOverlapped: *mut c_void,
    ) -> BOOL;
    pub fn ReadFile(
        hFile: HANDLE,
        lpBuffer: *mut u8,
        nNumberOfBytesToRead: DWORD,
        lpNumberOfBytesRead: *mut DWORD,
        lpOverlapped: *mut c_void,
    ) -> BOOL;
    pub fn DeviceIoControl(
        hDevice: HANDLE,
        dwIoControlCode: DWORD,
        lpInBuffer: *mut c_void,
        nInBufferSize: DWORD,
        lpOutBuffer: *mut c_void,
        nOutBufferSize: DWORD,
        lpBytesReturned: *mut DWORD,
        lpOverlapped: *mut c_void,
    ) -> BOOL;
    pub fn GetLastError() -> DWORD;
    pub fn Sleep(dwMilliseconds: DWORD);
}

/// Convert a Rust string into a NUL-terminated UTF-16 buffer.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(core::iter::once(0)).collect()
}

/// Read a NUL-terminated UTF-16 buffer back into a String.
pub fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

