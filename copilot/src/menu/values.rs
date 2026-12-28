// SPDX-License-Identifier: GPL-3.0-only
//! A rig's own rows, written out and taken back.
//!
//! A row that is a bus setting is kept with the settings. A row the rig
//! invented has nowhere else to live, so a host that wants it to outlast the
//! power writes these lines somewhere and reads them at the next start: one
//! `menu<TAB>item<TAB>value` a row, an action having nothing to keep.

use core::fmt::{self, Write};

use super::{ItemKind, Menu};

/// Whether a row is this module's to keep: not a setting's, and holding a
/// value a line can carry.
fn kept(menu: &Menu, item: &super::Item) -> bool {
    let plain = |s: &str| !s.contains(['\t', '\n', '\r']);
    cogware_can::config::by_key(&item.name).is_none()
        && !matches!(item.kind, ItemKind::Action { .. })
        && plain(&menu.name)
        && plain(&item.name)
}

/// Write every kept row of `menus` to `out`.
pub fn write(menus: &[Menu], out: &mut impl Write) -> fmt::Result {
    for menu in menus {
        for item in menu.items().iter().filter(|item| kept(menu, item)) {
            write!(out, "{}\t{}\t", menu.name, item.name)?;
            match &item.kind {
                ItemKind::Number { value, .. } => writeln!(out, "{value}")?,
                ItemKind::Choice { index, .. } => writeln!(out, "{index}")?,
                ItemKind::Action { .. } => {}
            }
        }
    }
    Ok(())
}

/// Take lines `write` produced back into `menus`, returning how many rows
/// moved. A line naming a row this rig no longer has, or holding something
/// its row cannot, is passed over: the file is older than the rig.
pub fn read(menus: &mut [Menu], text: &str) -> usize {
    let mut moved = 0;
    for line in text.lines() {
        let mut parts = line.splitn(3, '\t');
        let (Some(menu), Some(name), Some(value)) = (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let Some(menu) = menus.iter_mut().find(|m| m.name == menu) else {
            continue;
        };
        let Some(index) = menu.items().iter().position(|i| i.name == name) else {
            continue;
        };
        if !kept(menu, &menu.items()[index]) {
            continue;
        }
        let item = &mut menu.items_mut()[index];
        let before = item.value();
        match &mut item.kind {
            ItemKind::Number {
                value: held,
                min,
                max,
                ..
            } => {
                if let Ok(v) = value.parse::<f32>()
                    && v.is_finite()
                {
                    *held = v.clamp(*min, *max);
                }
            }
            ItemKind::Choice { index, options } => {
                if let Ok(i) = value.parse::<u32>()
                    && (i as usize) < options.len()
                {
                    *index = i;
                }
            }
            ItemKind::Action { .. } => {}
        }
        if item.value() != before {
            moved += 1;
        }
    }
    moved
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::{Item, Value};
    use alloc::string::String;
    use alloc::vec;

    fn menus() -> alloc::vec::Vec<Menu> {
        let mut m = Menu::new("display", "DISPLAY");
        m.push(Item::number(
            "trip shift",
            "Shift",
            6500.0,
            4000.0,
            7500.0,
            100.0,
        ));
        m.push(Item::choice(
            "theme",
            "Theme",
            0,
            vec!["night".into(), "day".into()],
        ));
        m.push(Item::action("trip reset", "Reset"));
        // A setting's row, which the settings keep and this must leave alone.
        m.push(Item::number(
            "brightness",
            "Brightness",
            80.0,
            0.0,
            100.0,
            10.0,
        ));
        vec![m]
    }

    #[test]
    fn a_rigs_own_rows_come_back_as_they_were_left() {
        let mut changed = menus();
        let m = &mut changed[0];
        m.tap(0, crate::menu::rows::Part::Plus);
        m.tap(1, crate::menu::rows::Part::Plus);
        let mut text = String::new();
        write(&changed, &mut text).unwrap();
        assert_eq!(text, "display\ttrip shift\t6600\ndisplay\ttheme\t1\n");

        let mut fresh = menus();
        assert_eq!(read(&mut fresh, &text), 2);
        assert_eq!(fresh[0].value("trip shift"), Some(Value::Number(6600.0)));
        assert_eq!(fresh[0].value("theme"), Some(Value::Choice(1)));
    }

    #[test]
    fn a_file_older_than_the_rig_moves_only_what_still_fits() {
        let mut m = menus();
        let text = "display\ttrip shift\t99999\ndisplay\ttheme\t7\ndisplay\tgone\t1\n\
                    elsewhere\ttheme\t1\ndisplay\tbrightness\t10\nnot a line\n\
                    display\ttrip shift\tnan\n";
        assert_eq!(read(&mut m, text), 1, "only the clamped number moved");
        assert_eq!(m[0].value("trip shift"), Some(Value::Number(7500.0)));
        assert_eq!(m[0].value("theme"), Some(Value::Choice(0)));
        assert_eq!(m[0].value("brightness"), Some(Value::Number(80.0)));
    }
}
