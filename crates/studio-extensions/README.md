# Studio provider activation

The [registry](src/lib.rs) is a dependency-free Rust package shared by native and browser Studio. The [Studio adapter](../../apps/studio/src/extensions.rs) connects manifests to compiled panel, action, Stage and persistence callbacks. The headless engine does not link this package. The host accepts trusted compiled providers only. A project cannot install executable code or grant itself a permission.

## Register a provider

1. Use a permanent qualified identifier such as `vendor.notes`. New providers dispatch actions as `vendor.notes:action`. Only the host's reserved manifest list may allocate short prefixes. Existing Builder, Stagehand and sharing buttons retain their command strings.
2. Declare a nonempty package version, an inclusive host API range, a nonzero project schema, required provider IDs, platform support and a unique panel name. Platform declarations govern editor activation. They do not change the project's playback dependencies.
3. Register callbacks on the Studio side. Declare any object kinds, reference fields and protected extension records there. Render resources stay in Stage. Route edits through Studio's validated document operations and history.
4. Exercise both platforms and both dependency orders. Try missing, disabled, cyclic and incompatible dependencies, then open a compatible project. Keep extension errors visible to Manage extensions. Only registered providers can own panels and route commands.

## State transitions

Discovery rejects unsupported platforms and API ranges, reserved names and duplicate IDs. A conflicting ordinary provider cannot claim a built-in command or hide a core panel. Duplicate IDs are ambiguous and reject all claimants. The registry then resolves the dependency graph regardless of discovery order.

The session selects a subset of registered modules. Opening a project temporarily suspends providers with incompatible records and their dependents. A later compatible project can restore them if their prerequisites are still enabled. Turning off a prerequisite while a dependent is suspended prevents the dependent from returning until explicitly enabled again. A normal toggle refuses to turn off a prerequisite while its dependent is running.

Suspending a provider preserves its document bytes and panel location. Trusted format readers may still guard references while an editor is off. The registry itself never receives project contents or service credentials.

## Verification

Run `cargo test --locked -p schema-studio-extensions` for independent manifest and lifecycle checks. Run `cargo test --locked -p atelier --lib extensions::` for dispatch and data protection. After assembling Studio, run `node --test --test-name-pattern=providers release/workspace.test.cjs` from `apps/studio` with the test browser dependencies available. The browser test checks four activation profiles and verifies that toggling Builder restores the original geometry without a history entry or an API request.
