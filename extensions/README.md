# Studio providers

Builder and Stagehand are first-party Cargo packages. Both declare host API 1 and keep project schema 1. Package versions describe the provider code and evolve independently of the Studio release. Opening a saved project needs no migration.

* Builder owns the kit, dimensions in metres, mesh rules and floor data checks.
* Stagehand owns transcript and receipt types, follow-up target matching and outgoing credential masking. Historical targets never grant permission to edit.
* Studio binds the manifests to its native and browser panels, validates edits against the active document and handles undo. Both packages are linked into Studio. Users can disable them individually at runtime. Neither package depends on the engine, renderer or window.

Run `cargo test --locked -p schema-studio-extensions -p schema-builder -p schema-stagehand` for the portable contracts. Run the Studio suite for document changes, permissions, platform hooks and UI behavior.
