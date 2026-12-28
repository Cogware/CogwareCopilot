// SPDX-License-Identifier: GPL-3.0-only
//! Pushing from a terminal, with no window.
//!
//! The same code the window drives, so a link can be tested from a script on
//! a machine with no screen and what passes there is what Send does.

use std::path::Path;
use std::time::{Duration, Instant};

use cogware_can::wire;

use super::watch::{self, Reading, Watch};
use super::{Transport, bluetooth::Bluetooth, wifi::Wifi};

mod push;
use crate::datalog::Log;
pub use push::run;

/// How often readings go to the car while driving: 50 a second, as the window sends.
const FEED_EVERY: Duration = Duration::from_millis(20);

/// How often the link is read while only watching.
const WATCH_EVERY: Duration = Duration::from_millis(100);

/// Sets of readings between progress lines: one a second at [`FEED_EVERY`].
const SAY_EVERY: u32 = 25;

/// Seconds for each leg of the up-and-down `--sweep`.
const SWEEP_LEG_S: f32 = 2.0;

/// Whether the test feeds send gauge `id`: what the simulated car drives, and
/// the speed over ground, which a speedometer is as likely to read as the
/// wheel speed. Distances are not fed: a display counts its own from speed.
fn feeds(id: u16) -> bool {
    id == cogware_can::GPS_SPEED.id
        || cogware_can::drive::DRIVEN
            .iter()
            .any(|(driven, _)| *driven == id)
}

/// The argument following `flag`, if the command line has both.
fn after<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    let at = args.iter().position(|a| a == flag)?;
    args.get(at + 1).map(String::as_str)
}

/// Open whichever link the command line names.
/// A link that is closed when the command is done with it, however it ends.
///
/// A command returns straight into the end of the process, and a link left
/// to its own thread to let go would still be connected when the next
/// command went looking for the car.
struct Link(Box<dyn Transport>);

impl std::ops::Deref for Link {
    type Target = dyn Transport;

    fn deref(&self) -> &Self::Target {
        self.0.as_ref()
    }
}

impl std::ops::DerefMut for Link {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.0.as_mut()
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        self.0.close();
    }
}

fn open(args: &[String]) -> Result<Link, String> {
    match after(args, "--link").unwrap_or("bluetooth") {
        "bluetooth" | "ble" => {
            println!("looking for the car over Bluetooth…");
            Ok(Link(Box::new(
                Bluetooth::connect().map_err(|e| e.to_string())?,
            )))
        }
        "wifi" | "net" | "lan" => {
            let addr = after(args, "--addr").unwrap_or(super::wifi::DEFAULT_ADDR);
            Ok(Link(Box::new(
                Wifi::connect(addr).map_err(|e| e.to_string())?,
            )))
        }
        other => Err(format!("--link does not know {other}")),
    }
}

/// Read a log and say which of its columns this build can place, without
/// going near the car.
///
/// ```text
/// copilot-edit --check-log FILE
/// ```
pub fn check_log(args: &[String]) -> Result<(), String> {
    let path = after(args, "--check-log").ok_or("--check-log wants a file")?;
    let log = Log::read(Path::new(path))?;
    println!(
        "{}: {} rows over {:.1}s",
        log.name,
        log.rows(),
        log.seconds()
    );
    println!("  measured: {}", log.filled.join(", "));
    if !log.skipped.is_empty() {
        println!("  no gauge for: {}", log.skipped.join(", "));
    }
    // Three samples, so the numbers can be seen to be the right order of
    // magnitude rather than trusted to have parsed.
    for at in [0.0, log.seconds() / 2.0, log.seconds() - 0.01] {
        let shown: Vec<String> = log
            .at(at)
            .into_iter()
            .filter_map(|(id, raw)| {
                let g = cogware_can::gauge_by_id(id)?;
                Some(format!(
                    "{}={:.1}{}",
                    g.name,
                    raw as f32 / g.unit.scale as f32,
                    g.unit.symbol
                ))
            })
            .collect();
        println!("  {at:>7.1}s  {}", shown.join("  "));
    }
    Ok(())
}

