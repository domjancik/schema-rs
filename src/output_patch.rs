//! One patch calculation shared by validation and frame placement.
use crate::model::{Fixture, OutputConfig, OutputTransport, Project, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

pub fn default_capacity() -> u16 {
    512
}
pub fn is_default_capacity(value: &u16) -> bool {
    *value == 512
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Destination {
    pub target: String,
    #[serde(default = "default_capacity")]
    pub channels_per_universe: u16,
}

fn validate_target(target: &str) -> Result<std::net::SocketAddr> {
    let address: std::net::SocketAddr = target
        .parse()
        .map_err(|_| "Art-Net target must be a numeric IP:port")?;
    if !address.is_ipv4()
        || address.port() == 0
        || address.ip().is_unspecified()
        || address.ip().is_multicast()
        || address.ip() == std::net::Ipv4Addr::BROADCAST
    {
        return Err("Art-Net requires an explicit unicast IPv4 target and nonzero port".into());
    }
    Ok(address)
}
pub fn validate_outputs(config: &OutputConfig) -> Result<()> {
    if !(1..=44).contains(&config.fps) {
        return Err("Output FPS must be 1..44".into());
    }
    if config.universe > 32767
        || config.device.len() > 64
        || !config
            .device
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
    {
        return Err("Invalid USB device serial or universe".into());
    }
    if config.transport == OutputTransport::OpenDmx && (config.device.is_empty() || config.fps > 40)
    {
        return Err("Open DMX requires a device serial and1..40 FPS".into());
    }

    if ![510, 512].contains(&config.channels_per_universe) || config.destinations.len() > 64 {
        return Err(
            "Art-Net packing must use 510 or 512 channels and at most 64 destinations".into(),
        );
    }
    let mut addresses = HashSet::from([validate_target(&config.target)?]);
    for (id, destination) in &config.destinations {
        if !crate::plugins::valid_name(id)
            || ![510, 512].contains(&destination.channels_per_universe)
        {
            return Err("Invalid Art-Net destination ID or packing (510 or 512 channels)".into());
        }
        if !addresses.insert(validate_target(&destination.target)?) {
            return Err("Art-Net destinations must have distinct IP:port endpoints; share one destination ID for a controller".into());
        }
    }
    Ok(())
}
pub fn capacity(project: &Project, fixture: &Fixture) -> Result<usize> {
    if fixture.output.is_empty() {
        return Ok(project.output.channels_per_universe as usize);
    }
    project
        .output
        .destinations
        .get(&fixture.output)
        .map(|d| d.channels_per_universe as usize)
        .ok_or_else(|| {
            format!(
                "Unknown output destination '{}' for {}",
                fixture.output, fixture.name
            )
        })
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    pub universe: u16,
    /// Zero-based physical DMX slot.
    pub start: usize,
    /// Byte offset in the fixture encoder's uninterrupted pixel stream.
    pub offset: usize,
    pub length: usize,
}
/// Evaluate this fixture for preview without assigning any physical channels.
/// A colon cannot occur in a destination ID, so older engines reject the
/// project instead of silently routing it to the default output.
pub const NO_OUTPUT: &str = ":none";

pub fn spans(project: &Project, fixture: &Fixture) -> Result<Vec<Span>> {
    if fixture.output == NO_OUTPUT {
        if fixture.universe != 0 || fixture.address != 1 {
            return Err("Unpatched fixture must have neutral address U0/1".into());
        }
        // Preview encoding still needs a valid DMX model.
        project.footprint(fixture)?;
        return Ok(Vec::new());
    }
    let size = capacity(project, fixture)?;
    if ![510, 512].contains(&size)
        || fixture.address == 0
        || fixture.address as usize > size
        || fixture.universe > 32767
    {
        return Err(format!("Invalid channel range for {}", fixture.name));
    }
    let count = project.footprint(fixture)?;
    let start = fixture.address as usize - 1;
    let last = fixture.universe as usize + (start + count.saturating_sub(1)) / size;
    if last > 32767 {
        return Err(format!(
            "Fixture {} exceeds Art-Net universe 32767",
            fixture.name
        ));
    }
    let mut spans = Vec::new();
    let (mut offset, mut channel, mut universe) = (0, start, fixture.universe);
    while offset < count {
        let length = (size - channel).min(count - offset);
        spans.push(Span {
            universe,
            start: channel,
            offset,
            length,
        });
        offset += length;
        channel = 0;
        if offset < count {
            universe += 1;
        }
    }
    Ok(spans)
}
pub fn write(universes: &mut BTreeMap<u16, Vec<u8>>, spans: &[Span], bytes: &[u8]) {
    for span in spans {
        let buffer = universes
            .entry(span.universe)
            .or_insert_with(|| vec![0; 512]);
        buffer[span.start..span.start + span.length]
            .copy_from_slice(&bytes[span.offset..span.offset + span.length]);
    }
}

/// A contiguous run previously assigned but no longer owned on this physical endpoint.
/// Deliberately contains no replacement bytes: the sender owns hold, release and blackout.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct VacatedSpan {
    pub target: String,
    pub universe: u16,
    pub start: usize,
    pub length: usize,
}

pub struct RepatchPlan {
    pub vacated: Vec<VacatedSpan>,
    pub(crate) base: Project,
    pub(crate) next: Project,
}

fn occupancy(p: &Project) -> Result<BTreeMap<(String, u16), [bool; 512]>> {
    let mut map = BTreeMap::new();
    for f in &p.fixtures {
        for span in spans(p, f)? {
            let (target, universe) = if p.output.transport == crate::model::OutputTransport::OpenDmx
            {
                if !f.output.is_empty() || span.universe != p.output.universe {
                    continue;
                }
                (format!("usb:{}", p.output.device), 0)
            } else {
                let endpoint = if f.output.is_empty() {
                    &p.output.target
                } else {
                    &p.output.destinations[&f.output].target
                };
                (validate_target(endpoint)?.to_string(), span.universe)
            };
            map.entry((target, universe)).or_insert([false; 512])
                [span.start..span.start + span.length]
                .fill(true);
        }
    }
    Ok(map)
}

fn compatible_show(base: &Project, next: &Project) -> bool {
    fn show(p: &Project) -> Option<&serde_json::Map<String, serde_json::Value>> {
        p.authoring.as_ref()?.show.as_ref()
    }
    fn members(value: Option<&serde_json::Value>) -> Option<HashSet<&str>> {
        let Some(value) = value else {
            return Some(HashSet::new());
        };
        let ids = value.as_array()?;
        let set: HashSet<_> = ids.iter().map(|id| id.as_str()).collect::<Option<_>>()?;
        (set.len() == ids.len()).then_some(set)
    }
    let (old, new) = (show(base), show(next));
    if old == new {
        return true;
    }
    let (Some(a), Some(b)) = (old, new) else {
        return false;
    };
    if a.keys()
        .chain(b.keys())
        .any(|k| k != "managed" && a.get(k) != b.get(k))
    {
        return false;
    }
    let (Some(before), Some(after)) = (members(a.get("managed")), members(b.get("managed"))) else {
        return false;
    };
    let old_ids: HashSet<_> = base.fixtures.iter().map(|f| f.id.as_str()).collect();
    let new_ids: HashSet<_> = next.fixtures.iter().map(|f| f.id.as_str()).collect();
    before != after
        && before.is_subset(&old_ids)
        && after.is_subset(&new_ids)
        && before.difference(&after).all(|id| !new_ids.contains(id))
        && after.difference(&before).all(|id| !old_ids.contains(id))
}

/// Review a complete candidate without touching playback. Retained fixture programs
/// are edited via normal content commands. New fixtures can include their stacks.
pub fn plan_repatch(project: &Project, next: &Project) -> Result<RepatchPlan> {
    if project.output.enabled != next.output.enabled
        || project.director != next.director
        || project.map_images != next.map_images
        || project.dimming != next.dimming
        || project.name != next.name
        || !compatible_show(project, next)
        || project
            .content
            .iter()
            .any(|(id, layers)| next.content.get(id).is_some_and(|v| v != layers))
    {
        return Err(
            "Repatch cannot change arming, retained programs, Show, dimming or project identity"
                .into(),
        );
    }
    next.validate()?;
    let after = occupancy(next)?;
    let mut vacated = vec![];
    for (key, old) in occupancy(project)? {
        let new = after.get(&key).unwrap_or(&[false; 512]);
        let mut start = None;
        for i in 0..=512 {
            if i < 512 && old[i] && !new[i] {
                start.get_or_insert(i);
            } else if let Some(first) = start.take() {
                vacated.push(VacatedSpan {
                    target: key.0.clone(),
                    universe: key.1,
                    start: first,
                    length: i - first,
                });
            }
        }
    }
    Ok(RepatchPlan {
        base: project.clone(),
        next: next.clone(),
        vacated,
    })
}
