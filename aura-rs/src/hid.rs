//! HID device enumeration and 65-byte report I/O.
//!
//! Everything here mirrors what `hidapi` does on Windows: enumerate the HID
//! device interfaces, keep the ones whose vendor/product ID match, then write
//! output reports with `WriteFile` and read input reports with `ReadFile`.

#![allow(dead_code)]

use crate::ffi::*;
use std::ptr;

pub struct HidDevice {
    handle: HANDLE,
    pub path: String,
    pub vendor_id: u16,
    pub product_id: u16,
    pub product: String,
    pub manufacturer: String,
    pub serial: String,
    pub usage_page: u16,
    pub usage: u16,
    pub input_report_len: u16,
    pub output_report_len: u16,
    pub feature_report_len: u16,
}

impl Drop for HidDevice {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.handle);
        }
    }
}

fn string_prop(
    handle: HANDLE,
    f: unsafe extern "system" fn(HANDLE, *mut core::ffi::c_void, u32) -> i32,
) -> String {
    let mut buf = [0u16; 260];
    let ok = unsafe { f(handle, buf.as_mut_ptr() as *mut core::ffi::c_void, 520) };
    if ok != 0 {
        from_wide(&buf)
    } else {
        String::new()
    }
}

/// Enumerate every HID interface currently present.
pub fn enumerate() -> Vec<HidDevice> {
    let mut out = Vec::new();
    let mut guid = GUID::default();
    unsafe { HidD_GetHidGuid(&mut guid) };

    let set = unsafe {
        SetupDiGetClassDevsW(
            &guid,
            ptr::null(),
            ptr::null_mut(),
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        )
    };
    if set == INVALID_HANDLE_VALUE {
        return out;
    }

    let mut index = 0u32;
    loop {
        let mut did = SP_DEVICE_INTERFACE_DATA {
            cbSize: std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
            InterfaceClassGuid: GUID::default(),
            Flags: 0,
            Reserved: 0,
        };
        let ok = unsafe {
            SetupDiEnumDeviceInterfaces(set, ptr::null(), &guid, index, &mut did)
        };
        if ok == 0 {
            if unsafe { GetLastError() } == ERROR_NO_MORE_ITEMS {
                break;
            }
            index += 1;
            continue;
        }
        index += 1;

        // SP_DEVICE_INTERFACE_DETAIL_DATA_W: DWORD cbSize + WCHAR DevicePath[1]
        // cbSize is 8 on 64-bit due to pointer alignment, 6 on 32-bit.
        let cb_size: u32 = if cfg!(target_pointer_width = "64") { 8 } else { 6 };
        let mut detail = vec![0u8; 2048];
        unsafe {
            *(detail.as_mut_ptr() as *mut u32) = cb_size;
        }
        let mut required = 0u32;
        let ok = unsafe {
            SetupDiGetDeviceInterfaceDetailW(
                set,
                &did,
                detail.as_mut_ptr() as *mut core::ffi::c_void,
                detail.len() as u32,
                &mut required,
                ptr::null_mut(),
            )
        };
        if ok == 0 {
            continue;
        }
        // The path starts 4 bytes into the struct (after cbSize).
        let path_ptr = unsafe { detail.as_ptr().add(4) } as *const u16;
        let mut len = 0usize;
        while unsafe { *path_ptr.add(len) } != 0 && len < 1024 {
            len += 1;
        }
        let path_slice = unsafe { std::slice::from_raw_parts(path_ptr, len) };
        let path = String::from_utf16_lossy(path_slice);

        if let Some(dev) = open_info(path) {
            out.push(dev);
        }
    }
    unsafe { SetupDiDestroyDeviceInfoList(set) };
    out
}

fn open_info(path: String) -> Option<HidDevice> {
    let wpath = wide(&path);
    let handle = unsafe {
        CreateFileW(
            wpath.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            ptr::null_mut(),
            OPEN_EXISTING,
            0,
            ptr::null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return None;
    }

    let mut attrs = HIDD_ATTRIBUTES {
        Size: std::mem::size_of::<HIDD_ATTRIBUTES>() as u32,
        VendorID: 0,
        ProductID: 0,
        VersionNumber: 0,
    };
    if unsafe { HidD_GetAttributes(handle, &mut attrs) } == 0 {
        unsafe { CloseHandle(handle) };
        return None;
    }

    let mut caps = HIDP_CAPS::default();
    let mut preparsed: *mut core::ffi::c_void = ptr::null_mut();
    if unsafe { HidD_GetPreparsedData(handle, &mut preparsed) } != 0 {
        unsafe { HidP_GetCaps(preparsed, &mut caps) };
        unsafe { HidD_FreePreparsedData(preparsed) };
    }

    let dev = HidDevice {
        handle,
        path,
        vendor_id: attrs.VendorID,
        product_id: attrs.ProductID,
        product: string_prop(handle, HidD_GetProductString),
        manufacturer: string_prop(handle, HidD_GetManufacturerString),
        serial: string_prop(handle, HidD_GetSerialNumberString),
        usage_page: caps.UsagePage,
        usage: caps.Usage,
        input_report_len: caps.InputReportByteLength,
        output_report_len: caps.OutputReportByteLength,
        feature_report_len: caps.FeatureReportByteLength,
    };
    Some(dev)
}

impl HidDevice {
    /// Send one output report. `data` must be exactly `output_report_len` bytes,
    /// with the report ID in byte 0 (matching hidapi's numbered-report path).
    pub fn write(&self, data: &[u8]) -> std::io::Result<usize> {
        let mut written = 0u32;
        let ok = unsafe {
            WriteFile(
                self.handle,
                data.as_ptr(),
                data.len() as u32,
                &mut written,
                ptr::null_mut(),
            )
        };
        if ok == 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(written as usize)
    }

    /// Read one input report.
    pub fn read(&self, buf: &mut [u8]) -> std::io::Result<usize> {
        let mut read = 0u32;
        let ok = unsafe {
            ReadFile(
                self.handle,
                buf.as_mut_ptr(),
                buf.len() as u32,
                &mut read,
                ptr::null_mut(),
            )
        };
        if ok == 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(read as usize)
    }
}

