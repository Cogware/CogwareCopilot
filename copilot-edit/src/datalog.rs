// SPDX-License-Identifier: GPL-3.0-only
//! Playing back a log the car actually recorded.
//!
//! Reads anything with a header row and numbers under it: TunerStudio's
//! `.msl`, a Haltech or AEM export, a spreadsheet saved as CSV. Header names
//! are matched against the gauge table and columns that match nothing are
//! reported, not guessed at. Values are taken to be in the gauge's own unit:
//! a log in Fahrenheit reads wrong and looks it, which beats a silent guess.

use std::collections::BTreeMap;
use std::path::Path;

/// One channel of a log: the gauge it feeds and a sample per row.
#[derive(Debug)]
struct Channel {
    id: u16,
    /// Scaled to the raw integer the bus carries, once at load.
    raw: Vec<i32>,
}

/// Rows a second assumed for a log with no clock column: what a stock logger writes.
const ROWS_PER_SECOND: f32 = 10.0;

/// A log, ready to be played back.
#[derive(Debug)]
pub struct Log {
    /// What the file was called, for the editor to show.
    pub name: String,
    /// Seconds from the start of the log, one per row.
    times_s: Vec<f32>,
    channels: Vec<Channel>,
    /// Gauge names this log fills, for the editor to show.
    pub filled: Vec<&'static str>,
    /// Header columns that matched no gauge, so somebody can see what was
    /// skipped rather than wonder why a needle never moves.
    pub skipped: Vec<String>,
    /// Set only by [`Log::us06`]; a file can be called anything.
    built_in: bool,
}

impl Log {
    /// How long the log runs.
    #[must_use]
    pub fn seconds(&self) -> f32 {
        self.times_s.last().copied().unwrap_or(0.0)
    }

    /// Rows in the log.
    #[must_use]
    pub fn rows(&self) -> usize {
        self.times_s.len()
    }

    /// Every channel's reading `at_s` seconds in, looping at the end. Held at
    /// the last sample, not interpolated: a value the car never held is not
    /// in the log.
    pub fn at(&self, at_s: f32) -> Vec<(u16, i32)> {
        if self.times_s.is_empty() {
            return Vec::new();
        }
        let span = self.seconds();
        let t = if span > 0.0 { at_s % span } else { 0.0 };
        // The last sample at or before `t`.
        let row = match self
            .times_s
            .binary_search_by(|s| s.partial_cmp(&t).unwrap_or(std::cmp::Ordering::Less))
        {
            Ok(i) => i,
            Err(0) => 0,
            Err(i) => i - 1,
        };
        self.channels
            .iter()
            .filter_map(|c| c.raw.get(row).map(|raw| (c.id, *raw)))
            .collect()
    }

    /// The built-in drive: the EPA's US06 dynamometer schedule, one sample a
    /// second as published. It carries road speed and nothing else.
    #[must_use]
    pub fn us06() -> Log {
        let speed = cogware_can::trace::SPEED_DKMH;
        let vss = cogware_can::ALL_GAUGES
            .iter()
            .find(|g| g.name == "VSS")
            .expect("the gauge table has a road speed");
        Log {
            name: "US06 (built in)".into(),
            times_s: (0..speed.len()).map(|i| i as f32).collect(),
            // The trace and the gauge both count tenths of a km/h, so the
            // published numbers go across unscaled.
            channels: vec![Channel {
                id: vss.id,
                raw: speed.iter().map(|v| i32::from(*v)).collect(),
            }],
            filled: vec![vss.name],
            skipped: Vec::new(),
            built_in: true,
        }
    }

    /// Whether this is the built-in trace rather than somebody's own log.
    #[must_use]
    pub fn is_built_in(&self) -> bool {
        self.built_in
    }

