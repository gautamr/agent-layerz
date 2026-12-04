//! Facts 1 to 5: held directory handles, reparse points, rename, create_new, path forms.

use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::windows::fs::{OpenOptionsExt, symlink_dir, symlink_file};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use crate::attack::mklink_junction;
use crate::util::{
    FILE_SHARE_READ, FILE_WRITE_ATTRIBUTES, FILE_WRITE_DATA, GENERIC_READ, GENERIC_WRITE, Holder,
    SHARE_ALL, SHARE_RW, attack, describe_meta, err_text, handle_meta, one_line, open_dir, os,
    outcome, plain, report, run_bounded, self_exe,
};

fn meta_of(r: &io::Result<File>) -> String {
    match r {
        Ok(f) => handle_meta(f),
        Err(e) => err_text(e),
    }
}

fn mkdirs(dir: &Path, names: &[&str]) {
    for n in names {
        fs::create_dir_all(dir.join(n)).expect("create a test folder");
    }
}

/// Fact 1: does a directory handle without FILE_SHARE_DELETE pin the directory?
pub fn fact1(base: &Path) {
    let b = base.join("f1-baseline");
    mkdirs(&b, &["dir", "empty", "target"]);
    fs::write(b.join("target").join("marker.txt"), "target").expect("marker");
    report(
        "1.baseline.rename",
        "no handle held: another process renames a directory",
        attack(&[os("rename"), os(b.join("dir")), os(b.join("dir-moved"))]),
    );
    report(
        "1.baseline.set_junction",
        "no handle held: another process turns an empty directory into a junction in place (FILE_WRITE_ATTRIBUTES)",
        attack(&[
            os("set_junction"),
            os(b.join("empty")),
            os(b.join("target")),
            os(format!("{FILE_WRITE_ATTRIBUTES:x}")),
        ]),
    );
    report(
        "1.baseline.after",
        "that directory opened by path with OPEN_REPARSE_POINT",
        meta_of(&open_dir(&b.join("empty"), SHARE_RW, true)),
    );

    for (label, share) in [
        ("share_rw", SHARE_RW),
        ("share_r", FILE_SHARE_READ),
        ("share_none", 0),
    ] {
        held_directory_case(base, label, share);
    }

    // Is a whole path pinned when only its deepest handle is held?
    for (label, share) in [("leaf_share_all", SHARE_ALL), ("leaf_share_rw", SHARE_RW)] {
        let a = base.join(format!("f1-anc-{label}"));
        let leaf = a.join("b").join("c");
        fs::create_dir_all(&leaf).expect("chain");
        let h = open_dir(&leaf, share, true);
        report(
            &format!("1.anc.{label}.open"),
            "hold only the leaf directory a\\b\\c",
            meta_of(&h),
        );
        report(
            &format!("1.anc.{label}.rename_parent"),
            "another process renames a\\b while only a\\b\\c is held",
            attack(&[os("rename"), os(a.join("b")), os(a.join("b-moved"))]),
        );
        report(
            &format!("1.anc.{label}.rename_grandparent"),
            "another process renames a while only a\\b\\c is held",
            attack(&[
                os("rename"),
                os(&a),
                os(base.join(format!("f1-anc-{label}-moved"))),
            ]),
        );
        drop(h);
    }

    // The same with a file handle held deep down, as an editor or indexer would.
    let a = base.join("f1-anc-file");
    fs::create_dir_all(a.join("b")).expect("chain");
    fs::write(a.join("b").join("f.txt"), "f").expect("file");
    let f = OpenOptions::new()
        .read(true)
        .share_mode(SHARE_ALL)
        .open(a.join("b").join("f.txt"));
    report(
        "1.anc.file_share_all.open",
        "hold only the file a\\b\\f.txt with every share flag",
        outcome(&f),
    );
    report(
        "1.anc.file_share_all.rename_parent",
        "another process renames a\\b while only a\\b\\f.txt is held",
        attack(&[os("rename"), os(a.join("b")), os(a.join("b-moved"))]),
    );
    drop(f);
}