/// Print what the car says about itself for a while, optionally driving it.
///
/// ```text
/// copilot-edit --watch [--link bluetooth|wifi|lan] [--addr HOST:PORT] [--for SECONDS]
///              [--drive [--log FILE]] [--sweep] [--gauges]
/// ```
pub fn watch(args: &[String]) -> Result<(), String> {
    let seconds: u64 = after(args, "--for")
        .and_then(|s| s.parse().ok())
        .unwrap_or(10);
    // Fed on the link the reports come back on: the car takes one connection
    // at a time and would refuse a second opened to drive it.
    let driving = args.iter().any(|a| a == "--drive");
    let log = match after(args, "--log") {
        Some(path) => {
            let log = Log::read(Path::new(path))?;
            println!(
                "{}: {} rows over {:.0}s, filling {}",
                log.name,
                log.rows(),
                log.seconds(),
                log.filled.join(", ")
            );
            if !log.skipped.is_empty() {
                println!("  no gauge for: {}", log.skipped.join(", "));
            }
            log
        }
        None => Log::us06(),
    };
    let sweeping = args.iter().any(|a| a == "--sweep");
    let show_gauges = args.iter().any(|a| a == "--gauges");
    let mut swept_s = 0.0f32;
    let mut driver = crate::drive::Driver::playback(Some(log));
    let mut link = open(args)?;
    println!("watching {}", link.describe());

    let mut view = Watch::new();
    let started = Instant::now();
    let mut fed = Instant::now();
    let mut sent = 0u32;
    let mut shown = None;
    while started.elapsed().as_secs() < seconds {
        view.step(&mut *link).map_err(|e| e.to_string())?;
        if let Some((status, _)) = view.latest() {
            let mut line = format!(
                "up {}  bus {} f/s  tx {}  rx {}  host {}  crc {}  subs {}  [{}{}{}]",
                watch::uptime(status.uptime_ms),
                status.can_tx_rate,
                status.can_tx,
                status.can_rx,
                status.host_frames,
                status.crc_errors,
                status.subscribers,
                if status.can_up() { "CAN " } else { "" },
                if status.panel_up() { "OLED " } else { "" },
                if status.loopback() { "LOOPBACK" } else { "" },
            );
            for (node, h, _) in view.health() {
                line.push_str(&format!(
                    "  {node:#04x}: {}fps {}us {}px {}r",
                    h.fps, h.compose_us, h.painted, h.rects
                ));
            }
            // Printed on change, so a car sitting still does not fill the
            // terminal with the same line.
            if shown.as_deref() != Some(line.as_str()) {
                println!("{line}");
                shown = Some(line);
                if show_gauges {
                    // Unfilled gauges print the sentinel the car sent, so the
                    // number reads the same here as in a packet dump.
                    for gauge in cogware_can::ALL_GAUGES {
                        let (raw, note) = match view.reading(gauge.id) {
                            Reading::Value(raw) => (
                                format!("{raw:>10}"),
                                format!(
                                    "{:.2} {}",
                                    raw as f32 / gauge.unit.scale as f32,
                                    gauge.unit.symbol
                                ),
                            ),
                            Reading::NoData => ("  CAFEBABE".into(), "no sensor data".into()),
                        };
                        println!("    {:<22} {raw}  {note}", gauge.name);
                    }
                    println!("    ({} reading)", view.live_gauges());
                }
            }
        }
        if driving || sweeping {
            // Its own elapsed time rather than the sleep below, so a slow
            // round drives the car further instead of slowing it down.
            let step_us = fed.elapsed().as_micros() as u64;
            fed = Instant::now();
            let readings: Vec<(u16, i32)> = if sweeping {
                swept_s += step_us as f32 / 1_000_000.0;
                let phase = (swept_s / SWEEP_LEG_S) % 2.0;
                let at = if phase <= 1.0 { phase } else { 2.0 - phase };
                cogware_can::ALL_GAUGES
                    .iter()
                    // Only what a display could be showing, not the whole
                    // table: the bus carries a fraction of it.
                    .filter(|g| feeds(g.id))
                    .map(|g| (g.id, (at * 100.0 * g.unit.scale as f32) as i32))
                    .collect()
            } else {
                driver.tick(step_us);
                // The dashboard channels and whatever the log recorded, not
                // every channel the model can fill.
                driver
                    .generated_readings()
                    .into_iter()
                    .filter(|(id, _)| feeds(*id) || driver.source_label(*id) == "Recorded")
                    .collect()
            };
            super::feed_readings(&mut *link, &readings).map_err(|e| e.to_string())?;
            // Once a second, what is going down the link, to compare against
            // a reading that looks wrong on the glass.
            sent += 1;
            if sent.is_multiple_of(SAY_EVERY) {
                if sweeping {
                    println!("    sweeping: {} channels", readings.len());
                } else if let Some(l) = &driver.log {
                    println!(
                        "    {}: {:.0}s in, measured {}",
                        l.name,
                        driver.log_at_s % l.seconds().max(1.0),
                        l.filled.join(", ")
                    );
                } else {
                    println!("    sending {} simulated engine channels", readings.len());
                }
            }
        }
        std::thread::sleep(if driving || sweeping {
            FEED_EVERY
        } else {
            WATCH_EVERY
        });
    }
    if view.latest().is_none() {
        return Err("the car never said anything".into());
    }
    Ok(())
}

