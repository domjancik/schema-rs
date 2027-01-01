// Cargo preview builds can share a target cache across worktrees.
const _: Option<&str> = option_env!("SCHEMA_PREVIEW_REVISION");

#[cfg(feature = "native")]
pub mod agent_interface;
#[cfg(feature = "output-drivers")]
pub mod artnet;
pub mod engine;
#[cfg(feature = "remote")]
mod installation_preview;
pub mod map_images;
pub mod model;
#[cfg(feature = "native")]
pub mod project;
pub mod recipes;
#[cfg(feature = "remote")]
pub mod remote;
pub mod saved;
pub mod scene;
pub mod scenic;
#[cfg(feature = "native")]
pub mod server;
#[cfg(feature = "native")]
pub mod startup;
#[cfg(feature = "native")]
pub mod tui;
pub mod usage;

#[cfg(feature = "native")]
mod block_icons;

pub mod lighting;
pub mod live;
mod motion;
mod native;
pub mod session;

pub mod inputs;
pub mod instrument_package;
pub mod position_takeover;

#[cfg(feature = "native")]
pub mod io;

pub mod plugins;

pub mod pixel_extension;
#[cfg(feature = "native")]
pub mod plugin_host;

pub mod output_design;
pub mod parameters;
pub mod performance;
pub mod show;

#[cfg(feature = "native")]
pub mod project_library;

#[cfg(feature = "native")]
mod web_product;

#[cfg(feature = "native")]
pub mod desktop;

#[cfg(feature = "native")]
mod scene_preview;

#[cfg(feature = "output-drivers")]
pub mod open_dmx;

pub mod dmx_test;

mod clock;
pub mod runtime;
pub mod wire;

pub mod bundle;
pub mod history;

pub mod migrations;

pub mod storage_formats;

pub mod inspection;

pub mod dimming_clock;

pub mod logs;

pub mod library;
#[cfg(feature = "native")]
pub mod library_api;

pub mod output_patch;

pub mod spatial;

pub mod bindings;
pub mod project_folder;
pub mod surface;
pub mod surface_tabs;
pub mod timeline;
