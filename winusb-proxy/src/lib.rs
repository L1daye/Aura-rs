//! WINUSB.DLL forwarding proxy used to capture the ASUS Aura HAL's USB traffic.
//!
//! The HAL (`Aac3572MbHal_x86.exe`) imports exactly five WinUSB entry points.
//! This DLL exports the same five names, forwards every call to the real
//! `%SystemRoot%\SysWOW64\winusb.dll`, and appends a hex dump of every USB
//! transfer to a log file so the vendor protocol can be reconstructed.
//!
//! Drop next to the HAL executable (its directory is searched first) and
//! restart the LightingService.

use std::ffi::c_void;
use std::sync::{Mutex, OnceLock};
use std::ptr;

type Bool = i32;
type Handle = *mut c_void;

type FnInit = unsafe extern "system" fn(Handle, *mut Handle) -> Bool;
type FnFree = unsafe extern "system" fn(Handle) -> Bool;
type FnQis = unsafe extern "system" fn(Handle, u8, *mut c_void) -> Bool;
type FnQp = unsafe extern "system" fn(Handle, u8, u8, *mut c_void) -> Bool;
type FnWp = unsafe extern "system" fn(Handle, u8, *mut u8, u32, *mut u32, *mut c_void) -> Bool;

struct Real {
    init: FnInit,
    free: FnFree,
    qis: FnQis,
    qp: FnQp,
    wp: FnWp,
}

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryW(name: *const u16) -> Handle;
    fn GetProcAddress(module: Handle, name: *const u8) -> *mut c_void;
    fn GetSystemDirectoryW(buf: *mut u16, len: u32) -> u32;
    fn CreateFileW(
        name: *const u16,
        access: u32,
        share: u32,
        sa: *mut c_void,
        disposition: u32,
        flags: u32,
        template: Handle,
    ) -> Handle;
    fn WriteFile(h: Handle, buf: *const u8, len: u32, written: *mut u32, ov: *mut c_void) -> Bool;
    fn GetTickCount() -> u32;
    fn GetCurrentProcessId() -> u32;
}

const FILE_APPEND_DATA: u32 = 0x0004;
const FILE_SHARE_READ: u32 = 0x0000_0001;
const FILE_SHARE_WRITE: u32 = 0x0000_0002;
const OPEN_ALWAYS: u32 = 4;
const FILE_ATTRIBUTE_NORMAL: u32 = 0x80;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Log path: next to the system temp, fixed so it is easy to find.
const LOG_PATH: &str = "C:\\aura-usb-capture.log";

fn log_handle() -> Option<Handle> {
    static H: OnceLock<usize> = OnceLock::new();
    let v = H.get_or_init(|| unsafe {
        let w = wide(LOG_PATH);
        CreateFileW(
            w.as_ptr(),
            FILE_APPEND_DATA,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            ptr::null_mut(),
            OPEN_ALWAYS,
            FILE_ATTRIBUTE_NORMAL,
            ptr::null_mut(),
        ) as usize
    });
    let h = *v as Handle;
    if h.is_null() || h as isize == -1 {
        None
    } else {
        Some(h)
    }
}

fn write_log(line: &str) {
    static LOCK: Mutex<()> = Mutex::new(());
    let _g = LOCK.lock();
    if let Some(h) = log_handle() {
        let mut written = 0u32;
        unsafe {
            WriteFile(
                h,
                line.as_ptr(),
                line.len() as u32,
                &mut written,
                ptr::null_mut(),
            );
        }
    }
}

fn hex(buf: *const u8, len: usize) -> String {
    let mut s = String::with_capacity(len * 3);
    for i in 0..len {
        let b = unsafe { *buf.add(i) };
        s.push_str(&format!("{:02X}", b));
    }
    s
}

fn real() -> Option<&'static Real> {
    static R: OnceLock<Option<Real>> = OnceLock::new();
    R.get_or_init(|| unsafe {
        let mut dir = [0u16; 260];
        let n = GetSystemDirectoryW(dir.as_mut_ptr(), dir.len() as u32);
        if n == 0 || n as usize >= dir.len() {
            return None;
        }
        let mut path: Vec<u16> = dir[..n as usize].to_vec();
        for c in "\\winusb.dll".encode_utf16() {
            path.push(c);
        }
        path.push(0);
        let m = LoadLibraryW(path.as_ptr());
        if m.is_null() {
            write_log(&format!(
                "[{}] FATAL: LoadLibraryW(winusb.dll) failed\n",
                GetCurrentProcessId()
            ));
            return None;
        }
        macro_rules! gp {
            ($name:literal, $t:ty) => {{
                let p = GetProcAddress(m, concat!($name, "\0").as_ptr());
                if p.is_null() {
                    write_log(&format!("[proxy] missing export {}\n", $name));
                    return None;
                }
                std::mem::transmute::<*mut c_void, $t>(p)
            }};
        }
        Some(Real {
            init: gp!("WinUsb_Initialize", FnInit),
            free: gp!("WinUsb_Free", FnFree),
            qis: gp!("WinUsb_QueryInterfaceSettings", FnQis),
            qp: gp!("WinUsb_QueryPipe", FnQp),
            wp: gp!("WinUsb_WritePipe", FnWp),
        })
    })
    .as_ref()
}

