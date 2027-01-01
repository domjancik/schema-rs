#[cfg(target_os = "windows")]
mod access;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tier_tests;
pub fn headless() {
    let link = Link::new();
    let mut tick = 0;
    for _ in 0..700 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        if let Some(r) = link.poll() {
            tick = r.tick
        }
    }
    println!("{tick}");
}
mod authoring;
#[cfg(not(target_arch = "wasm32"))]
mod package_check;
#[cfg(not(target_arch = "wasm32"))]
pub use package_check::check_workspace;
// Only the integrated desktop pilot sets this at compile time. A project,
// shortcut or runtime environment cannot opt the binary back into output.
pub const CAPTURE_REVISION: Option<&str> = if cfg!(target_arch = "wasm32") {
    None
} else {
    option_env!("SCHEMA_CAPTURE_REVISION")
};
pub(crate) const CAPTURE_NOTICE: &str = "Studio preview · local output disabled";
mod base_colors;
mod bench;
mod block;
mod bridge;
mod browser;
mod builder;
mod capture;
mod cloud;
mod color_input;
mod color_picker;
mod command_ui;
mod commands;
mod construction;
mod desk_ui;
#[cfg(feature = "dev-reload")]
pub mod dev_reload;
mod display;
mod drawing;
mod drivers;
mod drops;
mod edit;
mod embedded;
mod engine;
mod extensions;
mod fixture_views;
mod geometry;
mod gpu;
mod guide;
mod handheld;
mod help;
mod hierarchy;
mod host;
mod ink;
mod inline;
mod input;
mod inspector;
mod instruments;
#[cfg(test)]
mod interaction_tests;
mod keyboard;
mod layers;
mod layout;
mod map_add;
mod map_art;
mod map_selection;
mod menu;
mod models;
mod monitors;
mod motion;
mod navigation;
mod node;
mod operator;
mod palette;
mod pane_menu;
mod panel_kit;
mod panels;
mod phone;
mod picker;
mod pixel;
mod ports;
mod quick;
mod readout;
mod reference;
mod references;
mod repatch;
mod rig_panels;
mod saved;
mod saved_ui;
mod scenery;
mod scenery_gpu;
mod schedule;
mod scroll;
mod select_block;
mod selection;
mod session_panels;
mod signals;
mod smart;
mod stage;
mod stagehand;
mod storage;
mod text_edit;
mod timeline;
mod tools_panel;
mod touch;
mod transport;
mod tree;
pub mod ui_core;
mod view;
use drawing::*;
use edit::*;
use engine::*;
use geometry::*;
use glam::{Mat4, Vec2 as P, Vec3 as V, vec2 as p, vec3 as v};
pub use host::*;
use input::*;
use layout::*;
use schema_rs::{
    engine::Command,
    model::{DebugFocus, Node, Project, Stack},
    runtime::EngineSession,
    scenic,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use storage::*;
const MINT: u32 = 0x72dec2;
const WHITE: u32 = 0xe9effc;
const DIM: u32 = 0xa5b4c9;
const MUTED: u32 = 0x8394ae;
const EDGE: u32 = 0x293446;
const BG: u32 = 0x0b1019;
const BASE: u32 = 0x121a27;
const HOVER: u32 = 0x202f42;
const LILAC: u32 = 0xb5a1ff;
const BLUE: u32 = 0x77b9fe;
const ROSE: u32 = 0xf29cce;
const DANGER: u32 = 0xff7979;
const GOLD: u32 = 0xffc17a;
const DIR: &str = "__director";
fn tint(key: &str) -> u32 {
    block::theme(key).1
}
const LOOK_MODIFIER: &str = "Modify.Look";
fn title(key: &str) -> String {
    match key {
        LOOK_MODIFIER => "Look Modifier",
        crate::layers::ABOVE => "Layer above",
        "Create.Value.FixtureIndex" => "Fixture index",
        "Create.Value.Audio.BPM" => "Audio BPM",
        "Create.Value.Controller.Index" => "Controller index",
        "Create.Color" => "Solid color",
        "Convert.Value.ToColor" => "To color",
        "Modify.Color.Dim" => "Dim color",
        "Create.Value.LFO" => "Oscillator",
        "Modify.Value.Map" => "Map range",
        schema_rs::recipes::BOUNDS => "Group bounds",
        "Create.Color.Pixel.Pulse" => "Pixel pulse",
        "Create.Color.Pixel.Distance" => "Pixel distance",
        "Assign.Global.Color" => "Set global color",
        "Create.Value.Control" => "Controller",
        "Script.Value" => "Expression",
        "Spatial.Axis" => "Spatial axis",
        _ => key.rsplit('.').next().unwrap_or(key),
    }
    .to_owned()
}
fn short(s: &str, max: usize) -> String {
    if s.chars().count() > max {
        let mut a = s.chars().take(max.saturating_sub(1)).collect::<String>();
        a.push('…');
        a
    } else {
        s.into()
    }
}
fn col(x: &str) -> u32 {
    u32::from_str_radix(x.trim_start_matches('#').get(..6).unwrap_or(""), 16).unwrap_or(MINT)
}
mod controller_bindings;
mod surface;
