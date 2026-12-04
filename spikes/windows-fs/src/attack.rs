//! The attacker: a separate process that tries to move, delete or redirect what the probe holds.
//! It prints one line, `OK` or `ERR kind=.. raw=..`.

use std::ffi::{OsStr, OsString};
use std::fs::{self, OpenOptions};
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::util::{
    FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, SHARE_ALL, outcome, plain,
};

const FSCTL_SET_REPARSE_POINT: u32 = 0x0009_00A4;
const IO_REPARSE_TAG_MOUNT_POINT: u32 = 0xA000_0003;

pub fn attack_main(args: &[OsString]) {
    let op = args
        .first()
        .and_then(|a| a.to_str())
        .unwrap_or("")
        .to_owned();
    let a = PathBuf::from(args.get(1).cloned().unwrap_or_default());
    let b = PathBuf::from(args.get(2).cloned().unwrap_or_default());
    let result: io::Result<()> = match op.as_str() {
        "rename" => fs::rename(&a, &b),
        "remove_dir" => fs::remove_dir(&a),
        "remove_dir_all" => fs::remove_dir_all(&a),
        "remove_file" => fs::remove_file(&a),
        "write" => fs::write(&a, b"attacker"),
        "create_dir" => fs::create_dir(&a),
        "mklink_j" => mklink_junction(&a, &b),
        "set_junction" => {
            let access = args
                .get(3)
                .and_then(|s| s.to_str())
                .and_then(|s| u32::from_str_radix(s, 16).ok())
                .unwrap_or(0);
            set_junction(&a, &b, access)
        }
        other => Err(io::Error::other(format!("unknown attack {other}"))),
    };
    println!("{}", outcome(&result));
}

/// `cmd /c mklink /J link target`: the no-privilege way any user makes a junction.
pub fn mklink_junction(link: &Path, target: &Path) -> io::Result<()> {
    let out = Command::new("cmd")
        .arg("/c")
        .arg("mklink")
        .arg("/J")
        .arg(plain(link))
        .arg(plain(target))
        .output()?;
    if out.status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "mklink /J exit {:?}: {} {}",
            out.status.code(),
            String::from_utf8_lossy(&out.stdout).trim(),
            String::from_utf8_lossy(&out.stderr).trim()
        )))
    }
}

/// Turns an existing directory into a junction in place (FSCTL_SET_REPARSE_POINT), opening it
/// with the given access mask and every share flag.
fn set_junction(dir: &Path, target: &Path, access: u32) -> io::Result<()> {
    let f = OpenOptions::new()
        .access_mode(access)
        .share_mode(SHARE_ALL)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(dir)?;
    let buf = mount_point_buffer(&plain(target));
    let len = u32::try_from(buf.len()).map_err(io::Error::other)?;
    let mut returned = 0u32;
    // SAFETY: the handle is open for the call's duration; the input buffer is a complete
    // REPARSE_DATA_BUFFER of `len` bytes; there is no output buffer and no OVERLAPPED.
    // Unsafe code exists only in this spike's attacker, never in alz (decision-46).
    let ok = unsafe {
        windows_sys::Win32::System::IO::DeviceIoControl(
            f.as_raw_handle(),
            FSCTL_SET_REPARSE_POINT,
            buf.as_ptr().cast(),
            len,
            std::ptr::null_mut(),
            0,
            &mut returned,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

/// A REPARSE_DATA_BUFFER for a mount point (junction) to an absolute `C:\...` target.
fn mount_point_buffer(target: &Path) -> Vec<u8> {
    let subst: Vec<u16> = OsStr::new(r"\??\")
        .encode_wide()
        .chain(target.as_os_str().encode_wide())
        .collect();
    let print: Vec<u16> = target.as_os_str().encode_wide().collect();
    let subst_bytes = subst.len() * 2;
    let print_bytes = print.len() * 2;
    let path_buffer = subst_bytes + 2 + print_bytes + 2;
    let data_length = 8 + path_buffer;
    let mut b = Vec::with_capacity(8 + data_length);
    b.extend(IO_REPARSE_TAG_MOUNT_POINT.to_le_bytes());
    b.extend((data_length as u16).to_le_bytes());
    b.extend(0u16.to_le_bytes()); // Reserved
    b.extend(0u16.to_le_bytes()); // SubstituteNameOffset
    b.extend((subst_bytes as u16).to_le_bytes());
    b.extend(((subst_bytes + 2) as u16).to_le_bytes()); // PrintNameOffset
    b.extend((print_bytes as u16).to_le_bytes());
    subst.iter().for_each(|u| b.extend(u.to_le_bytes()));
    b.extend([0u8, 0]);
    print.iter().for_each(|u| b.extend(u.to_le_bytes()));
    b.extend([0u8, 0]);
    b
}
