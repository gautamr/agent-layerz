//! Fact 7: the environment a Rust program sees, per shell.

use std::ffi::OsString;

use crate::util::report;

const KEYS: [&str; 14] = [
    "HOME",
    "USERPROFILE",
    "LOCALAPPDATA",
    "APPDATA",
    "XDG_CACHE_HOME",
    "XDG_STATE_HOME",
    "XDG_CONFIG_HOME",
    "XDG_DATA_HOME",
    "TEMP",
    "TMP",
    "HOMEDRIVE",
    "HOMEPATH",
    "MSYSTEM",
    "SHELL",
];

fn dump(shell: &str) {
    for k in KEYS {
        report(
            &format!("7.{shell}"),
            k,
            format!("{:?}", std::env::var_os(k)),
        );
    }
    report(
        &format!("7.{shell}"),
        "std::env::home_dir()",
        format!("{:?}", std::env::home_dir()),
    );
    report(
        &format!("7.{shell}"),
        "std::env::temp_dir()",
        format!("{:?}", std::env::temp_dir()),
    );
}

/// `env <shell-label>`: run from each workflow shell.
pub fn env_main(args: &[OsString]) {
    let shell = args
        .first()
        .and_then(|a| a.to_str())
        .unwrap_or("unknown")
        .to_owned();
    dump(&shell);
}

pub fn fact7_here() {
    dump("probe-all");
}