fn held_directory_case(base: &Path, label: &str, share: u32) {
    let d = base.join(format!("f1-{label}"));
    let held_names = [
        "held", "e_remove", "e_rename", "e_ja", "e_jd", "e_jg", "ne_j", "ne_rmall",
    ];
    mkdirs(&d, &held_names);
    mkdirs(&d, &["target"]);
    for n in ["held", "ne_j", "ne_rmall"] {
        fs::write(d.join(n).join("inside.txt"), "inside").expect("inside");
    }
    fs::write(d.join("target").join("marker.txt"), "target").expect("marker");
    let handles: Vec<(&str, io::Result<File>)> = held_names
        .iter()
        .map(|n| (*n, open_dir(&d.join(n), share, true)))
        .collect();
    for (n, h) in &handles {
        report(
            &format!("1.{label}.open.{n}"),
            "open by path, read, BACKUP_SEMANTICS|OPEN_REPARSE_POINT",
            meta_of(h),
        );
    }
    let at = |id: &str, what: &str, args: &[std::ffi::OsString]| {
        report(&format!("1.{label}.{id}"), what, attack(args))
    };
    at(
        "rename_held",
        "another process renames the held non-empty directory",
        &[os("rename"), os(d.join("held")), os(d.join("held-moved"))],
    );
    at(
        "rename_empty",
        "another process renames a held empty directory",
        &[
            os("rename"),
            os(d.join("e_rename")),
            os(d.join("e_rename-moved")),
        ],
    );
    at(
        "remove_empty",
        "another process removes a held empty directory (remove_dir)",
        &[os("remove_dir"), os(d.join("e_remove"))],
    );
    at(
        "remove_all_held",
        "another process runs remove_dir_all on the held non-empty directory",
        &[os("remove_dir_all"), os(d.join("ne_rmall"))],
    );
    report(
        &format!("1.{label}.remove_all_held.left"),
        "ne_rmall\\inside.txt still exists after that attempt",
        d.join("ne_rmall").join("inside.txt").exists(),
    );
    at(
        "mklink_over_held",
        "another process runs mklink /J with the held directory's name",
        &[os("mklink_j"), os(d.join("held")), os(d.join("target"))],
    );
    at(
        "junction_in_place.write_attributes",
        "another process sets a junction on a held EMPTY directory, opened with FILE_WRITE_ATTRIBUTES",
        &[
            os("set_junction"),
            os(d.join("e_ja")),
            os(d.join("target")),
            os(format!("{FILE_WRITE_ATTRIBUTES:x}")),
        ],
    );
    at(
        "junction_in_place.write_data",
        "the same, opened with FILE_WRITE_DATA",
        &[
            os("set_junction"),
            os(d.join("e_jd")),
            os(d.join("target")),
            os(format!("{FILE_WRITE_DATA:x}")),
        ],
    );
    at(
        "junction_in_place.generic_write",
        "the same, opened with GENERIC_WRITE",
        &[
            os("set_junction"),
            os(d.join("e_jg")),
            os(d.join("target")),
            os(format!("{GENERIC_WRITE:x}")),
        ],
    );
    at(
        "junction_in_place.non_empty",
        "another process sets a junction on the held NON-EMPTY directory (FILE_WRITE_ATTRIBUTES)",
        &[
            os("set_junction"),
            os(d.join("ne_j")),
            os(d.join("target")),
            os(format!("{FILE_WRITE_ATTRIBUTES:x}")),
        ],
    );
    at(
        "write_inside",
        "another process creates a file inside the held directory",
        &[os("write"), os(d.join("held").join("attacker.txt"))],
    );

    // What the holder itself can still do by path below its held directory.
    let held = d.join("held");
    let own = |id: &str, what: &str, r: io::Result<()>| {
        report(&format!("1.{label}.own.{id}"), what, outcome(&r))
    };
    own(
        "write",
        "holder writes held\\own.txt by path",
        fs::write(held.join("own.txt"), "own"),
    );
    own(
        "rename",
        "holder renames held\\own.txt to held\\own2.txt",
        fs::rename(held.join("own.txt"), held.join("own2.txt")),
    );
    own(
        "create_new",
        "holder creates held\\own3.txt with create_new",
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(held.join("own3.txt"))
            .map(drop),
    );
    own(
        "remove_file",
        "holder removes held\\own2.txt",
        fs::remove_file(held.join("own2.txt")),
    );
    own(
        "create_dir",
        "holder creates held\\sub",
        fs::create_dir(held.join("sub")),
    );
    own(
        "remove_dir_sub",
        "holder removes held\\sub (not held)",
        fs::remove_dir(held.join("sub")),
    );
    own(
        "read_dir",
        "holder lists the held directory",
        fs::read_dir(&held).map(|it| {
            let _ = it.count();
        }),
    );
    own(
        "remove_held_empty",
        "holder removes a directory it holds itself (e_remove) by path",
        fs::remove_dir(d.join("e_remove")),
    );

    // After the in-place junction attempts: what does the held handle say, and where does a
    // path-based write below it land?
    for (n, h) in &handles {
        if !(n.starts_with("e_j") || *n == "held") {
            continue;
        }
        let now = meta_of(&open_dir(&d.join(n), SHARE_RW, true));
        let via_handle = match h {
            Ok(f) => handle_meta(f),
            Err(e) => err_text(e),
        };
        let marker = format!("through-{n}.txt");
        let w = fs::write(d.join(n).join(&marker), "through");
        let landed = d.join("target").join(&marker).exists();
        report(
            &format!("1.{label}.after.{n}"),
            "held handle re-queried | path re-opened | path write below it | landed in target",
            format!("{via_handle} | {now} | {} | {landed}", outcome(&w)),
        );
        if let Ok(f) = h {
            let rel = format!("rel-{n}.txt");
            let status = crate::relative::create_relative(f, &rel);
            report(
                &format!("1.{label}.relative.{n}"),
                "NtCreateFile(RootDirectory = held handle, FILE_CREATE, FILE_OPEN_REPARSE_POINT) after the swap attempt | NTSTATUS | in target",
                format!("{status} | {}", d.join("target").join(&rel).exists()),
            );
        }
    }
    at(
        "rename_parent",
        "another process renames the parent of the held directories",
        &[
            os("rename"),
            os(&d),
            os(base.join(format!("f1-{label}-moved"))),
        ],
    );
    drop(handles);
}

