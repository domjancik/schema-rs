//! One patch calculation shared by validation and frame placement.
use crate::model::{Fixture, OutputConfig, Project, Result};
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
pub fn spans(project: &Project, fixture: &Fixture) -> Result<Vec<Span>> {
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
