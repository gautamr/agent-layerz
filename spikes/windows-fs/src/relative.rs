//! What cap-primitives does for a relative open: NtCreateFile with RootDirectory set to a held
//! directory handle. Probe-only FFI, to answer whether the cap-primitives fallback of decision-46
//! would close the in-place junction gap (fact 1d). alz never does this.

use std::fs::File;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

use windows_sys::Wdk::Foundation::OBJECT_ATTRIBUTES;
use windows_sys::Wdk::Storage::FileSystem::NtCreateFile;
use windows_sys::Win32::Foundation::UNICODE_STRING;
use windows_sys::Win32::System::IO::IO_STATUS_BLOCK;

const GENERIC_WRITE: u32 = 0x4000_0000;
const SYNCHRONIZE: u32 = 0x0010_0000;
const FILE_ATTRIBUTE_NORMAL: u32 = 0x80;
const FILE_CREATE: u32 = 2;
const FILE_SYNCHRONOUS_IO_NONALERT: u32 = 0x20;
const FILE_NON_DIRECTORY_FILE: u32 = 0x40;
const FILE_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
const OBJ_CASE_INSENSITIVE: u32 = 0x40;

/// Creates `name` relative to `dir`; returns the NTSTATUS as hex text.
pub fn create_relative(dir: &File, name: &str) -> String {
    let mut wide: Vec<u16> = std::ffi::OsStr::new(name).encode_wide().collect();
    let bytes = u16::try_from(wide.len() * 2).unwrap_or(0);
    let us = UNICODE_STRING {
        Length: bytes,
        MaximumLength: bytes,
        Buffer: wide.as_mut_ptr(),
    };
    let attrs = OBJECT_ATTRIBUTES {
        Length: u32::try_from(size_of::<OBJECT_ATTRIBUTES>()).unwrap_or(0),
        RootDirectory: dir.as_raw_handle(),
        ObjectName: &us,
        Attributes: OBJ_CASE_INSENSITIVE,
        SecurityDescriptor: std::ptr::null(),
        SecurityQualityOfService: std::ptr::null(),
    };
    let mut handle = std::ptr::null_mut();
    let mut iosb = IO_STATUS_BLOCK::default();
    // SAFETY: every pointer refers to a live local for the call's duration; on success the
    // returned handle is owned here and closed by OwnedHandle. Probe-only FFI.
    let status = unsafe {
        NtCreateFile(
            &mut handle,
            GENERIC_WRITE | SYNCHRONIZE,
            &attrs,
            &mut iosb,
            std::ptr::null(),
            FILE_ATTRIBUTE_NORMAL,
            0,
            FILE_CREATE,
            FILE_SYNCHRONOUS_IO_NONALERT | FILE_NON_DIRECTORY_FILE | FILE_OPEN_REPARSE_POINT,
            std::ptr::null(),
            0,
        )
    };
    if status >= 0 {
        // SAFETY: NtCreateFile succeeded, so `handle` is a valid handle nobody else owns.
        drop(unsafe { OwnedHandle::from_raw_handle(handle) });
    }
    format!("NTSTATUS 0x{:08X}", status as u32)
}