/// Fact 2: links opened with FILE_FLAG_OPEN_REPARSE_POINT show the reparse attribute.
pub fn fact2(base: &Path) {
    let d = base.join("f2");
    let t = d.join("T");
    fs::create_dir_all(&t).expect("target");
    fs::write(t.join("t.txt"), "t").expect("t.txt");
    let j = d.join("J");
    report(
        "2.create.junction",
        "mklink /J (no privilege needed)",
        outcome(&mklink_junction(&j, &t)),
    );
    let sd = d.join("SD");
    report(
        "2.create.symlink_dir",
        "std::os::windows::fs::symlink_dir",
        outcome(&symlink_dir(&t, &sd)),
    );
    let sf = d.join("SF");
    report(
        "2.create.symlink_file",
        "std::os::windows::fs::symlink_file",
        outcome(&symlink_file(t.join("t.txt"), &sf)),
    );
    let jx = d.join("JX");
    report(
        "2.create.junction_dangling",
        "mklink /J to a missing folder",
        outcome(&mklink_junction(&jx, &d.join("missing"))),
    );
    let sx = d.join("SX");
    report(
        "2.create.symlink_dangling",
        "symlink_file to a missing file",
        outcome(&symlink_file(d.join("missing.txt"), &sx)),
    );
    let sr = d.join("SR");
    report(
        "2.create.symlink_dir_relative",
        "symlink_dir with the relative target T",
        outcome(&symlink_dir(Path::new("T"), &sr)),
    );

    let links: [(&str, &PathBuf); 6] = [
        ("junction", &j),
        ("symlink_dir", &sd),
        ("symlink_file", &sf),
        ("junction_dangling", &jx),
        ("symlink_dangling", &sx),
        ("symlink_dir_relative", &sr),
    ];
    for (name, p) in links {
        if fs::symlink_metadata(p).is_err() {
            report(&format!("2.{name}"), "skipped", "the link was not created");
            continue;
        }
        report(
            &format!("2.{name}.no_follow"),
            "handle opened with BACKUP|OPEN_REPARSE_POINT",
            meta_of(&open_dir(p, SHARE_RW, true)),
        );
        report(
            &format!("2.{name}.follow"),
            "handle opened with BACKUP only",
            meta_of(&open_dir(p, SHARE_RW, false)),
        );
        report(
            &format!("2.{name}.symlink_metadata"),
            "std::fs::symlink_metadata",
            fs::symlink_metadata(p).map_or_else(|e| err_text(&e), |m| describe_meta(&m)),
        );
        report(
            &format!("2.{name}.canonicalize"),
            "std::fs::canonicalize",
            fs::canonicalize(p).map_or_else(|e| err_text(&e), |c| c.display().to_string()),
        );
    }
    report(
        "2.through_junction",
        "open J\\t.txt with OPEN_REPARSE_POINT: is the junction in the middle followed?",
        meta_of(&open_dir(&j.join("t.txt"), SHARE_RW, true)),
    );
    let listing = fs::read_dir(&d).map(|it| {
        it.filter_map(Result::ok)
            .map(|e| {
                let ft = e.file_type().map_or_else(
                    |e| err_text(&e),
                    |t| format!("dir={} symlink={}", t.is_dir(), t.is_symlink()),
                );
                format!("{:?}:{ft}", e.file_name())
            })
            .collect::<Vec<_>>()
            .join(", ")
    });
    report(
        "2.read_dir",
        "DirEntry::file_type for each entry",
        listing.unwrap_or_else(|e| err_text(&e)),
    );
}

