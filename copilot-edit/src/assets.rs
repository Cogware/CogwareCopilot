// SPDX-License-Identifier: GPL-3.0-only
//! The files a scene names, taken with it when it is saved somewhere else.

use std::path::{Component, Path};

/// Copy the pictures, animations and fonts `text` names from beside `from` to
/// beside `to`, both being scene files. Returns what did not make it, each
/// with the reason.
///
/// A file already there is never written over: it may be another scene's. A
/// name that is absolute or climbs out of the folder is left as it is, and so
/// is one that was missing to begin with, which the preview already reports.
pub(crate) fn carry(text: &str, from: &Path, to: &Path) -> Vec<String> {
    let (Some(from), Some(to)) = (from.parent(), to.parent()) else {
        return Vec::new();
    };
    let Ok(doc) = copilot::scene::parse(text) else {
        return Vec::new();
    };
    let Ok(scene) = copilot::scene::build_scene(&doc) else {
        return Vec::new();
    };
    let names = scene
        .requests
        .iter()
        .chain(&scene.anim_requests)
        .chain(&scene.font_requests);
    let mut left = Vec::new();
    for name in names {
        let inside = Path::new(name)
            .components()
            .all(|part| matches!(part, Component::Normal(_) | Component::CurDir));
        if !inside {
            continue;
        }
        let Ok(bytes) = std::fs::read(from.join(name)) else {
            continue;
        };
        let dest = to.join(name);
        if dest.exists() {
            if std::fs::read(&dest).is_ok_and(|there| there != bytes) {
                left.push(format!("{name} (a different file is already there)"));
            }
            continue;
        }
        let written = dest
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&dest, bytes));
        if let Err(e) = written {
            left.push(format!("{name} ({e})"));
        }
    }
    left
}

#[cfg(test)]
mod tests;
