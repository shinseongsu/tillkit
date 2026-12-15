//! Sample the macOS registry without opening the device or printing identifiers.
use roxmltree::{Document, Node};
use std::{
    env,
    process::{Command, ExitCode},
    thread,
    time::{Duration, Instant},
};

#[derive(Debug, PartialEq)]
enum Sample {
    Absent,
    Single(u64),
    Multiple,
    MissingId,
}

fn integer(dict: Node<'_, '_>, key: &str) -> Option<u64> {
    let mut fields = dict.children().filter(Node::is_element);
    while let Some(name) = fields.next() {
        let value = fields.next()?;
        if name.has_tag_name("key") && name.text() == Some(key) && value.has_tag_name("integer") {
            return value.text()?.parse().ok();
        }
    }
    None
}

fn parse_registry(xml: &str, vid: u16, pid: u16) -> Result<Sample, &'static str> {
    // ioreg emits the Apple plist DOCTYPE. No external entity resolver is installed.
    let opts = roxmltree::ParsingOptions {
        allow_dtd: true,
        ..Default::default()
    };
    let doc = Document::parse_with_options(xml, opts).map_err(|_| "Invalid registry XML")?;
    let array = doc
        .root_element()
        .first_element_child()
        .filter(|node| node.has_tag_name("array"))
        .ok_or("Expected a registry array")?;
    let mut devices = array.children().filter(|node| {
        node.has_tag_name("dict")
            && integer(*node, "idVendor") == Some(vid.into())
            && integer(*node, "idProduct") == Some(pid.into())
    });
    let Some(device) = devices.next() else {
        return Ok(Sample::Absent);
    };
    if devices.next().is_some() {
        return Ok(Sample::Multiple);
    }
    Ok(integer(device, "IORegistryEntryID").map_or(Sample::MissingId, Sample::Single))
}

fn summarize(samples: &[Sample]) -> &'static str {
    if samples.contains(&Sample::Multiple) {
        "multiple matches"
    } else if samples.contains(&Sample::MissingId) {
        "missing registry ID"
    } else if samples.iter().all(|s| *s == Sample::Absent) {
        "absent"
    } else if samples.windows(2).all(|w| w[0] == w[1]) {
        "same registry entry"
    } else {
        "changed"
    }
}

fn run() -> Result<ExitCode, &'static str> {
    let mut args = env::args().skip(1).map(|v| u16::from_str_radix(&v, 16));
    let (Some(Ok(vid)), Some(Ok(pid)), None) = (args.next(), args.next(), args.next()) else {
        return Err("Expected two hexadecimal IDs: VID PID");
    };
    if !cfg!(target_os = "macos") {
        return Err("Requires macOS");
    }
    let start = Instant::now();
    let mut samples = Vec::with_capacity(61);
    for i in 0..61 {
        thread::sleep(Duration::from_millis(500 * i).saturating_sub(start.elapsed()));
        let output = Command::new("/usr/sbin/ioreg")
            .args(["-a", "-r", "-c", "IOUSBHostDevice", "-d", "1"])
            .output()
            .map_err(|_| "Cannot run ioreg")?;
        if !output.status.success() {
            return Err("Cannot read macOS USB registry");
        }
        let xml = std::str::from_utf8(&output.stdout).map_err(|_| "Invalid registry encoding")?;
        samples.push(parse_registry(xml, vid, pid)?);
    }
    let result = summarize(&samples);
    let count = samples.iter().filter(|s| **s != Sample::Absent).count();
    println!("{result} ({count}/{} samples with a match)", samples.len());
    Ok(if result == "same registry entry" {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn main() -> ExitCode {
    run().unwrap_or_else(|error| {
        eprintln!("{error}");
        ExitCode::from(2)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use Sample::*;

    #[test]
    fn registry_filters_both_ids_and_nested_properties() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><array>
<dict><key>idVendor</key><integer>1</integer><key>idProduct</key><integer>3</integer></dict>
<dict><key>idVendor</key><integer>2</integer><key>idProduct</key><integer>2</integer></dict>
<dict><key>idVendor</key><integer>1</integer><key>idProduct</key><integer>2</integer>
<key>inner</key><dict><key>IORegistryEntryID</key><integer>9</integer></dict>
<key>IORegistryEntryID</key><integer>4294967300</integer></dict>
</array></plist>"#;
        assert_eq!(parse_registry(xml, 1, 2), Ok(Single(4294967300)));
        assert_eq!(parse_registry(xml, 1, 3), Ok(MissingId));
        assert_eq!(parse_registry(xml, 3, 2), Ok(Absent));
        assert_eq!(
            parse_registry(
                &xml.replace("<integer>3</integer>", "<integer>2</integer>"),
                1,
                2
            ),
            Ok(Multiple)
        );
        assert!(parse_registry("<plist/>", 1, 2).is_err());
    }

    #[test]
    fn reports_registration_changes() {
        assert_eq!(summarize(&[Single(1), Single(1)]), "same registry entry");
        assert_eq!(summarize(&[Absent, Absent]), "absent");
        assert_eq!(summarize(&[Single(1), Absent, Single(1)]), "changed");
        assert_eq!(summarize(&[Absent, Single(1)]), "changed");
        assert_eq!(summarize(&[Single(1), Single(2)]), "changed");
        assert_eq!(summarize(&[Multiple]), "multiple matches");
        assert_eq!(summarize(&[MissingId]), "missing registry ID");
    }
}
