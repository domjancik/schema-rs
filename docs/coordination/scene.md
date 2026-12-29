# Scene and extension documents

The [integration plan](../studio-integration-plan.md) sets the target. This note records the current shared interface in [scene.rs](../../src/scene.rs).

## Editing

Work on a clone of the current Studio document. A scene node ID belongs to `Project.scene.nodes`. Its optional `fixture` string points to one real fixture ID. Keep references by ID across renames and list reordering. Call `Project::ensure_fixture_node` only when a fixture needs a scene node. An existing project can keep all fixtures unlinked.

1. Create a node with `Node::new` and `Scene::insert`. Store the returned ID. The node kind identifies the provider's representation and `data` contains its JSON parameters.
2. Use `world` and `set_world` for Stage operations. Use `local` for parent-relative edits. Positions use metres and rotations use fixed-axis XYZ turns. Scale is positive. Descendant offsets inherit scale. A linked fixture keeps its physical dimensions.
3. Use `reparent(child, Some(parent), true)` to keep the world pose. Pass `None` to detach. Cycles, missing links and transforms requiring shear fail. Removing a node promotes its immediate children to its parent and preserves their world poses. Duplicating a subtree with fixtures requires a provider to allocate new fixture IDs and remap all links.
4. Commit the whole candidate once. Studio reconciles linked fixture edits in world space, projects descendant poses, aligns unchanged managed Aim stacks and validates the document. Discard the candidate on error. Headless clients submit `Command::SetScene` with the expected revision. In a batch, apply fixture changes before the scene.

## Evaluation

`Scene::world` returns the authored world pose. For the viewport, `Scene::evaluated_world` takes a lookup from fixture ID to optional position and rotation. Explicit bank channels override the respective world components. Components without overrides follow the resolved parent, including through nodes without fixtures.

The engine resolves inherited fixture poses in its transient snapshot after evaluating all fixture banks. This keeps bank ordering independent of scene parenting and avoids writing samples to history or adding physical channels. It does not rerun already evaluated spatial stacks or rewrite encoded output.

## Saving and reopening

- Ordinary JSON bundles store `project.scene`. Empty legacy projects omit it. A folder lists optional scene and extension entries in `schema.json`, with `config/scene.json` for the graph and `extensions/<namespace>/state.json` for each provider.
- Use `extension(namespace, version)`, `extension_mut` and `remove_extension`. An absent version entry means schema 1. An incompatible provider must leave the document intact. Provider namespaces use lowercase letters, digits, hyphens and underscores in dot-separated segments.
- Unknown providers survive as JSON values without executing code. Round trips preserve JSON meaning and normalize whitespace. Keep credentials, transient selections and rendered caches outside the document.
- The scene format version is independent of provider schemas. Unknown scene formats, duplicate fixture links, invalid transforms and missing listed files fail validation. Opening a document never depends on instantiating Builder or Stagehand.

Engine regression cases live in [scene/tests.rs](../../src/scene/tests.rs). Studio history and rehydration coverage lives in [authoring/tests.rs](../../apps/studio/src/authoring/tests.rs).
