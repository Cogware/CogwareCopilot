// SPDX-License-Identifier: GPL-3.0-only
//! Typefaces: a label's font chosen as a TrueType file and a size, and the
//! atlas cut from it.
//!
//! The display cannot rasterise outlines, so the atlas is what a scene lists
//! and what ships. It is written to a `fonts` folder beside the scene with
//! its settings in its name, and the TrueType file is copied there too, so
//! the folder alone is enough to cut another size on another machine.

use std::path::{Path, PathBuf};

use copilot::scene::Step;
use copilot::widget::{Kind, NodeId};

use crate::App;

mod scaled;
#[cfg(test)]
mod tests;

pub(crate) use scaled::{Before, rescaled};

/// The folder beside a scene that its typefaces and their atlases live in.
pub(crate) const FOLDER: &str = "fonts";

/// The pixel sizes the size box offers. An atlas cell is at most 64 pixels
/// tall, so the top of this is refused for most faces and says why.
pub(crate) const SIZES: (u16, u16) = (4, 128);

/// The widths the width box offers, in hundredths of the face's own.
pub(crate) const WIDTHS: (u16, u16) = (25, 400);

/// The most pixels a stroke can be thickened by.
pub(crate) const BOLDEST: u8 = 8;

/// The size a typeface is first cut at when the label's font gives no hint.
const FIRST_SIZE: u16 = 24;

/// One cut of a typeface: which face, and how it is drawn.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Cut {
    /// The face, as [`face_of`] names its file.
    pub face: String,
    /// Pixel size.
    pub size: u16,
    /// Width for its height, in hundredths of the face's own proportions.
    pub width: u16,
    /// Pixels every stroke is thickened by.
    pub bold: u8,
}

impl Cut {
    /// The atlas's name without its extension, which is also what a label's
    /// `font` says: `michroma-38-w70-b1`. A setting left alone is left out.
    pub(crate) fn name(&self) -> String {
        let mut name = format!("{}-{}", self.face, self.size);
        if self.width != 100 {
            name.push_str(&format!("-w{}", self.width));
        }
        if self.bold != 0 {
            name.push_str(&format!("-b{}", self.bold));
        }
        name
    }

    /// The cut `name` was written for, or `None` for a name this did not
    /// write.
    pub(crate) fn parse(name: &str) -> Option<Self> {
        let mut parts: Vec<&str> = name.split('-').collect();
        let tagged = |parts: &mut Vec<&str>, tag: char| {
            let n = parts.last()?.strip_prefix(tag)?.parse::<u16>().ok()?;
            parts.pop();
            Some(n)
        };
        let bold = tagged(&mut parts, 'b').unwrap_or(0);
        let width = tagged(&mut parts, 'w').unwrap_or(100);
        let size = parts.pop()?.parse().ok()?;
        let cut = Self {
            face: parts.join("-"),
            size,
            width,
            bold: u8::try_from(bold).ok()?,
        };
        // Only the one spelling `name` writes, so `x-38-w100` and `x-038`
        // stay somebody else's files.
        let ours = !cut.face.is_empty()
            && (SIZES.0..=SIZES.1).contains(&cut.size)
            && (WIDTHS.0..=WIDTHS.1).contains(&cut.width)
            && cut.bold <= BOLDEST
            && cut.name() == name;
        ours.then_some(cut)
    }

    /// How the converter is asked for this cut.
    fn settings(&self) -> fontconv::Settings {
        fontconv::Settings {
            size: f32::from(self.size),
            width: f32::from(self.width) / 100.0,
            bold: self.bold,
            first: 32,
            last: 255,
            proportional: true,
            ..fontconv::Settings::default()
        }
    }
}

/// What a typeface file is called in an atlas's name: its own name in lower
/// case, anything but letters and digits as a hyphen, and without the
/// `-regular` most families give their plain cut.
pub(crate) fn face_of(file: &Path) -> String {
    let stem = file.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    let mut face = String::new();
    for c in stem.chars() {
        if c.is_ascii_alphanumeric() {
            face.push(c.to_ascii_lowercase());
        } else if !face.is_empty() && !face.ends_with('-') {
            face.push('-');
        }
    }
    let face = face.trim_end_matches('-');
    let face = face.strip_suffix("-regular").unwrap_or(face);
    // A scene asks for a compiled-in face before one of its own files, so a
    // cut of Hack called `hack-16` would never be the one drawn.
    let compiled_in = copilot::font::BUILTIN
        .iter()
        .any(|(name, _)| Cut::parse(name).is_some_and(|c| c.face == face));
    match face {
        "" => "face".to_string(),
        _ if compiled_in => format!("{face}-ttf"),
        _ => face.to_string(),
    }
}

