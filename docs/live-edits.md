# Portable live edits

Both Engine and EngineSession expose these synchronous Rust methods. The application owns the frame clock, edit selection, gesture lifetime and sender. These calls do not add HTTP routes or change saved project schemas.

## Color gestures

Resolve the authored tree through Engine::project or EngineSession::publication().project. For an active Show use show_project(), which returns the current staged Project including Transition.Fade branches. A staged target uses runtime IDs. Resolve them again on a cue switch or adoption. Never use a staged ID to edit a saved cue.

Create performance::ParameterTarget with fixture (or "__director"), zero-based layer, recursive node ID, behavior and property key. Driver nodes use their own ID. Use preview_color(expected_revision, show, target, color) or preview_colors(expected_revision, show, &targets, color). The latter validates a selection before applying any sample. Colors accept #RRGGBB or #RRGGBBAA. Updates accumulate across targets and coalesce per property. The next evaluation overlays colors after normal driver evaluation. Driver results retain normal latch timing. Time, fades and gains advance normally.

Call clear_color_preview() on cancel, gesture loss, selection replacement or release. This removes both sets of overrides and reveals current underlying values. No project command, history entry or persistent override is created by sampling. Snapshots may still contain a rendered frame. A cue change clears staged overrides. The application should discard queued samples when the target graph changes.

For an authored commit send SetProperty commands in a single revision-checked Batch (up to 512) and clear the preview. A saved Show edit uses SetAuthoring against the authored cue. Regular authored edits still have normal Show invalidation semantics. A transient gesture does not write authored content.

## Repatch

Build a draft separately. Call output_patch::plan_repatch(&base, &draft) in the same plugin context as validation. Keep the base revision with the plan. Existing stacks, Show, Director, project name, dimming and output arming must stay unchanged. New fixtures may have content. The sole Show exception is a membership change in show.managed for newly added or removed fixture IDs. Both lists must contain unique, valid IDs. Omission means empty. Retained membership and all cue data must remain unchanged. Model definitions, addressing, removal and endpoint changes are validated together. Use normal content commands for changes to retained stacks.

Review plan.vacated. Each span has target (physical IPv4:port or usb:SERIAL), universe (zero for the physical USB stream), zero-based start and length. Reused slots are excluded. Spans describe coverage, never a safe value. The sender owns any deliberate hold or explicit replacement bytes, including retired universes. Honor blackout over hold. Do not transmit padded capture buffers blindly.

On the owning thread call apply_repatch(plan, expected_revision) immediately before advance or tick. Publish the first fully evaluated frame together with the new routing. Never send a previous frame using the new patch. A stale revision or different base fails without applying changes. Applying validates and prepares the live and staged graphs synchronously, so allow preparation time for large projects. Active Show and unchanged source state survive a successful repatch. One undo restores the previous authored project.
