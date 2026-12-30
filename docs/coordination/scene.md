# Scene and extension documents

The [integration plan](../studio-integration-plan.md) sets the target. This note records the current shared interface in [scene.rs](../../src/scene.rs).

## Editing

**Stage selection** — Click a lamp, then Shift-click other lamps to add or remove them. Use the box, circle or lasso icons in the Stage strip to select projected lamp centres. For a circle, drag from its centre to its edge. Hold Shift while starting a stroke to add to the current set. Escape cancels. Each gesture returns to orbit and direct manipulation on release. An empty shape leaves the previous selection intact. Area selection excludes virtual helpers and stage geometry. The selected lights feed Studio’s fixture group. Choose **Selected** in Stagehand to limit proposals to that group. The selection gesture itself does not edit a project or record an undo step.

Use **Commands → Shortcuts** or **Ctrl+,** (Cmd+, on Mac) and search for “Rotate tool”, “Toggle drag to move”, “Toggle grid” or “Toggle clean view”. The Stage tooltips and layer menus follow your saved choices. Bindings stay on this device and never enter the project or its undo history. Stage defaults use W/E/R for Move, Rotate and Scale or Stretch, Shift+H for clean view, Alt+1 through Alt+6 for layers and Alt+7/8/9/0 for Diagram, Solid, Lighting and Presentation. Escape restores controls.

With Builder open, point at the Stage or focus the Builder panel to switch tools. The original W/E/R and Shift+H actions still work in the editor outside the Stage context. Studio asks before reassigning other occupied keys. Disable Builder to hide its tool bindings while keeping the core Stage commands. Test with `node --test --test-name-pattern=shortcuts release/workspace.test.cjs` from `apps/studio` against the packaged site.

Drag the body of an object to move it on the ground plane. Switch the handles with **W** for Move, **E** for Rotate and **R** for Stretch on boxes or Scale on other meshes. Alt + wheel over Stage cycles the available tools. The Drag to move switch leaves the handles active when body dragging is off.

### Import a GLB module

Choose **+ GLB** in Builder and pick a static, self-contained GLB. In native builds outside Windows, arm **+ GLB** and drop the file on Studio. The Stage scenery viewer stays separate. A viewer-only load does not add anything to the project.

Builder places the file’s default scene as a single object with a bottom-centre pivot. Use metres and Y up. Mesh transforms, material textures and alpha masks use the same GLB reader as Stage. Cameras, embedded lights and animation are not imported as Schéma controls. Add Schéma lights as children. Use **Project** to drag another instance. Each placement has its own transform and can be mirrored or parented.