#[no_mangle]
pub extern "system" fn WinUsb_Initialize(dev: Handle, out: *mut Handle) -> Bool {
    let pid = unsafe { GetCurrentProcessId() };
    match real() {
        Some(r) => {
            let res = unsafe { (r.init)(dev, out) };
            let iface = if out.is_null() { 0usize } else { unsafe { *out as usize } };
            write_log(&format!(
                "[{}] INIT dev={:x} res={} iface={:x}\n",
                pid, dev as usize, res, iface
            ));
            res
        }
        None => 0,
    }
}

#[no_mangle]
pub extern "system" fn WinUsb_Free(iface: Handle) -> Bool {
    match real() {
        Some(r) => unsafe { (r.free)(iface) },
        None => 0,
    }
}

#[no_mangle]
pub extern "system" fn WinUsb_QueryInterfaceSettings(
    iface: Handle,
    alt: u8,
    desc: *mut c_void,
) -> Bool {
    let res = match real() {
        Some(r) => unsafe { (r.qis)(iface, alt, desc) },
        None => return 0,
    };
    // USB_INTERFACE_DESCRIPTOR: bLength,bDescriptorType,bInterfaceNumber,
    // bAlternateSetting,bNumEndpoints,bInterfaceClass,bInterfaceSubClass,bInterfaceProtocol
    let mut info = String::new();
    if !desc.is_null() {
        unsafe {
            let p = desc as *const u8;
            info = format!(
                " ifnum={} alt={} eps={} class={:#04x} sub={:#04x} proto={:#04x}",
                *p.add(2),
                *p.add(3),
                *p.add(4),
                *p.add(5),
                *p.add(6),
                *p.add(7)
            );
        }
    }
    write_log(&format!(
        "[{}] QIS iface={:x} alt={} res={}{}\n",
        unsafe { GetCurrentProcessId() },
        iface as usize,
        alt,
        res,
        info
    ));
    res
}

#[no_mangle]
pub extern "system" fn WinUsb_QueryPipe(
    iface: Handle,
    alt: u8,
    idx: u8,
    pipe: *mut c_void,
) -> Bool {
    let res = match real() {
        Some(r) => unsafe { (r.qp)(iface, alt, idx, pipe) },
        None => return 0,
    };
    // WINUSB_PIPE_INFORMATION: USBD_PIPE_TYPE PipeType; UCHAR PipeId; USHORT MaximumPacketSize;
    // USHORT MaximumTransferSize; (x86: pipe_type u32, pipe_id u8, max_pkt u16, ...)
    let mut info = String::new();
    if !pipe.is_null() {
        unsafe {
            let p = pipe as *const u8;
            let ptype = ptr::read_unaligned(p as *const u32);
            let pid = *p.add(4);
            let mps = ptr::read_unaligned(p.add(6) as *const u16);
            info = format!(" type={} pipe_id={:#04x} max_packet={}", ptype, pid, mps);
        }
    }
    write_log(&format!(
        "[{}] QPIPE iface={:x} alt={} idx={} res={}{}\n",
        unsafe { GetCurrentProcessId() },
        iface as usize,
        alt,
        idx,
        res,
        info
    ));
    res
}

#[no_mangle]
pub extern "system" fn WinUsb_WritePipe(
    iface: Handle,
    pipe_id: u8,
    buf: *mut u8,
    len: u32,
    transferred: *mut u32,
    ov: *mut c_void,
) -> Bool {
    let dump = if buf.is_null() {
        String::from("<null>")
    } else {
        hex(buf, (len as usize).min(512))
    };
    let res = match real() {
        Some(r) => unsafe { (r.wp)(iface, pipe_id, buf, len, transferred, ov) },
        None => return 0,
    };
    let xfer = if transferred.is_null() { 0 } else { unsafe { *transferred } };
    write_log(&format!(
        "[{}] {:08X} WRITE pipe={:#04x} len={} xfer={} res={} {}\n",
        unsafe { GetCurrentProcessId() },
        unsafe { GetTickCount() },
        pipe_id,
        len,
        xfer,
        res,
        dump
    ));
    res
}