fn fresh(dir: &Path, name: &str, content: &str) -> PathBuf {
    let p = dir.join(name);
    fs::write(&p, content).expect("fresh file");
    p
}

fn read_text(p: &Path) -> String {
    fs::read_to_string(p).unwrap_or_else(|e| err_text(&e))
}

/// Fact 3: std::fs::rename over an existing file, held or not.
pub fn fact3(base: &Path) {
    let d = base.join("f3");
    fs::create_dir_all(&d).expect("f3");
    let src = fresh(&d, "a-src", "new");
    let dst = fresh(&d, "a-dst", "old");
    let r = fs::rename(&src, &dst);
    report(
        "3.a.unheld",
        "rename over an existing file nobody holds | dst content",
        format!("{} | {}", outcome(&r), read_text(&dst)),
    );

    for (label, share) in [
        ("dst_held_rw", SHARE_RW),
        ("dst_held_rwd", SHARE_ALL),
        ("dst_held_r", FILE_SHARE_READ),
    ] {
        let src = fresh(&d, &format!("{label}-src"), "new");
        let dst = fresh(&d, &format!("{label}-dst"), "old");
        match Holder::start(&dst, GENERIC_READ, share, 0) {
            Ok(h) => {
                let r = fs::rename(&src, &dst);
                let during = read_text(&dst);
                let ready = h.ready.clone();
                h.release();
                report(
                    &format!("3.{label}"),
                    "another process holds dst | rename | dst while held | dst after release | src still exists",
                    format!(
                        "{ready} | {} | {during} | {} | {}",
                        outcome(&r),
                        read_text(&dst),
                        src.exists()
                    ),
                );
            }
            Err(e) => report(&format!("3.{label}"), "holder failed", err_text(&e)),
        }
    }
    for (label, share) in [("src_held_rw", SHARE_RW), ("src_held_rwd", SHARE_ALL)] {
        let src = fresh(&d, &format!("{label}-src"), "new");
        let dst = d.join(format!("{label}-dst"));
        match Holder::start(&src, GENERIC_READ, share, 0) {
            Ok(h) => {
                let r = fs::rename(&src, &dst);
                let ready = h.ready.clone();
                h.release();
                report(
                    &format!("3.{label}"),
                    "another process holds src | rename to a new name",
                    format!("{ready} | {}", outcome(&r)),
                );
            }
            Err(e) => report(&format!("3.{label}"), "holder failed", err_text(&e)),
        }
    }
    let src = fresh(&d, "g-src", "new");
    let dst = d.join("g-dstdir");
    fs::create_dir(&dst).expect("dir");
    report(
        "3.file_over_empty_dir",
        "rename a file over an existing empty directory",
        outcome(&fs::rename(&src, &dst)),
    );
    let s = d.join("h-srcdir");
    let t = d.join("h-dstdir");
    fs::create_dir(&s).expect("dir");
    fs::create_dir(&t).expect("dir");
    report(
        "3.dir_over_empty_dir",
        "rename a directory over an existing empty directory",
        outcome(&fs::rename(&s, &t)),
    );
    let s = d.join("i-srcdir");
    let t = d.join("i-dstdir");
    fs::create_dir(&s).expect("dir");
    fs::create_dir(&t).expect("dir");
    fs::write(t.join("x.txt"), "x").expect("x");
    report(
        "3.dir_over_nonempty_dir",
        "rename a directory over a non-empty directory",
        outcome(&fs::rename(&s, &t)),
    );
    let src = fresh(&d, "j-src", "new");
    let dst = fresh(&d, "j-dst", "old");
    let mut perms = fs::metadata(&dst).expect("meta").permissions();
    perms.set_readonly(true);
    fs::set_permissions(&dst, perms).expect("readonly");
    let r = fs::rename(&src, &dst);
    report(
        "3.readonly_dst",
        "rename over a read-only file | dst content",
        format!("{} | {}", outcome(&r), read_text(&dst)),
    );
}

