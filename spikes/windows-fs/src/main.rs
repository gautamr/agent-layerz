//! TASK-175.4 probe: Windows file-system and process facts for decision-46 phase 2.
//!
//! `windows-fs-probe all` runs every fact and prints one line per observation:
//! `FACT <id> | <what> | <result>`. The other subcommands are helpers the probe starts as
//! separate processes (a handle holder, an attacker, a process tree, an environment dump).

#[cfg(windows)]
mod attack;
#[cfg(windows)]
mod env_facts;
#[cfg(windows)]
mod fs_facts;
#[cfg(windows)]
mod proc_facts;
#[cfg(windows)]
mod relative;
#[cfg(windows)]
mod util;

#[cfg(windows)]
fn main() {
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let command = args
        .first()
        .and_then(|a| a.to_str())
        .unwrap_or("all")
        .to_owned();
    let rest = args.get(1..).unwrap_or_default();
    match command.as_str() {
        "all" => run_all(),
        "hold" => util::hold_main(rest),
        "attack" => attack::attack_main(rest),
        "write" => util::write_main(rest),
        "tree-child" => proc_facts::tree_child_main(rest),
        "tree-grandchild" => proc_facts::tree_grandchild_main(rest),
        "env" => env_facts::env_main(rest),
        other => {
            eprintln!("unknown subcommand {other}");
            std::process::exit(2);
        }
    }
}

#[cfg(windows)]
fn run_all() {
    let base = util::make_base();
    util::report("0.base", "probe base folder (canonical)", base.display());
    fs_facts::fact1(&base);
    fs_facts::fact2(&base);
    fs_facts::fact3(&base);
    fs_facts::fact4(&base);
    fs_facts::fact5(&base);
    proc_facts::fact6(&base);
    env_facts::fact7_here();
    println!("PROBE DONE");
}

#[cfg(not(windows))]
fn main() {
    eprintln!("windows-fs-probe runs on Windows only");
    std::process::exit(2);
}
