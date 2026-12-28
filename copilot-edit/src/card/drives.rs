// SPDX-License-Identifier: GPL-3.0-only
//! Finding the cards plugged into this computer, and writing an image to
//! one.
//!
//! Only drives that say they are removable are ever offered, and never one
//! the system is running from: the write erases whatever it is pointed at.

use std::process::Command;

use copilot::scene::Value;

/// The largest drive offered. Past this it is far likelier a backup disk
/// than a card for a dashboard.
const LARGEST: u64 = 256 * 1024 * 1024 * 1024;

/// A removable drive.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Drive {
    /// Its device node, such as `/dev/sdb`.
    pub device: String,
    /// What it calls itself.
    pub model: String,
    /// Its size in bytes.
    pub size: u64,
    /// Its partitions that are mounted, as device nodes.
    pub mounted: Vec<String>,
}

impl Drive {
    /// The drive as a line in a list: name, size and where it is.
    pub(crate) fn label(&self) -> String {
        let gib = self.size as f64 / (1024.0 * 1024.0 * 1024.0);
        let model = if self.model.is_empty() {
            "Card"
        } else {
            &self.model
        };
        format!("{model}, {gib:.1} GB ({})", self.device)
    }
}

/// Where a device and everything on it is mounted, with the node of each
/// mounted part.
fn mounts(node: &Value, out: &mut Vec<(String, String)>) {
    let path = node.get("path").and_then(Value::as_str).unwrap_or_default();
    for at in node
        .get("mountpoints")
        .and_then(Value::as_array)
        .unwrap_or_default()
    {
        if let Some(at) = at.as_str() {
            out.push((path.to_string(), at.to_string()));
        }
    }
    for child in node
        .get("children")
        .and_then(Value::as_array)
        .unwrap_or_default()
    {
        mounts(child, out);
    }
}

/// Where a desktop mounts a card it has just been handed.
const REMOVABLE: &[&str] = &["/run/media/", "/media/", "/mnt/"];

/// Whether a device or anything on it belongs to a pool, an array or an
/// encrypted volume: those show no mount point while in use.
fn in_a_set(node: &Value) -> bool {
    let member = node
        .get("fstype")
        .and_then(Value::as_str)
        .is_some_and(|kind| kind.ends_with("_member") || kind == "crypto_LUKS");
    member
        || node
            .get("children")
            .and_then(Value::as_array)
            .unwrap_or_default()
            .iter()
            .any(in_a_set)
}

/// The removable drives in `lsblk --json --bytes` output.
pub(crate) fn parse(json: &str) -> Vec<Drive> {
    let Ok(doc) = copilot::scene::parse(json) else {
        return Vec::new();
    };
    let flag = |node: &Value, key: &str| node.get(key).and_then(Value::as_bool).unwrap_or(false);
    let text = |node: &Value, key: &str| {
        node.get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_string()
    };
    let all = doc
        .get("blockdevices")
        .and_then(Value::as_array)
        .unwrap_or_default();
    // Soldered eMMC shows its boot areas as devices of their own; a card in
    // a slot has none.
    let internal: Vec<String> = all
        .iter()
        .filter_map(|d| Some(text(d, "path").strip_suffix("boot0")?.to_string()))
        .collect();
    all.iter()
        .filter(|d| text(d, "type") == "disk")
        .filter(|d| flag(d, "rm") || flag(d, "hotplug") || text(d, "tran") == "mmc")
        .filter_map(|d| {
            let size = u64::try_from(d.get("size")?.as_i64()?).ok()?;
            let mut mounted = Vec::new();
            mounts(d, &mut mounted);
            // A card is mounted where removable media go or not at all:
            // anything mounted elsewhere is in use by the system.
            let system = mounted
                .iter()
                .any(|(_, at)| !REMOVABLE.iter().any(|root| at.starts_with(root)))
                || in_a_set(d)
                // The chip itself and its boot areas alike.
                || internal.iter().any(|chip| text(d, "path").starts_with(chip));
            (size > 0 && size <= LARGEST && !system).then(|| Drive {
                device: text(d, "path"),
                model: text(d, "model"),
                size,
                mounted: mounted.into_iter().map(|(node, _)| node).collect(),
            })
        })
        .filter(|d| d.device.starts_with("/dev/"))
        .collect()
}

/// The removable drives plugged in now.
pub(crate) fn list() -> Result<Vec<Drive>, String> {
    let out = Command::new("lsblk")
        // As a tree, or the partitions come back beside their drive and
        // what is mounted on them is not seen as the drive's.
        .args(["--json", "--bytes", "--tree=PATH", "--output"])
        .arg("PATH,SIZE,RM,HOTPLUG,TRAN,TYPE,MODEL,FSTYPE,MOUNTPOINTS")
        .output()
        .map_err(|e| format!("Cannot list drives (lsblk): {e}."))?;
    if !out.status.success() {
        return Err("Cannot list drives: lsblk failed.".into());
    }
    Ok(parse(&String::from_utf8_lossy(&out.stdout)))
}

