// SPDX-License-Identifier: GPL-3.0-only
//! Pushing a file from the command line, carrying on when the link drops.

use std::io::{IsTerminal, Write};
use std::path::Path;
use std::time::{Duration, Instant};

use super::super::{Error, Font, Push, State, fonts};
use super::{Link, after, byte, open};

/// Attempts in a row that confirm nothing new before the push is given up.
/// One that moves the image on at all starts the count again, so a long push
/// over a poor radio is not ended by how many times it had to reconnect.
const FRUITLESS: u32 = 4;

/// How long to keep dialling after the link is lost. The car holds a push for
/// a minute, and most of that is spent finding the network again.
const RECONNECT_FOR: Duration = Duration::from_secs(50);

/// The pause between dials, for the car to notice the old connection has gone.
const BETWEEN_DIALS: Duration = Duration::from_secs(2);

/// Run a push described by the command line, and report what happened. A
/// scene takes the fonts it lists with it, read from beside the file.
///
/// ```text
/// copilot-edit --push FILE --node 0x02 --kind scene --slot 0 [--link bluetooth|wifi|lan]
///              [--addr HOST:PORT]
/// ```
pub fn run(args: &[String]) -> Result<(), String> {
    let file = after(args, "--push").ok_or("--push wants a file")?;
    let node = byte("--node", after(args, "--node").unwrap_or("0x02"))?;
    let slot = byte("--slot", after(args, "--slot").unwrap_or("0"))?;
    let (kind, what) = match after(args, "--kind").unwrap_or("scene") {
        "scene" => (cogware_can::xfer::kind::SCENE, "scene"),
        "rig" => (cogware_can::xfer::kind::RIG, "rig"),
        "firmware" => (cogware_can::xfer::kind::FIRMWARE, "firmware"),
        other => return Err(format!("--kind does not know {other}")),
    };

    let image = std::fs::read(Path::new(file)).map_err(|e| format!("{file}: {e}"))?;
    println!(
        "{file}: {} as {what} for display {node:#04x}, slot {slot}",
        size(image.len() as u32)
    );

    let fonts = match kind {
        cogware_can::xfer::kind::SCENE => fonts_of(file, &image),
        _ => Vec::new(),
    };

    let started = Instant::now();
    let mut link = open(args)?;
    println!("connected to {}", link.describe());
    let mut push = Push::new(node, kind, slot, image).with_fonts(fonts);
    let mut fruitless = 0;
    loop {
        let before = push.resumed().unwrap_or(0);
        let error = match send(&mut link, &mut push) {
            Ok(()) => {
                println!("done in {}", clock(started.elapsed()));
                return Ok(());
            }
            Err(error) => error,
        };
        // Nothing heard at all is a link that never carried a reply, which
        // is a different fault from one that stopped.
        let lost = match push.heard() {
            0 => format!("{error}; nothing was ever heard back on this link"),
            _ => format!("{error} at {}%", push.percent()),
        };
        // The car's own verdict is final. Only a link that broke or went
        // quiet left the push without one.
        if !error.lost_link() {
            return Err(lost);
        }
        fruitless = if push.confirmed() > before {
            1
        } else {
            fruitless + 1
        };
        if fruitless >= FRUITLESS {
            return Err(format!("{lost}, and {FRUITLESS} tries got no further"));
        }
        println!("{lost}; connecting again to carry on");
        // Closed before the next is opened: the car takes one connection at
        // a time and goes back to listening only once this one has gone.
        drop(link);
        link = redial(args).map_err(|why| format!("{lost}, and could not reconnect: {why}"))?;
        println!("connected again");
        push = push.again();
    }
}

/// The fonts the scene in `file` lists, saying which could not be read.
fn fonts_of(file: &str, scene: &[u8]) -> Vec<Font> {
    let folder = Path::new(file).parent().unwrap_or(Path::new(""));
    let (fonts, missing) = fonts::beside(&String::from_utf8_lossy(scene), folder);
    if !fonts.is_empty() {
        let bytes: usize = fonts.iter().map(|f| f.atlas.len()).sum();
        println!(
            "  with {} font(s), {}, each sent only if the display lacks it",
            fonts.len(),
            size(bytes as u32)
        );
    }
    for name in missing {
        println!("  {name}: not a font atlas beside the scene; the display will draw it built-in");
    }
    fonts
}

