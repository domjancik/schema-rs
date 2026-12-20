//! Read cached USB descriptors only. Never touch tty devices, drivers or OLA.
use super::{Device, Result};
use std::{fs, io::ErrorKind, path::Path};

fn descriptor(path: &Path, name: &str) -> Result<String> {
    match fs::read_to_string(path.join(name)) {
        Ok(s) => Ok(s
            .trim()
            .chars()
            .filter(|c| !c.is_control())
            .take(256)
            .collect()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(format!("Cannot read USB {name}: {e}")),
    }
}
pub(super) fn enumerate(root: &Path) -> Result<Vec<Device>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(root).map_err(|e| format!("USB discovery unavailable: {e}"))? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if descriptor(&path, "idVendor")? != "0403" {
            continue;
        }
        let serial = descriptor(&path, "serial")?;
        if serial.is_empty() {
            continue;
        }
        if found.len() >= 256 {
            return Err("Too many FTDI devices".into());
        }
        let product = descriptor(&path, "product")?;
        found.push(Device {
            serial,
            description: if product.is_empty() {
                "FTDI USB".into()
            } else {
                product
            },
            device_type: 3, // FT_DEVICE_UNKNOWN: sysfs does not provide a D2XX type.
        });
    }
    found.sort_by(|a, b| a.serial.cmp(&b.serial));
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn remote_discovery_reads_only_serialized_ftdi_descriptors() {
        let root = std::env::temp_dir().join(format!(
            "schema-descriptors-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        assert!(enumerate(&root).is_err());
        fs::create_dir(&root).unwrap();
        assert!(enumerate(&root).unwrap().is_empty());
        for (port, vendor, serial) in [
            ("1", "0403", "B"),
            ("2", "1234", "C"),
            ("3", "0403", ""),
            ("4", "0403", "A\n"),
        ] {
            let path = root.join(port);
            fs::create_dir(&path).unwrap();
            fs::write(path.join("idVendor"), vendor).unwrap();
            fs::write(path.join("serial"), serial).unwrap();
        }
        fs::write(root.join("4/product"), "USB DMX\n").unwrap();
        let result = enumerate(&root).unwrap();
        fs::remove_dir_all(root).unwrap();
        assert_eq!(result.len(), 2);
        assert_eq!(result[0].serial, "A");
        assert_eq!(result[0].description, "USB DMX");
        assert_eq!(result[1].description, "FTDI USB");
    }
}
