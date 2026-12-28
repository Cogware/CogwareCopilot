// SPDX-License-Identifier: GPL-3.0-only
//! Embeds the boot files and per-board kernels found under `bundle/`, so the
//! card maker carries them. A tree with no bundle builds an editor that says
//! it has none.

use std::fmt::Write as _;
use std::path::Path;

/// The files directly inside `dir`, by name, in a stable order.
fn files_in(dir: &Path) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_file())
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            let path = e
                .path()
                .canonicalize()
                .ok()?
                .into_os_string()
                .into_string()
                .ok()?;
            Some((name, path))
        })
        .collect();
    out.sort();
    out
}

/// A Rust slice literal of `(name, bytes)` pairs.
fn table(files: &[(String, String)]) -> String {
    let mut out = String::from("&[");
    for (name, path) in files {
        let _ = write!(out, "({name:?}, include_bytes!({path:?})), ");
    }
    out + "]"
}

fn main() {
    // Watching a folder that is not there reruns this on every build.
    if Path::new("bundle").exists() {
        println!("cargo:rerun-if-changed=bundle");
    }
    let root = Path::new("bundle");
    let mut boards: Vec<String> = std::fs::read_dir(root.join("boards"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    boards.sort();

    let mut out = String::new();
    let _ = writeln!(
        out,
        "/// A file's name and its bytes.\ntype Embedded = (&'static str, &'static [u8]);\n\
         /// Files every card carries, whatever the board.\npub(crate) const BOOT: &[Embedded] = {};",
        table(&files_in(&root.join("boot")))
    );
    out += "/// Each board by its folder name, with the files that are its own.\npub(crate) const BOARDS: &[(&str, &[Embedded])] = &[";
    for board in &boards {
        let _ = write!(
            out,
            "({board:?}, {}), ",
            table(&files_in(&root.join("boards").join(board)))
        );
    }
    out += "];\n";
    let dest = Path::new(&std::env::var("OUT_DIR").expect("cargo sets OUT_DIR")).join("bundle.rs");
    std::fs::write(dest, out).expect("OUT_DIR is writable");
}