/// Open the link again, for as long as the car might still hold the push.
fn redial(args: &[String]) -> Result<Link, String> {
    let until = Instant::now() + RECONNECT_FOR;
    loop {
        std::thread::sleep(BETWEEN_DIALS);
        match open(args) {
            Ok(link) => return Ok(link),
            Err(why) if Instant::now() >= until => return Err(why),
            Err(_) => {}
        }
    }
}

/// Drive one connection's worth of a push, showing how it goes.
fn send(link: &mut Link, push: &mut Push) -> Result<(), Error> {
    let started = Instant::now();
    let mut progress = Progress::new();
    let mut said_resume = false;
    loop {
        let now_ms = started.elapsed().as_millis() as u64;
        let stepped = push.step(&mut **link, now_ms);
        for note in push.notes() {
            progress.end();
            println!("  {note}");
        }
        match stepped {
            Ok(State::Done) => {
                progress.end();
                return Ok(());
            }
            // Not before the car has answered: until then the figure is
            // this side's nought, not the car's.
            Ok(State::Starting) => {}
            Ok(_) => {
                if let Some(from) = push.resumed().filter(|_| !said_resume) {
                    said_resume = true;
                    progress.end();
                    println!("the car kept {}; carrying on from there", size(from));
                }
                progress.show(push.percent(), started.elapsed());
            }
            Err(e) => {
                progress.end();
                // Told to stop, or the car holds the transfer open and
                // refuses every later one. Not for a lost link, where the
                // push is wanted back.
                if !e.lost_link() {
                    let _ = push.cancel(&mut **link);
                }
                return Err(e);
            }
        }
        // The car is paced by the room it reports; stepping again at once
        // only burns the link.
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// The progress of one connection: a line redrawn in place on a terminal, a
/// line every tenth anywhere else.
struct Progress {
    live: bool,
    /// The percentage this connection started at, which a resumed push does
    /// not start at nought.
    first: Option<u8>,
    shown: Option<u8>,
}

impl Progress {
    fn new() -> Self {
        Self {
            live: std::io::stdout().is_terminal(),
            first: None,
            shown: None,
        }
    }

    fn show(&mut self, percent: u8, elapsed: Duration) {
        let first = *self.first.get_or_insert(percent);
        let step = if self.live { 1 } else { 10 };
        if self
            .shown
            .is_some_and(|shown| percent / step == shown / step)
        {
            return;
        }
        self.shown = Some(percent);
        let line = format!("  {percent:3}%{}", left(first, percent, elapsed));
        if self.live {
            // Padded, so a shorter line leaves nothing of the longer one.
            print!("\r{line:<40}");
            let _ = std::io::stdout().flush();
        } else {
            println!("{line}");
        }
    }

    /// Finish the redrawn line so the next print starts on its own.
    fn end(&mut self) {
        if self.live && self.shown.is_some() {
            println!();
        }
    }
}

/// How long the rest should take, judged from this connection's own pace.
/// Nothing until it has moved far enough for that to mean anything.
fn left(first: u8, percent: u8, elapsed: Duration) -> String {
    let gained = u32::from(percent.saturating_sub(first));
    if gained < 3 || percent >= 100 {
        return String::new();
    }
    let rest = elapsed.mul_f64(f64::from(100 - u32::from(percent)) / f64::from(gained));
    if rest.as_secs() == 0 {
        return String::new();
    }
    format!(", about {} left", clock(rest))
}

/// A duration as a person says it.
fn clock(d: Duration) -> String {
    match d.as_secs() {
        s if s < 60 => format!("{s}s"),
        s => format!("{}m{:02}s", s / 60, s % 60),
    }
}

/// A byte count as a person says it.
fn size(bytes: u32) -> String {
    match bytes {
        b if b < 10_000 => format!("{b} bytes"),
        b => format!("{} kB", b / 1000),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_time_left_is_judged_from_where_this_connection_started() {
        // A push picked up at 60% that reaches 80% in ten seconds has ten
        // more to go, not the two and a half a count from nought would give.
        assert_eq!(left(60, 80, Duration::from_secs(10)), ", about 10s left");
    }

    #[test]
    fn no_time_is_guessed_from_almost_nothing() {
        assert_eq!(left(0, 2, Duration::from_secs(1)), "");
        assert_eq!(left(0, 100, Duration::from_secs(300)), "");
    }

    #[test]
    fn durations_and_sizes_read_as_a_person_says_them() {
        assert_eq!(clock(Duration::from_secs(59)), "59s");
        assert_eq!(clock(Duration::from_secs(331)), "5m31s");
        assert_eq!(size(6896), "6896 bytes");
        assert_eq!(size(797_728), "797 kB");
    }
}