/// How long a node's console is listened to when nobody says.
const CONSOLE_SECONDS: u32 = 5;

/// Print what a node has been saying, as the car relays it.
///
/// ```text
/// copilot-edit --console 0x01 [--seconds N] [--link bluetooth|wifi|lan]
/// ```
pub fn console(args: &[String]) -> Result<(), String> {
    let node = byte("--console", after(args, "--console").unwrap_or("0x01"))?;
    let seconds = match after(args, "--seconds") {
        Some(text) => number(text)?,
        None => CONSOLE_SECONDS,
    };
    let mut link = open(args)?;

    // Asking has the node send again everything it still holds, so a
    // listener that arrives late still sees how the node got here.
    let mut frame = [0u8; wire::MAX_FRAME];
    let n = wire::encode(wire::KIND_CONSOLE_PULL, &[node], &mut frame)
        .ok_or("the request would not encode")?;
    if !link.send(&frame[..n]).map_err(|e| e.to_string())? {
        return Err("the connection is busy".into());
    }

    let mut decoder = wire::Decoder::new();
    let mut heard = Vec::new();
    let until = Instant::now() + Duration::from_secs(u64::from(seconds));
    while Instant::now() < until {
        heard.clear();
        link.poll(&mut heard).map_err(|e| e.to_string())?;
        for &byte in &heard {
            let Some((kind, len)) = decoder.push(byte) else {
                continue;
            };
            let payload = &decoder.payload()[..len];
            if kind == wire::KIND_CONSOLE && payload.first() == Some(&node) {
                print!("{}", String::from_utf8_lossy(&payload[1..]));
            }
        }
        std::thread::sleep(WATCH_EVERY);
    }
    println!();
    Ok(())
}

/// How long the link is held open after a network is sent.
const NETWORK_LINGER: Duration = Duration::from_millis(1500);

/// Tell the car which network to join, and return once the frame has gone.
///
/// ```text
/// copilot-edit --network NAME [--passphrase WORDS] [--link bluetooth|wifi|lan]
/// ```
pub fn network(args: &[String]) -> Result<(), String> {
    let name = after(args, "--network").ok_or("--network wants a name")?;
    let passphrase = after(args, "--passphrase").unwrap_or("");
    let mut link = open(args)?;
    super::set_network(&mut *link, name, passphrase).map_err(|e| e.to_string())?;
    // A link hands the frame to a thread of its own, so leaving at once
    // would close the link under a frame that had not gone yet.
    let mut heard = Vec::new();
    let until = Instant::now() + NETWORK_LINGER;
    while Instant::now() < until {
        link.poll(&mut heard).map_err(|e| e.to_string())?;
        std::thread::sleep(WATCH_EVERY);
    }
    // Not acknowledged: the car says what became of it on its own console.
    println!("sent {name} to {}", link.describe());
    Ok(())
}

/// The value of `flag`, which has one byte on the wire: a larger number is
/// refused, because truncated it would address a different display.
fn byte(flag: &str, text: &str) -> Result<u8, String> {
    u8::try_from(number(text)?).map_err(|_| format!("{flag} {text} does not fit in a byte"))
}

/// A decimal or `0x`-prefixed number.
fn number(text: &str) -> Result<u32, String> {
    let (body, radix) = match text.strip_prefix("0x") {
        Some(hex) => (hex, 16),
        None => (text, 10),
    };
    u32::from_str_radix(body, radix).map_err(|_| format!("{text} is not a number"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_feeds_drive_both_speeds_and_leave_distance_to_the_display() {
        // The replica clusters bind the GPS speed, and a feed without it
        // leaves their speedometers at rest.
        assert!(feeds(cogware_can::GPS_SPEED.id));
        assert!(feeds(cogware_can::VSS.id));
        assert!(feeds(cogware_can::RPM.id));
        assert!(!feeds(cogware_can::ODOMETER.id));
        assert!(!feeds(cogware_can::TRIP_DIST.id));
        // And the driving model does fill it, so `--drive` has a value to send.
        let mut driver = crate::drive::Driver::playback(Some(Log::us06()));
        driver.tick(20_000);
        assert!(
            driver
                .generated_readings()
                .iter()
                .any(|(id, _)| *id == cogware_can::GPS_SPEED.id)
        );
    }

    #[test]
    fn a_node_too_large_for_the_wire_is_refused_rather_than_truncated() {
        assert_eq!(byte("--node", "0x02"), Ok(0x02));
        assert_eq!(byte("--node", "255"), Ok(255));
        assert_eq!(
            byte("--node", "0x102"),
            Err("--node 0x102 does not fit in a byte".into())
        );
        assert_eq!(byte("--slot", "x"), Err("x is not a number".into()));
    }
}