/// Erase `drive` and write `image` to it, then read it back.
///
/// The drive is looked up again first, so a card swapped since the list was
/// drawn is not written by its old name. Asks for the system password.
pub(crate) fn write(image: &[u8], drive: &Drive) -> Result<(), String> {
    let now = list()?;
    let Some(current) = now
        .iter()
        .find(|d| d.device == drive.device && d.size == drive.size)
    else {
        return Err("That card is no longer there. Refresh the list.".into());
    };
    // The whole volume the image declares, not only the part of it written.
    if (image.len() as u64).max(super::fat::CARD_BYTES) > current.size {
        return Err("The card is too small.".into());
    }
    for part in &current.mounted {
        let done = Command::new("udisksctl")
            .args(["unmount", "--block-device", part])
            .output()
            .map_err(|e| format!("Cannot unmount {part}: {e}."))?;
        if !done.status.success() {
            return Err(format!(
                "Cannot unmount {part}: {}",
                String::from_utf8_lossy(&done.stderr).trim()
            ));
        }
    }
    let file = std::env::temp_dir().join(format!("copilot-card-{}.img", std::process::id()));
    std::fs::write(&file, image).map_err(|e| format!("Cannot stage the image: {e}."))?;
    // One prompt for the write and the read-back together. The partition
    // table is re-read last so the new volume shows up without a replug.
    // The buffers are dropped before the compare so it reads the card and
    // not the copy of the write still in memory.
    let script = "dd if=\"$1\" of=\"$2\" bs=1M conv=fsync status=none || exit 3; \
                  blockdev --flushbufs \"$2\"; \
                  cmp -n \"$3\" \"$1\" \"$2\"; s=$?; [ $s -ne 0 ] && s=4; \
                  blockdev --rereadpt \"$2\" 2>/dev/null; exit $s";
    let done = Command::new("pkexec")
        .args(["sh", "-c", script, "sh"])
        .arg(&file)
        .arg(&current.device)
        .arg(image.len().to_string())
        .output();
    let _ = std::fs::remove_file(&file);
    let done = done.map_err(|e| format!("Cannot ask for permission to write (pkexec): {e}."))?;
    match done.status.code() {
        Some(0) => Ok(()),
        Some(3) => Err(format!(
            "The card could not be written. {}",
            said(&done.stderr)
        )),
        Some(4) => Err(
            "The card did not read back the same. It may be worn out or not its stated size."
                .into(),
        ),
        // What pkexec returns when the prompt is dismissed or refused.
        Some(126 | 127) => Err("Not written: permission was not given.".into()),
        _ => Err(format!("The write did not finish. {}", said(&done.stderr))),
    }
}

/// What a command printed as it failed.
fn said(stderr: &[u8]) -> String {
    String::from_utf8_lossy(stderr).trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const LSBLK: &str = r#"{"blockdevices": [
      {"path":"/dev/sda","size":31914983424,"rm":true,"hotplug":true,"tran":"usb","type":"disk","model":"STORAGE DEVICE  ","mountpoints":[null],
       "children":[{"path":"/dev/sda1","size":268435456,"rm":true,"hotplug":true,"tran":null,"type":"part","model":null,"mountpoints":["/run/media/me/COGWARE"]}]},
      {"path":"/dev/nvme0n1","size":2000398934016,"rm":false,"hotplug":false,"tran":"nvme","type":"disk","model":"SSD","mountpoints":[null],
       "children":[{"path":"/dev/nvme0n1p2","size":1,"rm":false,"hotplug":false,"tran":null,"type":"part","model":null,"mountpoints":["/"]}]},
      {"path":"/dev/sdb","size":64000000000,"rm":true,"hotplug":true,"tran":"usb","type":"disk","model":"Live USB","mountpoints":[null],
       "children":[{"path":"/dev/sdb1","size":1,"rm":true,"hotplug":true,"tran":null,"type":"part","model":null,"mountpoints":["/boot/efi"]}]},
      {"path":"/dev/sdc","size":4000787030016,"rm":true,"hotplug":true,"tran":"usb","type":"disk","model":"Backup","mountpoints":[null]},
      {"path":"/dev/sdd","size":0,"rm":true,"hotplug":true,"tran":"usb","type":"disk","model":"Empty reader","mountpoints":[null]},
      {"path":"/dev/mmcblk0","size":15931539456,"rm":false,"hotplug":false,"tran":"mmc","type":"disk","model":null,"mountpoints":[null]},
      {"path":"/dev/mmcblk1","size":31268536320,"rm":false,"hotplug":false,"tran":"mmc","type":"disk","model":null,"mountpoints":[null]},
      {"path":"/dev/mmcblk1boot0","size":4194304,"rm":false,"hotplug":false,"tran":"mmc","type":"disk","model":null,"mountpoints":[null]},
      {"path":"/dev/sde","size":64000000000,"rm":true,"hotplug":true,"tran":"usb","type":"disk","model":"Pool","mountpoints":[null],
       "children":[{"path":"/dev/sde1","size":1,"rm":true,"hotplug":true,"tran":null,"type":"part","model":null,"fstype":"zfs_member","mountpoints":[null]}]},
      {"path":"/dev/sdf","size":64000000000,"rm":true,"hotplug":true,"tran":"usb","type":"disk","model":"Data","mountpoints":[null],
       "children":[{"path":"/dev/sdf1","size":1,"rm":true,"hotplug":true,"tran":null,"type":"part","model":null,"fstype":"ext4","mountpoints":["/var/lib/thing"]}]}
    ]}"#;

    #[test]
    fn only_cards_are_offered_never_a_system_or_backup_disk() {
        let drives = parse(LSBLK);
        let nodes: Vec<&str> = drives.iter().map(|d| d.device.as_str()).collect();
        assert_eq!(nodes, ["/dev/sda", "/dev/mmcblk0"]);
        assert_eq!(drives[0].mounted, ["/dev/sda1"]);
        assert_eq!(drives[0].label(), "STORAGE DEVICE, 29.7 GB (/dev/sda)");
        assert_eq!(drives[1].label(), "Card, 14.8 GB (/dev/mmcblk0)");
        assert!(parse("not json").is_empty());
    }
}