    /// Read a log from a file.
    pub fn read(path: &Path) -> Result<Log, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let name = path.file_name().map_or_else(
            || path.display().to_string(),
            |n| n.to_string_lossy().into(),
        );
        Log::parse(&name, &text)
    }

    /// Read a log from text already in hand; `name` is what to call it.
    pub fn parse(name: &str, text: &str) -> Result<Log, String> {
        let lines: Vec<&str> = text.lines().collect();
        // Tabs if the file uses them at all: a CSV exported from a
        // spreadsheet can hold a comma inside a quoted title line, and a
        // tab-separated log never holds a tab inside a field.
        let sep = if text.contains('\t') { '\t' } else { ',' };
        let split = |line: &str| -> Vec<String> {
            line.split(sep)
                .map(|f| f.trim().trim_matches('"').to_string())
                .collect()
        };

        // The header is the first line whose fields are mostly names rather
        // than numbers. TunerStudio puts a title and a blank line above it.
        let header_at = lines
            .iter()
            .position(|line| {
                let f = split(line);
                f.len() >= 2 && f.iter().filter(|s| !s.is_empty() && !is_number(s)).count() >= 2
            })
            .ok_or("no header row: expected a line naming the channels")?;
        let header = split(lines[header_at]);

        // A units row under the header, if there is one: more names, no
        // numbers. Skipped rather than read, since units are not converted.
        let mut first_row = header_at + 1;
        if let Some(line) = lines.get(first_row) {
            let f = split(line);
            if !f.is_empty() && f.iter().all(|s| s.is_empty() || !is_number(s)) {
                first_row += 1;
            }
        }

        let time_col = header.iter().position(|h| {
            matches!(
                key(h).as_str(),
                "time" | "times" | "seconds" | "secs" | "timestamp"
            )
        });
        let mut wanted: Vec<(usize, u16, f32)> = Vec::new();
        let mut filled = Vec::new();
        let mut skipped = Vec::new();
        for (col, head) in header.iter().enumerate() {
            if Some(col) == time_col || head.is_empty() {
                continue;
            }
            match gauge_for(head) {
                Some(g) => {
                    wanted.push((col, g.id, g.unit.scale as f32));
                    filled.push(g.name);
                }
                None => skipped.push(head.clone()),
            }
        }
        if wanted.is_empty() {
            return Err(format!(
                "no column in {name} matches a gauge; saw {}",
                header.join(", ")
            ));
        }

        let mut times_s = Vec::new();
        // `None` where a cell is blank or not a number, filled in below.
        let mut cols: BTreeMap<usize, Vec<Option<i32>>> =
            wanted.iter().map(|(c, _, _)| (*c, Vec::new())).collect();
        for (n, line) in lines.iter().enumerate().skip(first_row) {
            let f = split(line);
            // A short or non-numeric line is a footer or a marker as often as
            // it is a fault, so it is skipped rather than failing the read.
            if f.len() < header.len() || !f.iter().take(2).any(|s| is_number(s)) {
                continue;
            }
            let t = match time_col
                .and_then(|c| f.get(c))
                .and_then(|s| s.parse::<f32>().ok())
            {
                Some(t) => t,
                // No clock in the file, so the rows are the clock.
                None => (n - first_row) as f32 / ROWS_PER_SECOND,
            };
            times_s.push(t);
            for (col, _, scale) in &wanted {
                let raw = f
                    .get(*col)
                    .and_then(|s| s.parse::<f32>().ok())
                    .map(|v| (v * scale).round() as i32);
                cols.entry(*col).or_default().push(raw);
            }
        }
        if times_s.len() < 2 {
            return Err(format!("{name} has a header but no rows under it"));
        }
        // Refused rather than sorted: a sort would put the samples in an
        // order the car was never in.
        if times_s.windows(2).any(|w| w[1] < w[0]) {
            return Err(format!("{name}: its clock goes backwards"));
        }
        // From zero, so the first row plays at once.
        let start = times_s[0];
        for t in &mut times_s {
            *t -= start;
        }

        let channels = wanted
            .iter()
            .filter_map(|(col, id, _)| {
                let raw = held(&cols.remove(col)?);
                Some(Channel { id: *id, raw })
            })
            .collect();
        Ok(Log {
            name: name.to_string(),
            times_s,
            channels,
            filled,
            skipped,
            built_in: false,
        })
    }
}

