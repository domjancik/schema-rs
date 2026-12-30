//! Historical targets describe an applied edit. They are never live links or
//! an authority to edit. Local follow-ups re-resolve the current effect.
use super::*;

pub(super) use schema_stagehand::{Applied, Change, Effect, Kind};

pub(super) fn changed(before: &Doc, after: &Doc) -> Option<Effect> {
    Effect::changed(
        &managed::cues(before),
        managed::cues(after),
        &spatial::paths(before),
        spatial::paths(after),
    )
}