/// The cut font number `font` is, when it is one of the scene's `files` and
/// sits in the folder and under a name the editor gives the atlases it cuts.
pub(crate) fn made(font: u32, files: &[String]) -> Option<Cut> {
    let own = usize::try_from(font)
        .ok()?
        .checked_sub(1 + copilot::font::BUILTIN.len())?;
    let file = files.get(own)?;
    let name = file.strip_prefix(FOLDER)?.strip_prefix('/')?;
    Cut::parse(name.strip_suffix(".cpfn")?)
}

/// Whether `path` has an extension a typeface file has.
fn is_typeface(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("ttf") || e.eq_ignore_ascii_case("otf"))
}

/// The typeface file in `dir` that atlases named for `face` were cut from.
pub(crate) fn source_of(dir: &Path, face: &str) -> Option<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| is_typeface(p) && face_of(p) == face)
        .collect();
    found.sort();
    found.into_iter().next()
}

/// Why a typeface could not be given to a label.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum FaceError {
    /// The scene has never been saved, so there is no folder to write into.
    Unsaved,
    /// No label is selected.
    NoLabel,
    /// The typeface file could not be read.
    Unreadable(String),
    /// The file is not a typeface the converter can read.
    NotAFont(String),
    /// Some glyphs are larger than an atlas cell at this size.
    TooLarge {
        /// The pixel size asked for.
        size: u16,
        /// How many glyphs did not fit.
        glyphs: usize,
    },
    /// The converter refused for another reason.
    Convert(fontconv::ConvertError),
    /// The `fonts` folder could not be written to.
    Unwritable(String),
    /// The scene's text could not take the font.
    Scene,
}

impl core::fmt::Display for FaceError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Unsaved => f.write_str(
                "Save the scene first: a typeface's atlas is written to a fonts folder beside it.",
            ),
            Self::NoLabel => f.write_str("Select a label first."),
            Self::Unreadable(file) => write!(f, "{file} could not be read."),
            Self::NotAFont(file) => write!(f, "{file} is not a TrueType or OpenType font."),
            Self::TooLarge { size, glyphs } => write!(
                f,
                "At {size} px, {glyphs} glyphs are larger than the {} × {} pixels an atlas cell \
                 holds. Pick a smaller size and magnify it with Text size.",
                fontconv::pack::MAX_PROPORTIONAL_W,
                fontconv::pack::MAX_CELL_H
            ),
            Self::Convert(e) => write!(f, "The atlas could not be made: {e}."),
            Self::Unwritable(why) => write!(f, "The fonts folder could not be written: {why}."),
            Self::Scene => f.write_str("The scene's text could not take the font."),
        }
    }
}

/// Make sure `dir` holds the atlas for `cut` of the typeface at `ttf`, and
/// the typeface itself, and return the atlas as a scene lists it.
///
/// An atlas already there is used as it is. Nothing is written unless the
/// whole cut succeeded.
pub(crate) fn cut_atlas(dir: &Path, ttf: &Path, cut: &Cut) -> Result<String, FaceError> {
    let file = format!("{}.cpfn", cut.name());
    let listed = format!("{FOLDER}/{file}");
    let atlas = dir.join(&file);
    let kept = ttf
        .file_name()
        .map(|name| dir.join(name))
        .ok_or_else(|| FaceError::Unreadable(ttf.display().to_string()))?;
    let have_atlas = std::fs::read(&atlas).is_ok_and(|b| copilot::font::Font::parse(&b).is_ok());
    if have_atlas && kept.exists() {
        return Ok(listed);
    }
    let said = |p: &Path| {
        p.file_name()
            .map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().into())
    };
    let bytes = std::fs::read(ttf).map_err(|_| FaceError::Unreadable(said(ttf)))?;
    let made = fontconv::convert(&bytes, &cut.settings()).map_err(|e| match e {
        fontconv::ConvertError::NotAFont => FaceError::NotAFont(said(ttf)),
        other => FaceError::Convert(other),
    })?;
    if made.clipped > 0 {
        return Err(FaceError::TooLarge {
            size: cut.size,
            glyphs: made.clipped,
        });
    }
    let unwritable = |e: std::io::Error| FaceError::Unwritable(e.to_string());
    std::fs::create_dir_all(dir).map_err(unwritable)?;
    if !kept.exists() {
        std::fs::write(&kept, &bytes).map_err(unwritable)?;
    }
    if !have_atlas {
        std::fs::write(&atlas, &made.bytes).map_err(unwritable)?;
    }
    Ok(listed)
}

/// `text` with `listed` in the scene's `fonts`, unless a file of that name
/// is there already.
pub(crate) fn with_font(text: &str, listed: &str) -> Option<String> {
    let doc = copilot::scene::parse(text).ok()?;
    let Some(fonts) = doc.get("fonts").and_then(copilot::scene::Value::as_array) else {
        return copilot::scene::set(text, &[], "fonts", &format!("[\"{listed}\"]"));
    };
    let name = copilot::font::stem(listed);
    let there = fonts
        .iter()
        .filter_map(copilot::scene::Value::as_str)
        .any(|f| copilot::font::stem(f) == name);
    if there {
        return Some(text.to_string());
    }
    copilot::scene::append(text, &[Step::Key("fonts")], &format!("\"{listed}\""))
}