/// A column with its gaps closed: a missing cell holds the sample before it,
/// and one before the first sample takes that first sample. A logger that
/// dropped a cell did not see the engine stop.
fn held(cells: &[Option<i32>]) -> Vec<i32> {
    let mut last = cells.iter().flatten().next().copied().unwrap_or(0);
    cells
        .iter()
        .map(|cell| {
            last = cell.unwrap_or(last);
            last
        })
        .collect()
}

/// Whether a field parses as a number.
fn is_number(s: &str) -> bool {
    !s.is_empty() && s.parse::<f32>().is_ok()
}

/// A header name reduced to letters and digits, lowercase, so `Coolant Temp`,
/// `coolant_temp` and `CoolantTemp` are one name.
fn key(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

/// The gauge a log column feeds, if this build knows one: the gauge table's
/// own names first, then the names the common loggers use.
fn gauge_for(head: &str) -> Option<&'static cogware_can::GaugeData> {
    let k = key(head);
    if let Some(g) = cogware_can::ALL_GAUGES.iter().find(|g| key(g.name) == k) {
        return Some(g);
    }
    let name = match k.as_str() {
        "rpm" | "engspeed" | "enginespeed" => "RPM",
        "tps" | "tp" | "throttle" | "throttleposition" => "TPS",
        "map" | "manifoldpressure" | "mappressure" => "MAP",
        "afr" | "afr1" | "o2" | "lambda" | "lambda1" | "wideband" => "AFR_PRI",
        "afrtarget" | "targetafr" | "lambdatarget" | "targetlambda" => "AFR_TARGET",
        "clt" | "ect" | "coolant" | "coolanttemp" | "watertemp" | "engtemp" => "CLNT",
        "iat" | "mat" | "intake" | "intaketemp" | "airtemp" | "chargetemp" => "IAT",
        "batt" | "battv" | "battery" | "batteryvoltage" | "vbat" | "voltage" => "BAT_VOL",
        "vss" | "speed" | "vehiclespeed" | "roadspeed" | "kph" | "kmh" | "mph" => "VSS",
        "gear" | "currentgear" => "GEAR",
        "oilpressure" | "oilpres" | "oilp" => "OIL_PRES",
        "oiltemp" | "oiltemperature" => "OIL_TEMP",
        "fuel" | "fuellevel" => "FUEL_LEVEL",
        "boost" | "boosttarget" | "targetboost" => "BOOST_TARGET",
        _ => return None,
    };
    cogware_can::ALL_GAUGES
        .iter()
        .find(|g| g.name == name)
        .copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tab-separated log shaped like TunerStudio's: a title, a header, a
    /// units row, then data.
    const MSL: &str = "\"MS2Extra log\"\n\
Time\tRPM\tTPS\tCLT\tAFR\tWidgetCount\n\
s\trpm\t%\tC\tAFR\t-\n\
0.000\t850\t2.1\t78\t14.7\t3\n\
0.100\t1200\t18.0\t79\t13.2\t3\n\
0.200\t2400\t55.5\t80\t12.6\t3\n";

    #[test]
    fn a_blank_cell_holds_the_last_reading_rather_than_reading_zero() {
        let log = Log::parse(
            "gaps.csv",
            // The last row only gives the log somewhere to end: a moment at the
            // very end wraps to the start.
            "Time,RPM,CLT\n0.0,,80\n0.1,1200,\n0.2,,\n0.3,2400,82\n0.4,2400,82\n",
        )
        .unwrap();
        let id = |name: &str| gauge_for(name).unwrap().id;
        let column = |name: &str| -> Vec<i32> {
            [0.0, 0.1, 0.2, 0.3]
                .iter()
                .map(|t| log.at(*t).iter().find(|(i, _)| *i == id(name)).unwrap().1)
                .collect()
        };
        let rpm = gauge_for("RPM").unwrap().unit.scale;
        let clt = gauge_for("CLT").unwrap().unit.scale;
        assert_eq!(column("RPM"), [1200, 1200, 1200, 2400].map(|v| v * rpm));
        assert_eq!(column("CLT"), [80, 80, 80, 82].map(|v| v * clt));
    }

    #[test]
    fn a_file_named_like_the_sample_drive_is_still_somebody_s_own_log() {
        let log = Log::parse("US06_run.csv", "Time,RPM\n0.0,900\n0.1,950\n").unwrap();
        assert!(!log.is_built_in());
        assert!(Log::us06().is_built_in());
    }

    #[test]
    fn a_tab_separated_log_reads_its_channels_and_says_what_it_skipped() {
        let log = Log::parse("run.msl", MSL).expect("parses");
        assert_eq!(log.rows(), 3);
        assert!((log.seconds() - 0.2).abs() < 1e-6, "clock runs from zero");
        assert!(log.filled.contains(&"RPM"), "{:?}", log.filled);
        assert!(log.filled.contains(&"CLNT"), "CLT is the coolant");
        assert!(log.filled.contains(&"AFR_PRI"), "AFR is the primary one");
        // A column nothing matches is reported rather than guessed at.
        assert_eq!(log.skipped, vec!["WidgetCount".to_string()]);
    }

    #[test]
    fn a_reading_is_the_sample_at_or_before_the_moment_asked_for() {
        let log = Log::parse("run.msl", MSL).expect("parses");
        let rpm = |t: f32| {
            log.at(t)
                .into_iter()
                .find(|(id, _)| cogware_can::gauge_by_id(*id).is_some_and(|g| g.name == "RPM"))
                .map(|(_, raw)| raw)
        };
        assert_eq!(rpm(0.0), Some(850), "the first row plays at once");
        // Held, not interpolated: the car never read 1025.
        assert_eq!(rpm(0.05), Some(850));
        assert_eq!(rpm(0.1), Some(1200));
        // And it loops rather than stopping on the last row.
        assert_eq!(rpm(0.2 + 0.05), Some(850), "past the end it starts again");
    }

    #[test]
    fn a_comma_separated_log_with_no_clock_is_read_at_ten_rows_a_second() {
        let csv = "rpm,coolant temp\n900,80\n950,80\n1000,81\n";
        let log = Log::parse("plain.csv", csv).expect("parses");
        assert_eq!(log.rows(), 3);
        assert!((log.seconds() - 0.2).abs() < 1e-6);
        assert_eq!(log.filled, vec!["RPM", "CLNT"]);
    }

    #[test]
    fn a_file_with_nothing_this_build_knows_says_so_rather_than_playing_silence() {
        let err = Log::parse("odd.csv", "alpha,beta\n1,2\n3,4\n").unwrap_err();
        assert!(err.contains("matches a gauge"), "{err}");
    }

    #[test]
    fn a_log_whose_clock_goes_backwards_is_refused() {
        let csv = "Time,RPM\n0.0,900\n0.2,950\n0.1,1000\n";
        let err = Log::parse("bad.csv", csv).unwrap_err();
        assert!(err.contains("backwards"), "{err}");
    }

    #[test]
    fn the_built_in_drive_is_the_published_trace_second_by_second() {
        let log = Log::us06();
        assert!(log.is_built_in());
        assert_eq!(log.rows(), cogware_can::trace::SPEED_DKMH.len());
        assert_eq!(
            log.filled,
            vec!["VSS"],
            "the schedule is a speed and nothing else"
        );
        assert!(log.skipped.is_empty());

        let vss = cogware_can::ALL_GAUGES
            .iter()
            .find(|g| g.name == "VSS")
            .unwrap();
        let at = |t: f32| {
            log.at(t)
                .into_iter()
                .find(|(id, _)| *id == vss.id)
                .map(|(_, r)| r)
        };
        // Straight through, in the tenths of a km/h both ends count in.
        for second in [0usize, 10, 60, 200] {
            assert_eq!(
                at(second as f32),
                Some(i32::from(cogware_can::trace::SPEED_DKMH[second])),
                "second {second} does not match the published trace"
            );
        }
        // It stands still at the start, which is how the schedule opens.
        assert_eq!(at(0.0), Some(0));
        // And somewhere in the middle it is moving properly.
        assert!(at(60.0).unwrap() > 400, "a minute in the car is going");
    }
}