/// Fact 4: create_new on names that exist.
pub fn fact4(base: &Path) {
    let d = base.join("f4");
    fs::create_dir_all(d.join("adir")).expect("f4");
    let cn = |p: &Path| {
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(p)
            .map(drop)
    };
    let file = fresh(&d, "exists.txt", "x");
    report(
        "4.existing_file",
        "create_new on an existing file",
        outcome(&cn(&file)),
    );
    report(
        "4.existing_dir",
        "create_new on an existing directory",
        outcome(&cn(&d.join("adir"))),
    );
    let j = d.join("J");
    if mklink_junction(&j, &d.join("adir")).is_ok() {
        report(
            "4.junction",
            "create_new on a junction to a directory",
            outcome(&cn(&j)),
        );
    }
    let jx = d.join("JX");
    if mklink_junction(&jx, &d.join("jmissing")).is_ok() {
        report(
            "4.junction_dangling",
            "create_new on a dangling junction | target created?",
            format!("{} | {}", outcome(&cn(&jx)), d.join("jmissing").exists()),
        );
    }
    let sx = d.join("SX");
    match symlink_file(d.join("nothere.txt"), &sx) {
        Ok(()) => report(
            "4.symlink_dangling",
            "create_new on a dangling file symlink | target created?",
            format!("{} | {}", outcome(&cn(&sx)), d.join("nothere.txt").exists()),
        ),
        Err(e) => report(
            "4.symlink_dangling",
            "skipped: symlink_file failed",
            err_text(&e),
        ),
    }
}

const NAMES: [&str; 19] = [
    "trail.",
    "trail ",
    "dots..",
    "CON",
    "con.txt",
    "NUL",
    "nul.txt",
    "AUX.json",
    "PRN",
    "PRN.md",
    "COM1",
    "COM1.txt",
    "LPT1.log",
    "COM\u{b9}.txt",
    "CONIN$",
    "CONOUT$.txt",
    "a.txt:stream",
    "b:c",
    "c.txt::$DATA",
];

fn listing(dir: &Path) -> String {
    fs::read_dir(dir).map_or_else(
        |e| err_text(&e),
        |it| {
            it.filter_map(Result::ok)
                .map(|e| format!("{:?}", e.file_name()))
                .collect::<Vec<_>>()
                .join(", ")
        },
    )
}

