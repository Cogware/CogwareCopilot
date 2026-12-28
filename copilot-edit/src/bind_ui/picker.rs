// SPDX-License-Identifier: GPL-3.0-only
//! Searchable data sources, keeping gauge banks distinct from individual indicators.

use super::{Pick, symbol};
use copilot::cogware_can::indicators::{ALL_INDICATORS, Indicator};
use copilot::cogware_can::{ALL_GAUGES, GaugeData};

fn words(raw: &str) -> String {
    raw.split('_')
        .filter(|part| !part.is_empty())
        .map(|part| {
            if matches!(part, "ABS" | "GPS" | "ECU" | "CAN" | "RPM") {
                return part.to_owned();
            }
            let mut letters = part.chars();
            let Some(first) = letters.next() else {
                return String::new();
            };
            format!(
                "{}{}",
                first.to_uppercase(),
                letters.as_str().to_lowercase()
            )
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// A gauge by the name a person would call it, not its code on the bus.
pub(crate) fn gauge_title(g: &GaugeData) -> String {
    let name = match g.name {
        "RPM" => "Engine speed",
        "CLNT" => "Coolant temperature",
        "MAP" => "Manifold absolute pressure",
        "BAT_VOL" => "Battery voltage",
        "GEAR" => "Selected gear",
        "TPS" => "Throttle position",
        "IAT" => "Intake air temperature",
        "AFR" => "Air–fuel ratio",
        "INDICATORS1" => "Indicator bank 1 (raw bits)",
        "INDICATORS2" => "Indicator bank 2 (raw bits)",
        _ => return words(g.name),
    };
    name.to_owned()
}

fn title(pick: Pick) -> String {
    match pick {
        Pick::None => "None".into(),
        Pick::Gauge(g) => format!("{} · {}", gauge_title(g), symbol(g.unit)),
        Pick::Lamp(ind) => format!("{} (indicator)", words(ind.name())),
    }
}

fn matches(query: &str, text: &str) -> bool {
    let text = text.to_lowercase();
    query
        .split_whitespace()
        .all(|term| text.contains(&term.to_lowercase()))
}

/// Every gauge with the name a person reads, in the order of those names.
fn gauges_by_title() -> Vec<(String, &'static GaugeData)> {
    let mut all: Vec<_> = ALL_GAUGES.iter().map(|g| (gauge_title(g), *g)).collect();
    all.sort_by_cached_key(|(label, _)| label.to_lowercase());
    all
}

/// Every tell-tale with the name a person reads, in the order of those names.
fn lamps_by_title() -> Vec<(String, Indicator)> {
    let mut all: Vec<_> = ALL_INDICATORS
        .iter()
        .map(|ind| (words(ind.name()), *ind))
        .collect();
    all.sort_by_cached_key(|(label, _)| label.to_lowercase());
    all
}

/// The sources `search` leaves, gauges first, each list in name order.
fn found(search: &str) -> Vec<(Pick, String, Option<String>)> {
    let gauges = gauges_by_title().into_iter().filter_map(|(label, g)| {
        let text = format!("{label} {} {} {:?}", g.name, symbol(g.unit), g.source);
        matches(search, &text).then(|| {
            (
                Pick::Gauge(g),
                format!("{label} · {} [{}]", symbol(g.unit), g.name),
                Some(format!(
                    "Source: {:?}\nCAN identifier: 0x{:03X}\nScene gauge: {}",
                    g.source, g.id, g.name
                )),
            )
        })
    });
    let lamps = lamps_by_title().into_iter().filter_map(|(label, ind)| {
        matches(search, &format!("{label} {}", ind.name()))
            .then(|| (Pick::Lamp(ind), format!("{label} [{}]", ind.name()), None))
    });
    gauges.chain(lamps).collect()
}

/// Choose a gauge or individual indicator without changing their stored identifiers.
pub(super) fn show(ui: &mut egui::Ui, now: Pick, salt: &str) -> Pick {
    let mut picked = now;
    let id = ui.id().with(("source-search", salt));
    let was_open = ui.id().with(("source-open", salt));
    let mut search = ui
        .data(|data| data.get_temp::<String>(id))
        .unwrap_or_default();
    let opened = egui::ComboBox::from_id_salt(("data-source", salt))
        .selected_text(title(now))
        .width(210.0)
        .height(420.0)
        .show_ui(ui, |ui| {
            let list = found(&search);
            ui.horizontal(|ui| {
                let field = ui.add(
                    egui::TextEdit::singleline(&mut search)
                        .hint_text("Search")
                        .desired_width(250.0),
                );
                // The list has just opened: typing should filter it without
                // a click into the box first.
                if !ui.data(|data| data.get_temp::<bool>(was_open).unwrap_or(false)) {
                    field.request_focus();
                }
                // Enter takes the first match, so a name can be typed and
                // accepted without leaving the keyboard.
                if field.lost_focus()
                    && ui.input(|i| i.key_pressed(egui::Key::Enter))
                    && let Some((first, ..)) = list.first()
                {
                    picked = *first;
                    ui.memory_mut(egui::Memory::close_popup);
                }
                if ui.small_button("Clear").clicked() {
                    search.clear();
                }
            });
            ui.selectable_value(&mut picked, Pick::None, "None");
            ui.separator();
            let mut heading = None;
            for (pick, label, hover) in &list {
                let lamp = matches!(pick, Pick::Lamp(_));
                if heading != Some(lamp) {
                    if lamp {
                        ui.separator();
                        ui.strong("Individual indicators");
                        ui.weak("Choose one lamp, not its whole bank: 0 = off, 1 = on.");
                    } else {
                        ui.strong("Gauge readings");
                    }
                    heading = Some(lamp);
                }
                let row = ui.selectable_value(&mut picked, *pick, label);
                if let Some(hover) = hover {
                    row.on_hover_text(hover);
                }
            }
            if list.is_empty() {
                ui.weak("No matching data sources. Try fewer words or Clear.");
            }
        })
        .inner
        .is_some();
    // A search is for one visit: the next time the list opens it is whole.
    if !opened || picked != now {
        search.clear();
    }
    ui.data_mut(|data| {
        data.insert_temp(was_open, opened);
        data.insert_temp(id, search);
    });
    picked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_matches_friendly_names_raw_codes_and_units() {
        let coolant = &copilot::cogware_can::CLNT;
        let text = format!(
            "{} {} {}",
            gauge_title(coolant),
            coolant.name,
            symbol(coolant.unit)
        );
        assert!(matches("coolant", &text));
        assert!(matches("clnt", &text));
        assert!(matches("temperature °C", &text));
        assert!(!matches("voltage", &text));
        assert!(matches("", &text));
    }

    #[test]
    fn sources_are_listed_by_the_name_a_person_reads() {
        let all = found("");
        let (gauges, lamps): (Vec<_>, Vec<_>) = all
            .iter()
            .partition(|(pick, ..)| matches!(pick, Pick::Gauge(_)));
        assert_eq!(gauges.len(), ALL_GAUGES.len());
        assert_eq!(lamps.len(), ALL_INDICATORS.len());
        let in_order = |names: Vec<String>| names.windows(2).all(|pair| pair[0] <= pair[1]);
        assert!(in_order(
            gauges_by_title()
                .into_iter()
                .map(|(t, _)| t.to_lowercase())
                .collect()
        ));
        assert!(in_order(
            lamps_by_title()
                .into_iter()
                .map(|(t, _)| t.to_lowercase())
                .collect()
        ));
        // Gauges come before lamps, so the first match of a search that finds
        // both is the reading and not one bit of it.
        let first_lamp = all
            .iter()
            .position(|(pick, ..)| matches!(pick, Pick::Lamp(_)))
            .unwrap();
        assert!(
            all[..first_lamp]
                .iter()
                .all(|(pick, ..)| matches!(pick, Pick::Gauge(_)))
        );
    }

    #[test]
    fn typing_narrows_the_list_and_its_first_row_is_what_enter_takes() {
        let hits = found("odom");
        assert_eq!(hits.len(), 1);
        assert!(matches!(hits[0].0, Pick::Gauge(g) if g.name == "ODOMETER"));
        assert!(found("no such reading anywhere").is_empty());
    }

    #[test]
    fn indicators_remain_distinct_from_raw_banks() {
        let bank = title(Pick::Gauge(&copilot::cogware_can::INDICATORS1));
        let lamp = title(Pick::Lamp(
            copilot::cogware_can::indicators::Indicator::OilPressure,
        ));
        assert!(bank.contains("raw bits"));
        assert!(lamp.contains("Oil Pressure"));
        assert!(lamp.contains("indicator"));
    }
}