/// The atlases in the `fonts` folder beside the scenes of `folder` that none
/// of those scenes lists. `open` is the scene being edited and its text as
/// it stands, which may not be what its file says.
pub(crate) fn unused_atlases(folder: &Path, open: Option<(&Path, &str)>) -> Vec<String> {
    let files = |dir: &Path, ext: &str| -> Vec<PathBuf> {
        let mut out: Vec<PathBuf> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == ext))
            .collect();
        out.sort();
        out
    };
    let atlases = files(&folder.join(FOLDER), "cpfn");
    if atlases.is_empty() {
        return Vec::new();
    }
    let mut used: Vec<String> = Vec::new();
    let mut scenes = files(folder, "scene");
    scenes.extend(open.map(|(path, _)| path.to_path_buf()));
    for scene in scenes {
        let text = match open {
            Some((path, text)) if path == scene => text.to_string(),
            _ => std::fs::read_to_string(&scene).unwrap_or_default(),
        };
        let Ok(doc) = copilot::scene::parse(&text) else {
            continue;
        };
        let listed = doc.get("fonts").and_then(copilot::scene::Value::as_array);
        used.extend(
            listed
                .into_iter()
                .flatten()
                .filter_map(copilot::scene::Value::as_str)
                .map(|f| copilot::font::stem(f).to_string()),
        );
    }
    atlases
        .iter()
        .filter_map(|p| Some(p.file_stem()?.to_str()?.to_string()))
        .filter(|name| !used.contains(name))
        .collect()
}

/// What the typeface rows have to show for a label.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Shown {
    /// The scene has no folder yet.
    Unsaved,
    /// The label's font is not an atlas the editor cut; `size` is what a
    /// typeface picked now would start at.
    Plain {
        /// The first size offered.
        size: u16,
    },
    /// The label's font is this cut of the typeface file at `source`.
    Made {
        /// The cut in use.
        cut: Cut,
        /// The typeface it was cut from.
        source: PathBuf,
    },
}

impl App {
    /// The folder the open scene's typefaces go in, once it has been saved.
    pub(crate) fn fonts_dir(&self) -> Option<PathBuf> {
        Some(self.path.as_ref()?.parent()?.join(FOLDER))
    }

    /// What the typeface rows show for a label drawn in font number `font`.
    pub(crate) fn typeface_shown(&self, font: u32) -> Shown {
        let Some(dir) = self.fonts_dir() else {
            return Shown::Unsaved;
        };
        if let Some(cut) = made(font, &self.preview.font_files)
            && let Some(source) = source_of(&dir, &cut.face)
        {
            return Shown::Made { cut, source };
        }
        let name = copilot::font::name_of(font, &self.preview.font_files).unwrap_or("");
        // A compiled-in face says its size the same way, so a typeface that
        // replaces `hack-32` starts at 32.
        let size = name
            .rsplit('-')
            .next()
            .and_then(|n| n.parse().ok())
            .filter(|n| (SIZES.0..=SIZES.1).contains(n))
            .unwrap_or(FIRST_SIZE);
        Shown::Plain { size }
    }

    /// Draw every selected label in `cut` of the typeface at `ttf`, cutting
    /// the atlas if the scene's folder does not have it, as one undo step.
    pub(crate) fn set_typeface(&mut self, ttf: &Path, cut: &Cut) -> Result<(), FaceError> {
        let dir = self.fonts_dir().ok_or(FaceError::Unsaved)?;
        let tree = self.preview.tree.as_ref().ok_or(FaceError::Scene)?;
        let labels: Vec<NodeId> = self
            .members()
            .into_iter()
            .filter(|&id| {
                tree.get(id)
                    .is_some_and(|n| matches!(n.kind, Kind::Label { .. }))
            })
            .collect();
        if labels.is_empty() {
            return Err(FaceError::NoLabel);
        }
        let listed = cut_atlas(&dir, ttf, cut)?;
        let mut text = with_font(&self.text, &listed).ok_or(FaceError::Scene)?;
        let font = format!("\"{}\"", cut.name());
        for &id in &labels {
            let path = self.node_path(id).ok_or(FaceError::Scene)?;
            text = copilot::scene::set(&text, &path, "font", &font).ok_or(FaceError::Scene)?;
        }
        if text != self.text {
            self.checkpoint();
            self.text = text;
            self.dirty = true;
            self.reload();
        }
        self.status = format!("{} px {}", cut.size, cut.face);
        Ok(())
    }
}