/// Fact 5: path forms and names Windows aliases.
pub fn fact5(base: &Path) {
    let tmp = std::env::temp_dir();
    report("5.temp_dir", "std::env::temp_dir()", tmp.display());
    report(
        "5.canonicalize.temp_dir",
        "std::fs::canonicalize(temp_dir)",
        fs::canonicalize(&tmp).map_or_else(|e| err_text(&e), |p| p.display().to_string()),
    );
    report(
        "5.canonicalize.dot",
        "std::fs::canonicalize(\".\")",
        fs::canonicalize(".").map_or_else(|e| err_text(&e), |p| p.display().to_string()),
    );
    for p in [
        r"C:\x",
        r"\\?\C:\x",
        "/x",
        r"\x",
        "C:x",
        r"\\server\share\x",
    ] {
        let path = Path::new(p);
        report(
            "5.is_absolute",
            p,
            format!(
                "is_absolute={} has_root={}",
                path.is_absolute(),
                path.has_root()
            ),
        );
    }

    let pd = plain(&base.join("f5-plain"));
    let vd = base.join("f5-verbatim");
    fs::create_dir_all(&pd).expect("plain dir");
    fs::create_dir_all(&vd).expect("verbatim dir");
    for name in NAMES {
        for (form, dir) in [("plain", &pd), ("verbatim", &vd)] {
            let target = dir.join(name);
            let (status, out, err) = run_bounded(
                Command::new(self_exe()).arg("write").arg(&target),
                Duration::from_secs(10),
            );
            report(
                &format!("5.{form}.write"),
                &format!("{name:?} ({})", target.display()),
                format!("{status} | {} | {}", one_line(&out), one_line(&err)),
            );
        }
    }
    report(
        "5.plain.listing",
        "what read_dir shows after the plain writes",
        listing(&pd),
    );
    report(
        "5.verbatim.listing",
        "what read_dir shows after the verbatim writes",
        listing(&vd),
    );
    report(
        "5.alias.trail_dot.plain_read",
        "read the verbatim-made \"trail.\" through a plain path",
        outcome(&fs::read(plain(&vd).join("trail."))),
    );
    report(
        "5.alias.trail_dot.verbatim_read",
        "read it through the verbatim path",
        outcome(&fs::read(vd.join("trail."))),
    );
    report(
        "5.alias.stream",
        "plain a.txt: size, and a.txt:stream content",
        format!(
            "{} | {}",
            fs::metadata(pd.join("a.txt")).map_or_else(|e| err_text(&e), |m| m.len().to_string()),
            read_text(&pd.join("a.txt:stream"))
        ),
    );
    report(
        "5.alias.remove_trail_dot.verbatim",
        "remove the verbatim-made \"trail.\" by its verbatim path",
        outcome(&fs::remove_file(vd.join("trail."))),
    );
    report(
        "5.alias.remove_con.verbatim",
        "remove the verbatim-made \"CON\" by its verbatim path",
        outcome(&fs::remove_file(vd.join("CON"))),
    );

    let long = fresh(base, "LongFileName12345.txt", "long");
    let _ = long;
    report(
        "5.short_name.verbatim",
        "open LONGFI~1.TXT through the verbatim base",
        outcome(&fs::read(base.join("LONGFI~1.TXT"))),
    );
    report(
        "5.short_name.plain",
        "open LONGFI~1.TXT through the plain base",
        outcome(&fs::read(plain(base).join("LONGFI~1.TXT"))),
    );
    fresh(base, "Case.txt", "case");
    report(
        "5.case",
        "read CASE.TXT after writing Case.txt",
        outcome(&fs::read(base.join("CASE.TXT"))),
    );
    let mut deep = plain(base).join("long");
    while deep.as_os_str().len() < 300 {
        deep.push("abcdefghijklmnopqrstuvwxyz0123456789");
    }
    let r = fs::create_dir_all(&deep).and_then(|()| fs::write(deep.join("f.txt"), "deep"));
    report(
        "5.long_path",
        &format!(
            "create_dir_all and write at {} characters, plain form",
            deep.as_os_str().len()
        ),
        outcome(&r),
    );
}
