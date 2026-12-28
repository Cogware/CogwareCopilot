// SPDX-License-Identifier: MIT OR Apache-2.0
#![deny(missing_docs)]
#![deny(unsafe_op_in_unsafe_fn)]

//! Convert a TTF into the bitmap atlas `copilot::font` reads.
//!
//! ```text
//! fontconv --size 16 --range 32-126 DejaVuSansMono.ttf out.cpfn
//! ```
//!
//! A build tool rather than a runtime loader, so the target does a shift and a
//! mask and `copilot` keeps an empty dependency table. Each pixel keeps four
//! bits of how much of it the outline covers, so an edge can be blended;
//! `--mono` keeps one, for a quarter of the flash. The cell is sized from
//! the glyphs actually requested rather than from the font's declared ascent
//! and descent, which reserve space the glyphs do not use — several wasted
//! rows per cell on a small panel. `--proportional` adds each glyph's own
//! advance, for a face that is not monospaced.

use std::path::PathBuf;
use std::process::ExitCode;

use fontconv::{Settings, pack};

fn main() -> ExitCode {
    match run() {
        Ok(msg) => {
            println!("{msg}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("fontconv: {e}");
            ExitCode::FAILURE
        }
    }
}

struct Args {
    input: PathBuf,
    output: PathBuf,
    how: Settings,
}

fn parse_args() -> Result<Args, String> {
    let mut size = 16.0f32;
    let mut width = 1.0f32;
    let mut bold = 0u8;
    let mut range = (32u32, 126u32);
    let mut threshold = 0.5f32;
    let mut depth = pack::Depth::Smooth;
    let mut proportional = false;
    let mut positional: Vec<PathBuf> = Vec::new();
    let mut it = std::env::args().skip(1);

    while let Some(a) = it.next() {
        match a.as_str() {
            "--size" => {
                size = it
                    .next()
                    .ok_or("--size needs a value")?
                    .parse()
                    .map_err(|_| "--size must be a number")?;
            }
            "--bold" => {
                bold = it
                    .next()
                    .ok_or("--bold needs a value")?
                    .parse()
                    .ok()
                    .filter(|n| *n <= 8)
                    .ok_or("--bold must be a whole number of pixels, 0 to 8")?;
            }
            "--width" => {
                width = it
                    .next()
                    .ok_or("--width needs a value")?
                    .parse()
                    .map_err(|_| "--width must be a number")?;
            }
            "--range" => {
                let v = it.next().ok_or("--range needs a value, e.g. 32-126")?;
                let (a, b) = v.split_once('-').ok_or("--range must look like 32-126")?;
                range = (
                    a.parse().map_err(|_| "--range start must be a number")?,
                    b.parse().map_err(|_| "--range end must be a number")?,
                );
            }
            "--mono" => depth = pack::Depth::Mono,
            "--proportional" => proportional = true,
            // Coverage below this is background wherever the text is drawn
            // without blending. Lower keeps more of a thin stroke at small
            // sizes, at the cost of a fuzzier edge.
            "--threshold" => {
                threshold = it
                    .next()
                    .ok_or("--threshold needs a value")?
                    .parse()
                    .map_err(|_| "--threshold must be a number")?;
            }
            "-h" | "--help" => return Err(usage()),
            other => positional.push(PathBuf::from(other)),
        }
    }

    if positional.len() != 2 {
        return Err(usage());
    }
    if range.0 > range.1 {
        return Err("--range start is after its end".into());
    }
    if !(0.25..=4.0).contains(&width) {
        return Err("--width must be between 0.25 and 4".into());
    }
    if !(0.0..=1.0).contains(&threshold) {
        return Err("--threshold must be between 0 and 1".into());
    }
    if proportional && depth == pack::Depth::Mono {
        return Err(
            "--proportional atlases carry coverage; it cannot be combined with --mono".into(),
        );
    }
    Ok(Args {
        input: positional[0].clone(),
        output: positional[1].clone(),
        how: Settings {
            size,
            width,
            bold,
            first: range.0,
            last: range.1,
            threshold,
            depth,
            proportional,
        },
    })
}

fn usage() -> String {
    "usage: fontconv [--size N] [--width F] [--bold N] [--range A-B] [--threshold F] [--mono | --proportional]\n\
     \x20               <in.ttf> <out.cpfn>\n\
     \n  --size       pixel size to rasterise at (default 16)\
     \n  --width      how wide the glyphs are for their height, 0.25..4 (default 1):\
     \n               0.7 for a condensed face, 1.3 for an extended one\
     \n  --bold       thicken every stroke by this many pixels, 0..8 (default 0),\
     \n               for a face that has no bold cut\
     \n  --range      inclusive codepoint range (default 32-126, printable ASCII);\
     \n               32-189 adds the middle dot, the degree sign and one half\
     \n  --threshold  coverage above which a pixel is ink where text is drawn\
     \n               without antialiasing, 0..1 (default 0.5)\
     \n  --mono       one bit a pixel instead of four: a quarter of the size,\
     \n               and text that cannot be antialiased at scale 1\
     \n  --proportional  give each glyph the advance the font gives it, for a\
     \n               face that is not monospaced; the cell may then be up to\
     \n               64 pixels wide instead of 32"
        .into()
}

fn run() -> Result<String, String> {
    let args = parse_args()?;
    let bytes = std::fs::read(&args.input)
        .map_err(|e| format!("cannot read {}: {e}", args.input.display()))?;
    let atlas = fontconv::convert(&bytes, &args.how).map_err(|e| e.to_string())?;
    std::fs::write(&args.output, &atlas.bytes)
        .map_err(|e| format!("cannot write {}: {e}", args.output.display()))?;

    let warn = if atlas.clipped > 0 {
        format!(
            "  ({} glyphs did not fit the cell and were cropped)",
            atlas.clipped
        )
    } else {
        String::new()
    };
    Ok(format!(
        "{}: {} glyphs, {}x{} cell, {} {}, line height {}, {} bytes{warn}",
        args.output.display(),
        atlas.glyphs,
        atlas.cell.0,
        atlas.cell.1,
        if args.how.proportional {
            "proportional, default advance"
        } else {
            "advance"
        },
        atlas.advance,
        atlas.line_height,
        atlas.bytes.len(),
    ))
}