The object type is `glb`. Its `data.resource` references `schema.builder/<digest>.glb` in the engine bundle. Instances share the source bytes and decoded textures. Removing the last object does not purge the embedded file. Review the source file before sharing. The total resource budget is 8 MiB including the Temple kit. On the integration preview, [hosted sharing](hosting.md#large-project-resources) transfers resource sets above 256 KiB separately from the 2,000,000-byte document. Use **Projects → Save portable** for an offline handoff.

### Reuse project assemblies

Builder **Kit** offers the bundled parts. Select **Project** to list reusable modules and groups in the current scene. Search by name or type in either tab. Press Enter to filter, or use × to clear. Try “pillar” for columns or “entrance” for doors. Changing tabs retains the search.

Drag a result onto Stage or tap to place it near the camera centre. A project copy uses the source’s authored world orientation and scale. Its root is detached from the old parent. Descendants stay attached to the new root, including independent, unpatched copies of lights. The placement guide shows the root footprint. The library reads the current project, so removing the source removes its listing. Standalone fixtures and arbitrary external files are outside this library.

### Repeat an assembly

Select the root in Builder or Hierarchy and choose **Repeat…**. X, Y and Z make a row along a world axis. Choose positive or negative direction and adjust centre spacing in 0.1 m increments. **Ring** rotates the entire assembly around the vertical axis through the stage centre. Move the original off that axis first. Total includes the original (2–64). Use **Add copies** to commit. One Undo removes the set.

Each copy is independently editable. It retains the root’s parent, duplicates descendants with fresh IDs and remaps references within the copy. Fixture copies start unpatched. An unsupported virtual source, invalid parent transform or fixture limit cancels the whole edit. The repeat settings are editor state. Only the resulting objects are saved.

## Portable projects

**Projects → Save portable** writes a versioned `.schema.json` file. **Open file** accepts these files and existing JSON bundles. The portable file includes the engine project folder, saved stacks, scene, extension data and any required Temple GLB with its textures. The chat toggle defaults to off. Machine output targets and Studio undo history stay local. Treat opaque extension files as data you share with the recipient. The archive allows 24 MiB expanded and 32 MiB encoded, subject to the bundle resource limit of 8 MiB.

Studio accepts the specific mesh revision that matches its Temple slicing table. If only the known GLB is corrupt or missing and the inventory still has its exact digest, Studio recovers it from the installed copy and displays a warning. Save a fresh file after recovery. Other failed content checks abort the import. The [Chrome exercise](../../apps/studio/release/test-portable.cjs) opens the file offline with providers disabled, exports it again and opens it with Builder.

Native project folders include the kit. Browser local saves and hosted links rely on the installed kit to fit storage limits. Projects with extra Studio files require portable transfer to preserve them.

Preview `950ce151d741` passed the Chrome exercise on the public alias. The added door brought the scene from 737 to 739 triangles. Offline re-export with providers disabled preserved the GLB and restored all 739 triangles in Builder. An independent local Chrome check found Stagehand data only in the opt-in portable export. These checks used one physical computer.

## Hierarchy

Preview `52f5e7a38e18` passed the mixed branch browser exercise locally and on the shared alias. Chrome grouped a Temple element and lamp, reflected X from −3 m to +3 m, confirmed removal and undid it. Native Studio passed 446 tests with three ignored. Separate native cases checked the test signage provider, internal ID remapping, unpatched outputs, reflected door UVs, winding and Stagehand permissions. Nine hosted planner tests passed with deterministic responses. No hardware or live AI call was used.

**Copy** duplicates the selected branch 1.2 metres along world X. **Mirror X** creates a reflected copy across the plane X = 0. Both commands preserve the root’s parent, allocate fresh scene and lamp IDs and leave new lamps unpatched. Mirroring reflects local mesh coordinates around the kit pivot, preserves texture coordinates and corrects triangle winding. Fixture frames retain positive scale. Virtual emitters must be managed through their effect.

In **Widgets → Hierarchy**, **Delete object** keeps children in place. **Delete branch…** counts the descendants and fixtures for confirmation. The selection and revision must still match at confirmation. Stagehand exposes the same branch edits through `duplicateObject`, `mirrorObject` and `removeBranch`. Whole-branch removal with lamps requires Scene, Lights and Lighting.

Registered [object rules](../../apps/studio/src/extensions/objects.rs) describe which top-level fields of node data hold node and fixture IDs. Declared internal links are rewritten after all IDs are allocated. Declared links outside the branch block copying. Typed stack links to external fixtures stay connected. Removal checks incoming fixture and spatial links across live stacks, Director and stored cues. See the [mixed-provider tests](../../apps/studio/src/extensions/objects/tests.rs) and [browser exercise](../../apps/studio/release/test-branches.cjs).

### Deletion and extension references

Preview `a25fb5a4e3d0` passed the opaque record check on the shared preview URL in Chrome. The full copy retained the simulated vendor payload and version 5, and the reduced export kept 15 fixtures. The native Studio run passed 443 tests with three ignored, including mixed Stagehand rejection, an unrelated Notes provider and cross-project attachment history.

Studio checks removed or relinked scene IDs and removed fixture IDs before preview and commit. Registered modules declare versioned record readers in [the extension host](../../apps/studio/src/extensions.rs). Readers classify records as independent, per-fixture rows, or required fixture and scene references. The reader is pure and can inspect links with its panel off. Removing an owned row requires its provider to be enabled. Missing or ambiguous readers, newer versions and opaque project files block identity removal. Independent transforms and color edits remain available. **Projects → Export lighting only** creates a separate reduced document for lighting work.

Undo, redo and checkpoints retain extra Studio files by reference. Project folders store older file sets once in editor history. Portable exports omit this history. The [opaque record check](../../apps/studio/release/test-opaque.cjs) imports a simulated unavailable provider, tests a blocked deletion and checks both full and reduced exports.

Projects lists up to four protected scene records with their stored versions. A module that cannot read its own data or a secondary record such as `schema.effects` is suspended for this project. For example, a newer conversation leaves lighting and Builder available. Portable export omits the entire conversation record by default, including its version marker. Choose **Portable file · include chat** to preserve it for a compatible editor. Both choices keep the source unchanged.

When a protected record, an opaque legacy extension or an extra project file may refer to stack blocks, Studio checks each existing block by fixture, layer, numeric ID and behavior. This covers nested children and drivers. Changes to values, bypass and order within the same stack retain identity. Removing a block, moving it to a different layer or changing its behavior is refused before commit or Stagehand preview. Unknown data does not reveal which individual blocks it uses, so this guard can also block unrelated deletions. It does not map third-party links on duplication or interpret vendor-specific paths within a property.

Open **Widgets → Hierarchy** in core Studio or choose **Group…** beside Builder’s hierarchy. Select a row to rename, move, rotate or set its parent. Use **+** to mark branches, then **Group** to create a shared pivot. Local and World control the displayed coordinates. Keep world is the default for parenting. Deleting a group keeps its children in place. With Builder off, Stage shows object pivots on the Helpers layer when Hierarchy is open.

The shared selection and editing methods live in [hierarchy.rs](../../apps/studio/src/hierarchy.rs). The engine's `Scene::group` keeps selected descendants under their selected ancestors and uses one centroid pivot for the outer branches. It retains a common immediate parent when possible. On failure Studio discards the whole edit, including newly allocated fixture links.

Preview `e9c7c53571b3` passed the [offline Chrome check](../../apps/studio/release/test-hierarchy.cjs) on the test alias after loading Studio with all providers disabled. [Native tests](../../apps/studio/src/hierarchy/tests.rs) used three instances to export Temple, edit a door and child lamp without providers and reopen with geometry, three images, stacks and extension JSON intact. This verifies the installed kit on one machine.

### Offline transfer without an installed Temple mesh

The default distribution bundles Temple for the starter layout, Classic import and recovery. For a local receiving build run `node apps/studio/release/preview.mjs --project-kit-only` with the normal preview toolchain. This uses Cargo without default features, verifies the WASM excludes the GLB and cannot publish through that flag. Start this build with `?workspace=build`. Use Projects → Open file with a portable Temple project. Studio verifies the catalog digest before slicing. Without an installed copy, an absent or corrupt mesh fails before replacing the scene. Basic shapes can use an untextured material before a kit is loaded. Use portable files for this test because browser autosave and hosted links assume a standard installation.

[Chrome transfer test](../../apps/studio/release/test-project-kit.cjs) runs with an initial standard Temple page and a separate project-only loopback origin. Both need inspect=motion. A fresh browser context goes offline before file transfer. Expected observations include 12 triangles before import, 747 after loading a Temple with an added column and 749 after adding a door. The receiving browser exports a new file and the sender opens it. Compare the resource, lighting content and explicitly included Stagehand conversation digests. This exercises separate builds and storage contexts on one machine. Cross-device verification remains open.

Work on a clone of the current Studio document. A scene node ID belongs to `Project.scene.nodes`. Its optional `fixture` string points to one real fixture ID. Keep references by ID across renames and list reordering. Call `Project::ensure_fixture_node` only when a fixture needs a scene node. An existing project can keep all fixtures unlinked.

1. Create a node with `Node::new` and `Scene::insert`. Store the returned ID. The node kind identifies the provider's representation and `data` contains its JSON parameters.
2. Use `world` and `set_world` for Stage operations. Use `local` for parent-relative edits. Positions use metres and rotations use fixed-axis XYZ turns. Scale is positive. Descendant offsets inherit scale. A linked fixture keeps its physical dimensions.
3. Use `reparent(child, Some(parent), true)` to keep the world pose. Pass `None` to detach. Cycles, missing links and transforms requiring shear fail. Removing a node promotes its immediate children to its parent and preserves their world poses. Duplicating a subtree with fixtures requires a provider to allocate new fixture IDs and remap all links.
4. Commit the whole candidate once. Studio reconciles linked fixture edits in world space, projects descendant poses, aligns unchanged managed Aim stacks and validates the document. Discard the candidate on error. Headless clients submit `Command::SetScene` with the expected revision. In a batch, apply fixture changes before the scene.

## Evaluation

`Scene::world` returns the authored world pose. For the viewport, `Scene::evaluated_world` takes a lookup from fixture ID to optional position and rotation. Explicit bank channels override the respective world components. Components without overrides follow the resolved parent, including through nodes without fixtures.

The engine resolves inherited fixture poses in its transient snapshot after evaluating all fixture banks. This keeps bank ordering independent of scene parenting and avoids writing samples to history or adding physical channels. It does not rerun already evaluated spatial stacks or rewrite encoded output.

### Evaluated parents in Studio

An animated fixture can parent a group or a mesh even with **No output**. The readout marks which world channels the stack explicitly supplies. Studio uses these channels from the current capture layout to resolve ancestors. A fixture's own setup handle remains editable at its authored position within that frame. Its beam follows the evaluated stack. Turning off light output does not freeze geometry.

The mesh, pick faces, active outline, gizmo axes, focus and top placement use the live parent frame. A world-space drag converts the edited pose back into local coordinates with the same parent inverse for preview and release. Numeric setup fields remain authored coordinates. Playback samples never become undo steps.

Run the native test `unpatched_parent_drives_nested_mesh_handles_and_drag_in_one_live_frame` to cover a spotlight, group and box, drag, undo and stale capture fallback. For Chrome, call [testParent](../../apps/studio/release/test-stage-parent.cjs) with a fresh Playwright page, the preview base URL and the directory from [Stage shadow checks](atlas-check.md). It adds an animated position stack to a copy in memory and checks both geometry generation and pick bounds.

## Saving and reopening

- Ordinary JSON bundles store `project.scene`. Empty legacy projects omit it. A folder lists optional scene and extension entries in `schema.json`, with `config/scene.json` for the graph and `extensions/<namespace>/state.json` for each provider.
- Use `extension(namespace, version)`, `extension_mut` and `remove_extension`. An absent version entry means schema 1. An incompatible provider must leave the document intact. Provider namespaces use lowercase letters, digits, hyphens and underscores in dot-separated segments.
- Unknown providers survive as JSON values without executing code. Round trips preserve JSON meaning and normalize whitespace. Keep credentials, transient selections and rendered caches outside the document.
- The scene format version is independent of provider schemas. Unknown scene formats, duplicate fixture links, invalid transforms and missing listed files fail validation. Opening a document never depends on instantiating Builder or Stagehand.

Engine regression cases live in [scene/tests.rs](../../src/scene/tests.rs). Studio history and rehydration coverage lives in [authoring/tests.rs](../../apps/studio/src/authoring/tests.rs).

## Lighting-only deployment

In Projects choose **Export lighting only**. Studio creates a separate `lighting-*.bundle.json`, leaves the editable project and undo history alone and does not mark the project saved. Keep **Save + export bundle** for editing. The lighting copy cannot reconstruct the removed geometry or chat.

The engine's `Bundle::into_playback` disarms output. It retains fixture IDs, patch settings, control profiles, Show data, typed input assets and stacks. Fixture ancestors remain as transform pivots, including pivots below an animated fixture. Other scenery, extension payloads, layout, palette, LED editor metadata and unreferenced raw files are excluded. File and Resource properties are resolved through plugin bindings, stack templates, stored content, the Director and cues. A missing or disabled plugin or a required external pixel host blocks this standalone projection. Live input devices, file-presence probes, media and machine-specific output destinations still need review on the target host. Use the sharing controls for anonymous project links.

To compare actual Studio downloads, run the [browser exercise](../../apps/studio/release/test-playback.cjs) in an isolated Chrome profile on `?workspace=temple&inspect=motion`. Give the exported function the Playwright page and an empty destination directory. It adds a door, applies a local Stagehand look and downloads both variants. Then run the [standalone comparison](../../examples/compare_playback.rs) from the workspace root.

```sh
cargo run --locked -p schema-rs --no-default-features --example compare_playback -- full.bundle.json lighting.bundle.json
```

The check uses independent engine sessions, no output sender and no Studio. It requires exactly matching fixture IDs, positions, rotations and universe bytes at each of 120 frames with 25 ms steps. Use deterministic graphs with the same input conditions. Wall-clock sources and external devices require a recorded input trace.

Preview `88ccd736e2e5` passed this comparison using the two Chrome downloads. All 15 fixtures matched, with 80 changes in the captured output over three seconds. Separate tests cover animated parenting through a door, missing and disabled components, and raw files referenced through bound component properties. No physical output or external AI calls were used.

## Classic Temple files

In the integrated Temple workspace open Projects and choose Open file. Supply a local Classic document with a bundle and scene, or an engine bundle with authoring.templeParts. Keep the source. Import creates a separate project with output disabled. Export a portable copy or create a new shared project. The importer does not take over an old edit link.

The reader checks the two layouts before importing. If they disagree, Projects compares each differing part by list position, highlighting the source, original membership, position, rotation and scale wherever they differ. Use Previous and Next to inspect differences. Use Project layout selects templeParts and Use Scene layout selects scene.parts. Each choice imports one entire layout. Cancel import leaves the current document alone. Editing the current project clears the pending choice. The imported report records the chosen source and difference count. Unknown mesh indices, unsupported templates and invalid transforms stop the import. Numeric meshes use the bundled Temple catalog. Classic XYZ radians become Studio ZYX turns. Lamp angles are full degrees. Original Temple visibility is separate from added modules. No parent links are inferred. Classic cosmetic trim generated outside the mesh catalog may differ.

The report lives in authoring.schema_classic_import. Only effects verified against the lighting graph become managed effects. Unresolved cues stay inactive. Imported conversation is optional on export and sharing. Access credentials from the old wrapper are excluded. This is a file conversion, with no automatic migration of hosted history or access grants.

### Finishes and top placement

Builder writes an optional `builderFinish` string in the module's scene node data. The palette offers chalk, clay, slate and brass. Original removes the override. Unrecognized metadata stays intact and disables the finish row. An authored mesh keeps its texture and alpha mask. Procedural boxes and arches use a solid surface for explicit finishes. Reset restores the source material. Imported geometry, embedded resources and shared copies remain independent of the override. Compatible copies now use [shared GPU meshes](atlas-check.md#shared-meshes-and-moving-objects) with independent scene IDs and transforms.

Select a module and use **Light on top** to create an independent light at the current top center. **Linked light** creates one following the module through ordinary scene parenting. **Light pair** places two following the module. Compact panels show **On top**, **Linked** and **Pair**. The original Top button still sets the build plane for placing other modules. A new top light points outward along local +Y and starts unpatched. Its 35° cone can be edited like any other spotlight. The anchor uses the bounds of a module, so an irregular mesh can have open space at that point. The light's offset is a normal transform, with no constraint to the surface after placement.

Stagehand's Scene permission covers finishes. Try “Selected finish clay” or “Selected finish original” in Local recipes. With Scene and Lights enabled and Entire scene selected, “Light on top” and “Parent light on top” use the selected module as a reference for creation. The typed actions are `object` with `finish`, and `addLight` with `topOf` and optional `follow`. Stagehand uses the authored pose for an independent placement. Direct Builder placement uses the evaluated pose, including moving ancestors. Parenting follows playback in both cases.

## Repeatable browser to headless check

The Studio workflow creates a new directory through STUDIO_CAPTURE_PAIR during workspace.test.cjs. Its Chrome profile places a door, adds a parented preview spotlight, applies a local Stagehand recipe and downloads full.bundle.json and lighting.bundle.json from the same project. The engine-only compare_playback example consumes these actual downloads. CI requires 16 fixtures, matching poses, unpatched preview bytes and routed output bytes on all 120 frames at 40 Hz and at least one output change. Separate no-default-feature tests cover animated parents and reject missing or disabled components.

On Windows with Chrome and the cc5cff7 browser build, both downloads matched over 80 changes. The same suite also verifies opaque v5 data on copy, refusal of unsafe deletion and exclusion of a future chat record unless explicitly opted in. These use local disposable browser data with no external AI or hardware. They do not exercise server-side history or physical output.

## Import an assembly from a portable file

In the source project, parent the lights and objects that belong together. Use a group as the common parent if needed. Choose **Projects → Save portable**. In the destination, open **Builder → Project → Import from project…** and select that portable file. On desktop enter its absolute path. Filter by name or kind, pick one object and review the object, light and asset counts. Cancel leaves the scene alone. **Import assembly** places the branch at its source world pose, with its root detached. Drag it into place or use the transform handles. Undo removes the entire import.

The importer reads a bounded portable archive into a temporary document. It never activates the source project. It allocates destination identities, copies only the selected branch and required resources, remaps internal provider links and stack references and leaves new lights unpatched. Existing fixtures, chat, project identity, history and sharing remain with the destination. The same geometry file is stored once. Changing the destination after starting the review requires reopening the source.

The importer handles one branch at a time. A conflicting group or model, a missing provider, an unresolved external fixture, a virtual source or an unsupported dynamic dependency can block import. Include dependent objects under a common group when possible. Otherwise use the original project to resolve the indicated dependency. The source file is never written.
