# Schéma Studio, Stagehand and Builder integration plan

**Agreed design direction · 29 December 2026 · Revision 0.5**
**Audience** Engine, Studio, Stage, Builder, Stagehand, hosting and QA contributors
**Status** Phase 1 in review. No mainline changes, storage migrations or release approvals are implied by this document.

## 1. Decision summary

Make standard Studio the place where people edit the installation. Give every editor, including Stagehand, the same way to inspect and change that installation. Let Builder add tools to Stage. Save the entire authored installation as one portable project, including data from extensions that are currently unavailable.

**One Schéma repository.** The Studio rewrite has superseded the earlier editor in `schema-rs`. Consolidate both histories around one shared project model and one Studio UI. Keep the engine, Studio, optional extensions and hosted services independently buildable and releasable.

| Decision | What it enables | Constraint |
|---|---|---|
| One authoring document with versioned contributions | A door, its lamps and their stacks can move together in one undo step | No separate Builder model that has to be reconciled on save |
| A typed authoring API shared by the UI, Stagehand, MCP and automation | An agent can perform the same precise edits as an operator | No unrestricted access to UI actions, scripts, credentials or output |
| A mainline Stagehand with optional providers | Ordinary Studio gains conversational editing without loading Temple or a cloud service | Opening a project must work offline without AI |
| Core scene parenting | Every scene object can participate in a hierarchy, even with all extensions disabled | The project owns links and local transforms. Stage and headless execution share the same resolution rules |
| Stage as the shared spatial workspace | One set of cameras, selection rules, gizmos and lighting data | Geometry authoring is optional |
| Builder as a Stage extension with a dockable panel | A user can close the tools and keep the environment visible | Temple is one asset pack and example project |
| One portable project model with multiple storage adapters | Folder, archive and cloud can carry the same authored data | Playback and recovery are explicitly different exports |
| Bundled, registered extensions first | Desktop and WASM can share contracts before supporting third-party installation | Project data never activates executable code by itself |

**First milestone.** In ordinary Studio, inspect the first layer of 18 lights, change only their existing base color, preview, apply, undo and reopen. Do it through the UI and through Stagehand with Builder absent. Then add one Builder object, parent a fixture to it and repeat the save cycle with Builder disabled. These two demonstrations exercise the highest-risk boundaries before a full renderer port.

**Navigation** · [Baseline](#2-baseline-and-evidence) · [Ownership](#3-ownership-and-dependencies) · [Editing](#4-authoring-and-transactions) · [Extensions](#5-extension-contract) · [Stagehand](#6-stagehand) · [Stage](#7-stage-and-builder) · [Storage](#8-project-and-bundle-design) · [Lifecycle](#9-storage-and-recovery-flows) · [Migration](#10-temple-migration) · [Delivery](#11-coordination-and-delivery) · [Tests](#12-release-gates) · [Decisions](#13-decisions-and-open-engineering-questions)

## 2. Baseline and evidence

This plan distinguishes observed behavior from proposed interfaces. Names and JSON shapes below are design examples. Confirm the target revisions and public API names before opening implementation PRs.

| Source examined | What exists today | Implication |
|---|---|---|
| Temple companion checkout, Studio base `e6bda8d`, engine lock `0701d3a` | A modified Rust/WASM Studio, Three.js viewport, Stagehand, private project storage and capture-only operation | Keep a working reference build. The base commits alone do not contain the prototype changes |
| Local `schema-rs` remote-tracking `origin/main` at `98ee440` | Typed engine commands, parameter catalog, project and authoring models, portable bundle, project folder and component packages | Compared with `0701d3a`, only `scripts/publication/landing-files.json` changed |
| Studio Stage and workspace code | Multiple Stage panes, camera navigation, viewing a local GLB, fixture placement and WGPU rendering | Build on those foundations. Current scenery is viewer-local |
| Temple cloud host | Project versions, edit/view links, separate AI invites and server-side model access | Retain the workflow behind host interfaces. Cloud access is optional |

### Where to start reading

Engine sources live under `src/` and Studio sources under `apps/studio/src/`. Prototype references are paths within the separate Temple companion checkout. That checkout is only needed for porting and comparison.

| Area | Source locations | Extraction target |
|---|---|---|
| Engine | `src/engine.rs`, `parameters.rs`, `model.rs`, `bundle.rs`, `project_folder.rs`, `plugins.rs`, `docs/plugins.md` | Reuse validated commands, references, catalogs, plugin lifecycle and storage |
| Studio | `src/edit.rs`, `commands.rs`, `bridge.rs`, `storage/projects.rs`, `stage.rs`, `layout.rs`, `view.rs`, `gpu.rs`, `scenery_gpu.rs`, `capture.rs` | Authoring API, docked panels, Stage rendering, capture and save/load |
| Embedded prototype | Bridge (`studio/src/temple.rs`), block edits (`studio/src/temple/blocks.rs`), named effects (`studio/src/temple/managed.rs`), spatial edits (`studio/src/temple/spatial.rs`) | Split the Temple-specific dispatch loop into general editing services and extension-owned handlers |
| Web prototype | Conversation and proposals (`public/layout.mjs`), permissions (`public/policy.js`), manual controls (`public/commander.mjs`), viewport (`public/builder.mjs`), gizmos (`public/gizmo.mjs`), geometry (`public/geometry.mjs`), kit (`public/kit.mjs`) | Remove dependencies on parent-window globals, array indexes and the presence of a particular viewport |
| Hosting | Cloud API (`cloud/api.js`), project client (`public/cloud.mjs`), invites (`public/invite.mjs`), assembly (`build-vercel.cjs`), MCP adapter (`schema-mcp.cjs`) | Separate provider, persistence, identity and transport adapters. Retire build-time source rewriting |

### Regressions that should shape the design

- **Two boxes, 18 lights.** A color request exposed a gap between understanding an edit and being able to make it. Changing a constant color must preserve the dimmer, spatial receiver, additional layers, drivers and emitter. The prototype now demonstrates the targeted edit. Keep it as a parity fixture.
- **One expanding bloom.** A stationary emitter can animate its range. Creating several moving helpers changes the effect. Deletion must remove owned receiver branches, preserve unrelated input and refuse ambiguous custom routing. Muting is a different operation.
- **A larger rig.** Per-light shadow textures exhausted the browser sampler budget. The reference atlas rendered 57 shadow-casting lights. Use that rig for visual and performance comparisons, with no implied frame-rate guarantee.
- **An effect after reopening.** A JSON round trip changed integral floats into integers. Match equivalent numeric values while detecting genuine manual edits. Long-term ownership should use stable references and explicit provenance.

## 3. Ownership and dependencies

~~~text
Human UI     Stagehand     MCP / automation
    \            |              /
     Inspection and authoring API  <--- registered contributions
                    |
      document, validation, history
          /                   \
  runtime projection       project snapshot
          |                   |
  engine and capture       folder / archive / cloud
          |
  Stage and monitors
~~~

| Owner | Owns | Must remain independent of |
|---|---|---|
| Engine | Evaluation, fixtures, models, patch, channels, stacks, drivers, spatial sampling, runtime validation, capture and output | Builder geometry, chat, viewport state and cloud credentials |
| Studio authoring | Editable document, revision checks, references, scene nodes, parenting, local transforms, selection services, transactions, previews, history, effect membership and project snapshots | AI provider and specific stage assets |
| Studio extension host | Registration, capability discovery, version checks, document partitions, diagnostics and activation | Particular asset packs and model prompts |
| Stage | Spatial projection, picking, cameras, hierarchy view, transform controls, overlays, rendering and quality settings | Construction recipes and object storage |
| Builder | Geometry definitions, assembly recipes, snap points, materials, geometry tools, inspector contributions and asset references | Lighting evaluation, fixture copies, output and independent save/undo |
| Stagehand | Conversation, plans, dependency-aware proposals, permission requests and explanations | Direct mutation of engine or extension state |
| Host adapters | Filesystem or cloud I/O, identity, sharing, AI billing and provider credentials | Domain-specific editing semantics |
| Temple package | Meshes, textures, module definitions, snap points, example layout and looks | General editing code |

**One authority per concern.** The authoring document owns committed intent. The engine owns execution and evaluated values. Stage consumes both and never writes animation samples back into authored transforms. A connected engine session and a local editor must agree on a single write authority and base revision. Reject stale changes and ask for a fresh proposal. Never silently combine two independently edited copies.

**Dependency rule.** Standard Studio runs with zero extensions. Standard Stagehand runs with zero spatial extensions. Builder works without Stagehand. Headless playback works without the Studio UI. The Temple example requires no Temple-specific branch in standard code.

## 4. Authoring and transactions

### 4.1 Shared editing surface

Reuse the existing engine command and parameter systems. Add a Studio authoring layer for document-level operations, multi-domain edits and UI-independent inspection. Keep shortcut bindings and command-palette labels in the UI. Avoid turning arbitrary UI strings into a remote API.

| Family | Queries | Representative mutations |
|---|---|---|
| Project | Revision, active capabilities, dependencies, diagnostics | Commit, undo, redo, named version |
| Fixtures | IDs, roles, model, groups, layout, references | Add, duplicate, move, aim, rename, delete with dependency review |
| Stacks | Layers, enabled state, roots, branch topology, parameters and drivers | Copy layer, insert, wrap, move, duplicate, detach, bypass, set property |
| Drivers | Target type, compatible sources, ranges, evaluated value | Attach, change endpoints, edit driver, detach |
| Spatial lighting | Sources, channels, paths, receiver links and influence | Create, edit, retarget, mute, remove |
| Effects | Owners, member branches, overrides and dependencies | Group, extend, duplicate, update, detach, remove |
| Scene hierarchy | Node ID, object reference, parent, children, ancestors, local and world transforms, affected descendants | Create group, set or clear parent, edit transform, duplicate subtree, delete |
| Extension | Object types, properties, bounds and supported actions | Versioned commands supplied by active providers |

An operation is available only when the host implements it. Do not advertise a planned command as executable. The prototype's limited modifier set, three-layer inspection window and generated cue recipes are starting points, not universal limits.

### 4.2 Identity and references

- Use stable, typed references for fixtures, scene instances, assets, effects, parent links and other addressable entities. Keep names and list indexes as display data.
- Preserve existing fixture IDs. A block ID is local to its stack. Resolve it with fixture, layer, driver route where needed, expected behavior and document revision. Obtain the layer identity and numbering convention from the host adapter.
- Give new entities transaction-local handles so later operations can reference them before allocation. Resolve the handles once and display the final ID mapping on commit.
- Every provider declares its references and whether they are owned, shared or optional. A reverse index supports deletion checks and copy/remap. When copying a group, remap internal links and retain explicit external links only after policy checks.
- Separate generated ownership from observed similarity. A matching name or shape alone never authorizes deletion. Mark a diverged effect as customized and offer to inspect, detach ownership or edit the individual property.

### 4.3 Example change proposal

Illustrative command envelope for a discovered block shared by two compatible fixtures. The client groups lamps only after checking their actual trees.

~~~json
{
  "apiVersion": 1,
  "projectId": "installation-a",
  "baseRevision": 42,
  "title": "Change the red base",
  "operations": [
    {
      "command": "stack.setProperty",
      "targets": ["fixture:left", "fixture:right"],
      "layer": 1,
      "node": 2,
      "expectedBehavior": "Create.Color",
      "property": "Color",
      "value": "#FF0000"
    }
  ]
}
~~~

The trusted host supplies identity, grants, scope and current selection separately. A proposal cannot grant itself access. Check property types, existing drivers, ownership, affected objects and final graph validity. Group differing node IDs into separate operations in the same transaction. Ask when several branches could be the intended base.

### 4.4 Lifecycle

1. **Inspect.** Capture project identity, base revision, active capabilities, selection and permitted scope. Resolve references against one snapshot.
2. **Plan.** Produce explicit operations. Expand recipes into primitives. Compute secondary effects, including parent links, receiver changes, orphaned helpers, patch changes and resources.
3. **Validate.** Check the full set before mutation. Report blocked operations, missing permissions, unsupported formats and stale targets. Never apply just the allowed half of a mixed request.
4. **Preview.** Build a temporary candidate using the real editor and evaluator. Keep committed state, saved versions, autosave, undo/redo and hardware output untouched. Allow camera navigation and comparison with Original. In a live session, preview must be physically isolated from the sender or unavailable.
5. **Refine.** Replace the candidate against the same base. Cancel restores the original document, selection and history. If the base or authority changed, invalidate and re-inspect.
6. **Apply.** Revalidate, commit once and publish one revision. All contributing providers succeed together. A failed provider leaves no partial changes, leaked references or stray assets.
7. **Persist.** Save an immutable snapshot of the committed revision. Undo/redo restores the full multi-domain change. Conversation records can annotate an undo without themselves being undone.

For a gizmo drag, pointer movement updates the candidate and release creates one edit. For a mixed operation, a new entrance, its child nodes, lamps and receiver links appear or disappear as one edit. Physical routing and output review remain governed by standard Studio safeguards.

## 5. Extension contract

Use two related extension mechanisms. Engine component packages supply graph behaviors and runtime components. Studio extensions contribute authoring tools, views and state. A single product can ship both with explicit dependencies. Loading an editor should never silently change the evaluator.

Start with trusted, bundled modules registered at startup and independently enabled. Design the manifest, version negotiation and activation contract for independently installable, controlled packages in the next phase. Defer third-party binary loading, marketplace, permissions sandbox and a stable native ABI until at least two independent extensions exercise the interfaces.

| Contribution | Contract |
|---|---|
| Descriptor | Stable reverse-domain or reserved first-party ID, package version, compatible host API range, data schema version, dependency and platform declarations |
| Inspection | List and describe entities, typed properties, evaluated readouts, available operations and contextual constraints |
| Commands | Input schema, required permissions, affected entities, validation, reversible document changes and a human-readable summary |
| Panels and Inspector | Dockable panel descriptors, property sections, multi-edit semantics, responsive layouts and focus handling |
| Stage | Visuals keyed by core node ID, bounds, hit targets, transform constraints, overlays and optional tools. GPU resources stay under Stage control |
| Knowledge | Searchable guides, examples and recipes with capability prerequisites. Treat installed data and project content as data, never privileged instructions |
| Persistence | State schema, defaults, validation, deterministic migrations, resource enumeration, reference enumeration and remap |
| Runtime | Required components, supported playback targets and the conversion of authored data into standard engine state where possible |

**Activation sequence.** Discover installed modules → check host compatibility and permitted capabilities → resolve dependencies → register contributions → mount compatible project data → publish the available tools. Detect cycles and duplicate IDs. Disable a failing contribution with an actionable diagnostic.

**Deactivation.** Finish or cancel pending edits, close tools and release render resources. Retain authored documents and referenced assets. Preserve unavailable panel locations in the workspace. Invalidate proposals that depend on removed commands. Loading another project must not inherit its predecessor's tools, grants or selection.

**Missing extension behavior.** A compatible host can preserve an unfamiliar payload without interpreting it. Report separately what can be edited, displayed, played and sent to a device. A missing optional editor should not block independent lighting work. A missing required playback component must produce a clear dependency diagnostic before deployment.

## 6. Stagehand

### User experience

One ongoing conversation in the existing Stagehand panel. Keep controls short and reveal technical detail on demand.

| Control | Default and meaning |
|---|---|
| Lighting | On. Blocks, parameters, drivers, animations and receiver links |
| Emitters | On. Virtual sources, paths, radius, falloff and source lifecycle |
| Lights | Off. Physical fixtures, placement, optical settings and removal |
| Scene | Off. Standard Studio groups, hierarchy edits and environment objects. Builder adds geometry tools to this category |
| Entire scene / Selected | Entire scene initially. Scope limits writable objects independently of permission categories |
| Preview / Original / Apply / Cancel | Compare without committing, refine repeatedly, commit once or discard |

Allow extensions to contribute permission groups only for genuinely different user decisions. A materials toggle makes sense when users need to protect finishes separately. Avoid adding one toggle per command. The UI should explain why a grant is needed, list affected objects and highlight removals and replacements.

A request such as “put two lights over this door” may require Lights while using the door as read-only context. “Only these four lights should receive the bloom” may require changing other receivers. If the scope forbids that, offer to connect the selected four while preserving other links, or ask the user to widen scope. Never silently reinterpret the request.

“Parent these lights to the door” requires Scene for the relationship and Lights for the changed fixture transforms. A stationary door may serve as a read-only reference. Expand a parent move into all affected descendants before checking scope and permissions. Show inherited movement in preview. If any affected light, emitter or other object is protected or outside selection, offer to widen scope or cancel. Apply the same checks to direct commands and recipes.

### How Stagehand learns what to do

1. Send a compact description of project capabilities, allowed actions, selection, recent conversation and any pending proposal.
2. Discover the relevant tools and standard editing workflows. A model adapter can request detailed help, available properties, examples, driver rules or compatible operations.
3. Inspect only the necessary live state. Return exact identities, relationships and values. Distinguish authored values from evaluated output. Prefer filtered reads over sending the entire project or runtime stream.
4. If the user asked a question, answer without edits. Otherwise propose the smallest supported change. Preserve existing content unless replacement is explicit.
5. Validate through the shared authoring API. Use the actual resolved diff for the preview summary. Offer one-time access for a specific proposal. Recheck scope and grants at Apply.
6. Link the applied response to its transaction and affected entities. “Make it slower” updates the pending draft or the existing effect, depending on what is actually committed.

**Examples of reusable workflows**

| User request | Required behavior |
|---|---|
| “Keep the breathing. Just change the base to red.” | Inspect the constant color branch and its driver status. Set only its color. Preserve dimmer and receiver |
| “Make it expand from the center.” | One stationary virtual source with animated range. Explain that a filled falloff sphere and a thin traveling ring differ |
| “Remove the extra emitters.” | Identify intended survivors, list sources and receiver effects, remove owned branches, collapse generated sums and protect custom links |
| “Give these lights the same look.” | Clarify whether the desired result is identical output, shared emitter influence or matching underlying stacks when those differ |
| “Mirror the entrance and keep its lighting.” | Resolve the assembly, duplicate objects and fixtures, remap internal relationships, validate routing and preview the full result |

**Effect identity.** Introduce stable effect records with a display name, member references, role, ownership and optional recipe provenance. Support effects spanning sources, receiver branches and drivers. A shared source may have multiple consumers. Keep manually changed branches intact unless an explicit targeted edit is approved. Migrate the prototype's name prefixes and node links into verified records. Core ownership must survive deleting chat history or disabling Stagehand.

**Provider and trust boundaries.** Keep cloud OpenAI, local CLI and future providers behind the same request/response contract. Invite quotas, admin credentials, server keys and edit-link capabilities belong to the host. A project edit link confers no AI budget. A model may request permission but cannot enable output, execute arbitrary commands or authorize itself. Count a bounded inspection and planning exchange as one user draft where host policy allows. Surface costs before retrying paid requests. Minimize and disclose shared context. Provide an offline path for all standard editing.

## 7. Stage and Builder

### UX and panel behavior

Open Builder from Add Panel, Stage tools, a saved workspace or a Stagehand suggestion. These entry points activate the same tools. Closing the tray must not hide the installation. Disabling authoring may leave a lightweight read-only renderer available. Without a renderer, show a clear missing-visualization notice and keep lighting usable.

- **Stage** owns orbit, pan, zoom, fit, plan and perspective cameras, grid, coordinate display, the hierarchy tree, parenting actions, object picking, transform handles, snapping infrastructure, isolation and overlays. Give each pane its own camera and quality settings. Keep the initial pane in control throughout a drag.
- **Builder** contributes the module tray, searchable asset library, placement ghost, repeat placement, geometry snapping, alignment, arrays, materials, assemblies, snap points and parametric controls. Start with box, door, single column and an imported module. Add dome segments, architecture kits and more sophisticated arrays after the first vertical slice.
- **Inspector** renders typed extension properties using existing Studio controls. Shared selection shows common properties. Display dimensions, local/world transform, parent and breadcrumb path and exact units. Keep fixture patching and stack inspection available independently.
- **Selection** references typed objects across domains. Maintain separate spatial selection and pinned fixture/stack focus. Clicking a door should not discard a pinned lighting stack. Make the effective Stagehand selection visible. Support touch, keyboard, drag cancellation and narrow panels.
- **Viewer-only GLB** remains available as a local reference. An explicit “Add to project” flow creates an authored asset and instance. Camera motion, temporary visibility and grid preferences do not dirty the document.

### Spatial contract

The core project gives every scene object a stable node ID and a transform, including objects introduced by extensions. A provider contributes bounds, visuals, hit targets, constraints and optional tools keyed by that ID. Stage builds a transient render scene from resolved poses. All transform tools call the common authoring API. Provider unload releases its graphics resources while the hierarchy remains editable.

Document units and axes in one conversion layer. The prototype displays metres, positive Y above the floor and full beam degrees. Studio fixture rotations use turns. The prototype applies X, then Y, then Z to forward +Z. Builder's local Euler values use radians. Test the calibrated fixture orientation, floor offset, beam angle, pivot, scale and imported up-axis across save/reopen. Keep the Temple floor height in the asset package. Resolve physical and virtual roles from the fixture model and declared capabilities.

### Parenting for all scene objects

Parenting belongs to the core Schéma project. Any scene object can be a parent or child, including a fixture, virtual source, empty group, imported model, Builder part or another extension’s object. Each node has zero or one parent and any number of children. Parenting affects spatial transforms only. Assembly membership, selection, asset ownership, effect membership, patching and signal routing remain independent.

**Authored state.** Store a stable node ID, an optional typed object reference, a display label, a nullable parent node ID and a local transform. Empty groups need no backing object. Derive child lists from parent IDs. A root’s local transform is its world transform. For column vectors, `world = parentWorld × local`. The shared resolver validates the hierarchy and computes poses in parent-first order without Stage or Builder. Compile resolved fixture poses into the engine projection once. Headless playback and Stage use the same poses. Apply animated local channels before evaluating descendant poses for the frame. Never persist frame samples as edits.

**Standard controls.** Drag rows in the hierarchy or use **Set Parent**, **Clear Parent** and **Keep World Transform** (on by default). Show a Local / World switch in the Inspector and gizmo. A world edit computes `local = inverse(parentWorld) × desiredWorld` at the authored pose. Driven channels remain intact and preview shows their evaluated result. The same commands are available through Stagehand and the authoring API with zero extensions.

**Builder’s role.** Snap a light to the top of a column, then optionally parent it using the standard command. For a reusable pivot, create an ordinary named empty node under the column. Builder may save a snap point definition in its asset catalog. Following the column requires only the core parent link.

| Event | Proposed behavior |
|---|---|
| Move or rotate a parent | Preview all affected world poses. Commit the selected roots once, preserving descendant locals even when both ancestor and child are selected |
| Drag a child | Update its local transform and retain its parent. Clear Parent explicitly to make it a root |
| Set, change or clear a parent | Keep world pose by default. Turning that option off retains local values. Reject missing parents, self-links and cycles before mutation |
| Delete a parent | Promote surviving children to its parent, preserving world poses. Require explicit Delete Subtree for cascading removal and review links and routing |
| Duplicate a subtree | Allocate fresh IDs, remap internal links, review external references and validate patch availability. Undo the entire operation together |
| Scale a parent | Scale child offsets. Derive beam direction from orientation and keep optical angles independent. Reject singular inversions and unrepresentable shear with a diagnostic before committing |
| Disable an extension | Keep nodes and transforms active. Show placeholders for missing visuals. Restore visuals against current nodes without overwriting subsequent edits |

### Rendering decision

| Route | Benefit | Cost and recommendation |
|---|---|---|
| Embed the existing Three.js viewport | Fast browser parity, preserves a useful test reference | Duplicated cameras, input and GPU lifecycle on desktop. Keep as a transitional comparison build |
| Put all construction tools in Stage | Direct integration | Adds permanent modeling dependencies to the everyday editor. Keep only common spatial tools there |
| Extend the WGPU Stage with registered providers | Shared desktop and WASM behavior and multiple views | Larger initial renderer investment. Agreed target |

Implement instancing, alpha-tested textured surfaces, basic material shading, shadows, picking and outlines incrementally. Use evaluated capture colors with the fixture's actual channel model and dimming. Keep virtual emitters distinguishable from physical beams. For Temple, verify the L/R/G/B/Temperature mapping and avoid applying gain twice.

Offer Diagram, Solid, Lighting and Presentation modes per pane. Share meshes, textures and appropriate shadow data across views. Update only invalidated tiles when possible. The reference uses a 2048 × 2048 atlas with 512-pixel tiles at nine lights and 256-pixel tiles at 57. Use hardware-aware budgets and protect tile edges. Reduce preview quality under load before affecting lighting evaluation. Benchmark CPU, GPU, memory and capture latency separately on desktop, browser and lower-powered targets. Do not promise visual or hardware parity on the basis of a screenshot alone.

## 8. Project and bundle design

### 8.1 The invariant

A normal Save, Save As, cloud revision or full portable export captures a self-contained authored project. Loading and saving with a provider absent preserves its unknown data and dependencies. A deliberately reduced export must say what it omits. A full round trip is lossless for authored content even when physical encodings differ.

**Current evidence.** The inspected engine's `Bundle` holds project, component packages, assets and resources. `Project.authoring` has a versioned envelope and flattened extra fields. `Folder` adds a project identity and extra files under `studio/`. Studio can preserve extra files on folder save and copy. A conversion that keeps only the engine bundle has no general field for those folder extras. Temple also stores scene information and chat outside the engine bundle. Treat these as migration inputs.

**Agreed design.** Introduce a versioned portable project envelope around the existing engine bundle, with explicit identity, extension documents, resource index and preserved opaque files. Reuse the existing folder codec and migration machinery. A plain legacy engine bundle imports into this envelope with empty extension documents. Leave the engine's compact runtime interface usable. Make all full-project save paths accept the envelope, including browser download, cloud snapshots, recovery and Save As. Never strip the envelope merely because the engine did not consume a field.

### 8.2 What belongs where

| Content | Persistence domain | History and sharing |
|---|---|---|
| Fixtures, models, stacks, drivers, Director, authored optical properties | Core project | Undoable, portable and playback-relevant as applicable |
| Effect identities, ownership, relationships | Core authoring | Undoable and portable even without Stagehand |
| Scene node IDs, labels, typed references, parent IDs and local transforms | Core project scene hierarchy | Undoable, portable and available to headless resolution even without providers |
| Geometry, material assignments, assembly recipes, parametric inputs and snap definitions | Builder document keyed by node ID | Undoable, portable, optional for playback |
| Explicitly saved viewpoints, presentations, shared workspace templates | Project presentation | Portable by intent. Editing a saved bookmark can be undone |
| Conversation, applied transaction references, optional summaries | Stagehand document | Saved separately from edit history. Configurable export visibility |
| Camera pose, panel positions, personal workspace, grid, selection, pinned focus | Workspace | Local by default. No project history churn |
| Pending proposal, playback phase, optional undo journal | Session/recovery | Never commit a candidate implicitly. Do not include drafts in normal shared saves |
| Mesh buffers, shaders, shadow maps, thumbnails, compiled plans | Cache | Disposable. Rebuild on demand |
| Credentials, invitation secrets, cloud edit tokens, machine routes, output arming | Host or machine | Excluded from every portable project and conversation context |

### 8.3 Illustrative folder layout

Preserve the existing root manifest and paths. The new portions are the extension inventory, namespaced state files, resource index and the core hierarchy. This sketch omits unrelated existing files.

~~~text
Midburn Temple/
  schema.json
  layouts/main.json
  config/authoring.json
  config/scene.json
  config/outputs.json
  stacks/...
  plugins/packages.json
  resources-data/...
  resources/...
  extensions/
    schema.builder/
      scene.json
      materials.json
      assemblies.json
    schema.stagehand/
      conversation.json
  studio/...
~~~

An extension has one authoritative manifest entry. State files are parts of that entry. The portable envelope may encode them inline or by immutable content reference as long as full export resolves all referenced bytes.

~~~json
{
  "extensions": {
    "schema.builder": {
      "schemaVersion": 2,
      "createdWith": "1.4.0",
      "requiredFor": ["environment-editing", "environment-rendering"],
      "files": ["scene.json", "materials.json", "assemblies.json"],
      "resources": ["mesh.column", "texture.wood"],
      "references": ["fixture:front-left"]
    },
    "schema.stagehand": {
      "schemaVersion": 1,
      "requiredFor": [],
      "files": ["conversation.json"],
      "resources": [],
      "references": []
    }
  }
}
~~~

These versions are example values. Version the overall format, extension contract and each saved payload independently. Separate implementation version from schema compatibility. File names resolve under the registered namespace. Use one index for asset identity, media type, content digest, size and location. Keep file bytes and named references distinct. Two hundred columns should consume one mesh and two hundred transforms.

`config/scene.json` travels with every full snapshot. Extension files such as `extensions/schema.builder/scene.json` reference node IDs for appearance and construction data. Keep the core transform authoritative on reopen. Import a legacy fixture pose as a root once. Regenerate any compatibility world poses at export. Preserve unknown payloads and their referenced nodes. Block destructive edits requiring an unavailable provider to rewrite opaque references.

### 8.4 Resource and compatibility rules

- Import assets into project-managed storage with stable logical IDs. Deduplicate immutable bytes by digest. Never depend on a developer drive, deployed website or the original Blender archive to reopen a full export.
- Validate paths, manifest membership, content digests, file counts, compressed and expanded sizes, image dimensions, geometry complexity and references before activation. Reject traversal, symlinks, overlapping namespaces and ambiguous duplicate entries. Project files cannot select executable code or arbitrary network locations.
- Preserve unknown extension data and unrecognized manifest fields without reserializing opaque payloads. Keep their original bytes and dependencies. Retain resources reachable from the active document, undo history, saved versions and unavailable providers. When reachability is uncertain, skip garbage collection and warn.
- Unknown extension references can make destructive edits unsafe. Allow independent changes. For deletion, merging or ID remapping that might break opaque references, require a compatible provider or an explicit reduced copy. Never silently detach unknown data.
- If the host understands the envelope but the provider is absent or too old, preserve that partition read-only. If the host cannot guarantee preservation of the envelope itself, refuse destructive overwrite. Offer a compatible export under a new name.
- Current inspected limits differ. Authoring metadata is capped at 1 MiB, engine bundle resources at 256 files and 8 MiB total, and project-folder files at 8,192 entries and 256 MiB total. The Temple API accepts project documents up to 2,000,000 serialized bytes and retains five versions. These are constraints to reconcile. Keep large assets outside authoring JSON and avoid increasing limits without streaming, validation and platform tests.

## 9. Storage and recovery flows

### Open and activate

1. Identify the format and version. Read the root manifest, inventory and dependency declarations with bounds before decoding large files.
2. Check required bytes, validate parent IDs and cycles, resolve core poses before loading providers and compile only allowed runtime components. Keep output disarmed.
3. For each compatible installed provider, validate state or migrate a private copy through ordered schema steps. Retain the original on failure. Never downgrade silently.
4. Resolve references and report independent readiness for editing, visualization, playback and hardware. Load optional assets lazily with placeholders where safe.
5. Publish one complete document revision. Restore compatible workspace preferences separately. Present missing capabilities in one project report, including a path to enable installed providers.

### Save, autosave and recovery

1. Snapshot a committed revision with identity, core state, extension partitions, asset inventory and preserved extras. Do not collect state from whichever panels happen to be open.
2. Validate cross-references, quotas and migrations. Serialize changed partitions deterministically. Reuse unchanged bytes. Keep transient grants and candidate state out.
3. Write immutable resources and changed documents to staging. Verify before publishing the new root. Use a generation directory or recovery journal for in-place updates. Writing a manifest last alone cannot recover overwritten files.
4. Publish atomically where supported. For cloud saves compare the expected revision with the stored head. For folders detect conflicting external edits. On conflict retain local work and offer reload, save a copy or explicit reconciliation.
5. Mark only the saved revision clean. If edits occurred during upload, preserve the newer dirty state. Retry failures without destroying the last usable save. Keep resource collection separate from commit.
6. Maintain a recoverable checkpoint distinct from portable authored state. Restore under disarmed output. Offer interrupted drafts explicitly only if a local draft-recovery feature exists.

### Copy, duplicate, merge and share

| Operation | Identity and behavior |
|---|---|
| Save As / fork | New project ID and access credentials. Preserve internal IDs inside the independent copy unless a collision requires remapping. Do not inherit live cloud write authority |
| Duplicate in project | New IDs for copied entities. Use a single remap table for geometry, parent links, fixtures, blocks, effects and driver references |
| Import an assembly | Import its declared dependency closure. Preview shared references, naming conflicts, asset reuse and patch changes before committing |
| Merge projects | Allocate collision-free identities. Require reference remapping by all affected providers. Decline unsafe merges while preserving both originals |
| Full portable export | Include all authored partitions and asset bytes, with an explicit conversation visibility choice. Validate by reopening without network or source folders |
| Share editable link | Grant document editing separately from AI, device and administrative access. Surface whether conversation is readable before sharing |
| View link | Read the permitted saved content. Allow an independent copy according to host policy. Never pass writer tokens to the AI |
| Headless deployment | Derive a runtime projection containing resolved fixtures, stacks, required components and runtime assets. Fail on missing required dependencies. Exclude authoring geometry and chat when unnecessary |

**Conversation defaults proposed for review.** Preserve existing shared-project behavior for existing links. Save new conversations with the project, disclose visibility and offer an explicit choice on new sharing operations. Exclude chat by default from a distribution copy. Redaction must cover conversation summaries, natural-language history labels, prior versions exposed to recipients and other copies of prompt text. A stripped copy gets a fresh history boundary. Removing a conversation must leave effect membership editable.

**Collaboration boundary.** Begin with revision checks and explicit conflict recovery. An editable link supports asynchronous handoff. Simultaneous multi-writer merging, presence and shared cursors are separate work. Neither the UI nor the host should claim real-time collaboration until those guarantees exist.

## 10. Temple migration

Build a one-way importer into a fresh project copy. Retain the original and a migration report. Keep the current site available as a parity reference until the release gates pass.

| Existing input | Destination and conversion |
|---|---|
| Cloud document's `bundle` | Import as the core project with stable IDs, models, patch, stacks, plugins and resources |
| `authoring.templeParts` and cloud `scene.parts` | Normalize both and compare. Use committed authoring data when present and consistent. Fall back to the legacy scene when absent. If different, show the discrepancy and retain both until reconciled |
| Original mesh indices, template names and `original` flag | Resolve against the matching Temple catalog version. Allocate stable instance IDs and record source asset IDs. Preserve original or user-added membership |
| `templeAngles` | Standard optical fixture metadata where supported. Preserve the full cone angle, units and fallback for unsupported models |
| `templeCues`, helper IDs, groups and receiver links | Verify node/driver ownership, infer typed effect membership, retain stable IDs and flag ambiguity. Keep hand-authored stacks intact |
| `commander.messages` and effect summaries | Import chat with status and visibility. Reconstruct authoritative relationships from the authored graph, including partial per-lamp overrides |
| `scene.eye`, `scene.target`, visibility and selected item | Restore as suggested workspace defaults or an explicit saved opening view. Do not turn every camera move into a project edit |
| GLB, textures, templates, calibrated placements | Collect the deployed lightweight assets with a versioned catalog and resource digest. Preserve cutouts and transforms. Keep the source archive untouched |
| Legacy placement and grouping | Import standalone objects as roots at their saved world poses. Convert only explicit spatial parent links, preserving world poses. Proximity, calibration and grouping alone imply no parenting |
| Vercel project IDs, access grants, version head and invites | Host mapping and policy only. Preserve links during a controlled cutover or create explicit forks. Never embed secrets |

Run migration twice against the same source and compare normalized results, including deterministic reference mappings. Never add duplicate helpers, objects or assets. Preserve a source-format reader until the agreed support window closes. If rollback is needed, switch the host back to the prior reader and original snapshots. Protect newer edits in their own versioned copies. Do not write a lossy legacy downgrade.

## 11. Coordination and delivery

Assign one named maintainer and reviewer to each track at kickoff. The owners below are roles, not existing assignments. Keep one shared decision log and one compatibility matrix across release targets.

| ID | Lead | Deliverable | Depends on | Exit evidence |
|---|---|---|---|---|
| P0 | Integration + QA | Record source revisions, preserve prototype delta and capture fixtures, establish the unified workspace | — | Reproducible baseline and independent engine, desktop and WASM builds from one checkout |
| P1 | Engine + Studio | Core nodes, shared pose resolver, parenting commands, typed IDs, inspection, smallest block change, candidate preview, commit, undo and permission checks | P0 | 18-light property edit through ordinary Studio without Temple globals |
| P2 | Storage | Envelope, hierarchy codec, unknown-partition preservation, identity, resource inventory and two storage codecs | P0, P1 identity decisions | Fixture project passes disabled-provider round trip, conflict and interrupted-save tests |
| P3 | Studio platform | Registration, discovery, version negotiation, diagnostics and a tiny second test extension | P1, P2 contract | Core starts without extensions. Test provider can enable, disable and remount without data loss |
| P4 | Stagehand | Extract planning, permissions, chat, provider adapter, scoped inspection and effect records | P1, P3 | Standard Studio handles refinement without Builder or cloud storage. Offline editing still works |
| P5 | Stage | Typed selection and focus, hierarchy tree, local/world gizmos, camera isolation, GPU provider and quality controls | P1, P3 | Same fixture manipulated and inspected from two Stage views |
| P6 | Builder | Dockable tray, authored instances, materials, snap points, assemblies, references and Stagehand contributions | P2, P3, P5 | Place, save, reopen, duplicate and undo an entrance with child lights |
| P7 | Rendering | WGPU lighting, alpha cutouts, instancing, atlas and performance profiling | P5, representative P6 assets | Reproducible visual and performance comparison with Three.js |
| P8 | Hosting + migration | Temple importer, full archive, cloud version adapter, runtime export and rollback tooling | P2, P4, P6 | Handoff between machines, offline reopen and capture-only playback |
| P9 | Release + QA | Cross-platform parity, compatibility report, migration rehearsal and cutover | P7, P8 | All required gates below pass. Rollback owner named |

**Parallel work.** Agree identity, envelope and transaction contracts first. Storage experiments and block editing can then proceed independently. Stagehand and Stage can develop against a small common test provider. Port rendering alongside Builder. Keep the production Temple deployment on its reference implementation while these tracks mature.

### Phase coordination

The integration lead coordinates the handoffs below. Schéma Rework advises on engine boundaries and the clean-room Studio team reviews the UI and platform changes. Keep evidence in the PR for each phase and name the release approver before any cutover.

| Phase | Responsible track | Review and exit condition |
|---|---|---|
| 1. Consolidate | P0 integration | Engine and Studio review a reproducible single checkout, capture-only smoke, desktop and WASM packaging checks. No deployment switch |
| 2. Shared foundation | P1 authoring and scene, P2 project | Engine review of stable IDs, undo, parent transforms and extension-preserving round trips. Run G2 and G6a before moving spatial behavior |
| 3. Extension host | P3 Studio platform | Studio review of a second small provider, activation failures and zero-extension startup. No Temple dependency |
| 4. Stagehand | P4 conversational editing | Studio and engine review of standard editing parity, selection scope and one undo per applied proposal without Builder |
| 5. Builder | P5 Stage, P6 construction, P7 rendering | Studio review of cross-provider parenting, shadows, cutouts and measured rendering parity. Exercise G6b |
| 6. Persistence and release | P8 hosting, P9 QA | Storage and release review of G7, previous links, rollback rehearsal, offline compatibility and Preview acceptance before Stable |

**Phase 1 scope.** The history import combines engine `98ee440` with Studio `e6bda8d`. The root package remains the engine and CLI. Studio uses the same source files through `schema-studio-adapter`. Its guarded build transformations still produce a separate engine variant. Port live trims, map images, session inspection, history, surface grants and unpatched output behavior into tested engine APIs before retiring this adapter. Keep the existing editor available to its current consumers until project, undo and remote protocol parity has been verified.

**Protected follow-up.** Bring the unpublished engine timeline branch at `d0ff796` and Studio commits `6818985`, `4eb2aad`, `a96bc6f` through a separate paired review after the baseline. Reconcile timeline easing with the adapter before removing any patches. Verify nested automation, audio, surface tabs, remote controls and keyframe transitions across native and browser targets. Keep audio independently buildable. Recheck branch tips with both maintainers before import.

### Repository consolidation

**Agreed boundary.** One repository and one Cargo workspace for the Rust packages. The project model, scene resolver and authoring commands must run without a window, renderer or AI provider. Studio, MCP and automation call the same authoring API. Stage ships as a standard Studio module. Builder and Stagehand are separate optional packages using published host interfaces. Each service keeps its own deployment configuration and secrets.

**Target layout.** These paths describe responsibilities. Extract crates incrementally where dependency checks or independent builds justify them.

~~~text
crates/
  core/ project/ scene/       Shared identities, portable documents and parenting
  engine/ authoring/          Playback and UI-independent editing
  extension-host/ stage/      Extension contracts and the standard viewport
apps/
  studio/ runtime/ cli/       Desktop and WASM Studio, headless runtime and CLI
extensions/
  builder/ stagehand/         Independently enabled first-party packages
services/
  stagehand-api/ project-storage/
examples/
  temple/                     Assets, sample projects and regression inputs
~~~

**Proposed migration sequence**

1. **Baseline.** Use `schema-rs` as the provisional destination to retain existing engine paths and consumers. Record both source commits, tags, release jobs and reproducible builds. Keep a clean Studio baseline separate from the modified Temple checkout. Decide the public repository name separately.
2. **Import.** Preserve Studio history under `apps/studio/`. Keep the root engine package in place initially. Inventory the embedded `engine-local` delta against its recorded upstream revision and reconcile any required changes explicitly. Keep the original history accessible.
3. **Unify builds.** Replace Studio’s nested workspace and embedded engine dependency with a shared workspace dependency. Preserve disabled default features, WASM browser support and native remote support. Move package profiles to the workspace root as needed. Replace engine snapshot preparation and pin checks with builds from a single checkout. Verify assets, web assembly scripts, CI and deployment roots from a clean clone.
4. **Cut over.** Gate the switch on engine-only tests, native Studio, WASM Studio, project round trips and capture parity. Check the engine dependency tree for UI or GPU dependencies. Keep release tags and previous build artifacts available for rollback. Allow engine and Studio releases to advance separately.
5. **Retire superseded UI paths.** Inventory the old web client, `crates/schema-web`, terminal tools and shared adapters for remaining consumers. Route editor entry points to Studio after parity checks. Preserve runtime, CLI, API and project compatibility. Retire redundant UI code and archive the old development line only after explicit review.

Keep the import, build changes, legacy cleanup and domain refactors in separate reviewable changes. A repository move must leave existing project bytes and hosted links usable.

**Change coordination.** Each PR should identify affected contract versions, backward compatibility, fixtures touched, tests with the extension missing, affected platforms, migration consequences and rollback procedure. Land contract changes with their consumers and tests. Record the workspace commit and independently released artifact versions. Until cutover, ship additive changes behind independent enablement switches. Do not require an AI subscription or a production secret for normal CI.

### Suggested first implementation tickets

1. **P0.1** Capture a sanitized two-box project, a mixed assembly, the original Temple and a project containing an unknown extension payload and texture. Record expected IDs, graph shapes and asset digests.
2. **P1.1** Declare one query and one command for inspecting and changing an existing undriven property. Exercise mixed node IDs, a stale revision and an ambiguous target.
   - **P1.2** Parent a virtual source and a light under nested empty groups using only core commands. Check headless poses, reparent, clear parent, undo and redo before integrating Builder.
3. **P2.1** Add an envelope round-trip fixture through folder → portable archive → folder. Edit one color with the provider disabled. Verify byte preservation of unknown documents and assets.
4. **P3.1** Register one optional panel, one property and one reversible command on a test object. Confirm no Temple dependency in startup, CI or serialization.
5. **P4.1 / P5.1** Run the first Stagehand property edit and the first Stage transform through the same revision and history machinery.
6. **P6.1** Add one door and one child light. Preview, move, save, reopen without Builder, edit the light and verify its new pose on reactivation.

## 12. Release gates

Use fresh, sanitized fixtures. Keep physical output off. Record measured results and diagnostics. A test on the prototype is evidence for the baseline only.

| Gate | Exercise | Pass condition |
|---|---|---|
| G1 — Independence | Standard Studio alone, with Stagehand only, with Builder only, with both and with an unrelated test provider | No missing globals, mandatory cloud calls or Temple assumptions. Available tools follow loaded providers |
| G2 — Precision | Adjust the existing red base on 18 fixtures in two boxes | Exactly 18 property values change. Dimmers, other layers, drivers, receiver branches, emitter and patch match. Undo restores the original |
| G3 — Scope | Select four lamps, attempt a wider edit, revoke a toggle mid-draft and submit a stale revision | No unauthorized or partial change. Rejection explains which target or permission blocked it |
| G4 — Spatial lifecycle | One breathing bloom and five muted helpers. Delete extras, retarget receivers, mute and restore the survivor | One stable source remains. No orphan links. Custom branches survive or cause an atomic refusal |
| G5 — Preview | Preview a mixed proposal, refine it, compare Original, cancel, then apply once | Preview never reaches saved state, collaborators or hardware. Cancellation restores the baseline. Apply creates one history entry |
| G6a — Core parenting | With zero extensions, nest groups, lights and sources. Reparent, clear, multi-select, delete, undo and animate. Try a cycle and singular inverse | Stage and headless poses match. Keep-world operations preserve poses. No double transforms or partial changes. Stagehand respects descendant scope |
| G6b — Mixed hierarchy | Parent a light to a Builder door and a test-provider object to the light. Duplicate, mirror and remove the subtree | Internal references remap. No duplicate IDs, broken links or unintended channel collisions. One undo per gesture or proposal |
| G7 — Portable round trip | Save with Builder and Stagehand, open without them, move a placeholder parent and edit a child lamp, Save As, restore extensions on a second machine offline | Geometry, assets, effects and permitted chat survive. The new lamp edit remains. No source paths or website dependencies |
| G8 — Missing or newer data | Unknown provider, too-new schema, corrupt asset, failed migration and an unresolved external reference | Clear diagnostics, no destructive overwrite, unaffected lighting usable where safe, original bytes recoverable |
| G9 — Recovery | Interrupt upload or folder save, race two editors, restore an earlier version as a copy | Last usable revision opens. Conflicts preserve both changes. No accidental access inheritance |
| G10 — Rendering | Compare 9, 21 and 57 lights across two cameras. Move one casting object, update one tile and reopen | No sampler failure or unrelated tile damage. Capture values match. Record frame times, memory, quality and device details |
| G11 — Deployment | Export a lighting-only package and run a headless capture with optional editors absent | Fixture positions and timed output samples match within documented tolerances. Required missing components block deployment |
| G12 — Privacy | Share with and without conversation, remove AI access, inspect saved archive and exposed history | No secret material or unintended prompts in the recipient copy. AI and editing permissions remain independent |
| G13 — Interfaces | Run the same edit via UI, Stagehand and an authorized API client. Test keyboard, touch and narrow layouts | Equivalent document diffs, diagnostics and history. No focus loss or inaccessible confirmation controls |

**Prototype regression references.** Conversation journeys (`conversation-test.cjs`), permissions and invite checks (`invite-test.cjs`), lighting and viewport checks (`unified-test.cjs`) and opt-in live model checks (`astra-check.cjs`). Port useful assertions to mainline tests. Keep deterministic planner doubles separate from gated live-provider checks. Report which were used. Test folder, archive and cloud independently.

**Release record template**

~~~text
Candidate / date / owner
Engine revision / Studio revision / extension versions / host build
Source format / target format / fixture package
Platforms, renderer, device limits and output state
Gate ID / result / evidence link / deviation / assigned follow-up
Recovery rehearsal and rollback target
Approval for reader rollout / writer rollout / retirement of old writer
~~~

## 13. Decisions and open engineering questions

Product direction agreed on 29 December 2026. Track implementation choices below with an owner, date and affected tickets. Release and migration approvals remain separate.

### Agreed product decisions

| ID | Decision | Agreed approach | Affected work |
|---|---|---|---|
| D1 | How should Builder appear in standard Studio? | Ship it as an optional bundled Stage add-on, available from Add Panel. Offer it when a compatible project opens. Keep ordinary startup lightweight | P3 packaging and P6 UX |
| D2 | Which surfaces need first-release parity? | Desktop and browser Studio for authoring. Mobile for viewing, selection, simple edits, Stagehand and review. Defer full touch construction unless required | P5 interaction design |
| D3 | Who can read Stagehand conversations? | Save with the source project. Preserve existing shared-link behavior. Ask explicitly on new shares and omit chat from distribution copies by default | P2 privacy model and P8 sharing |
| D4 | What should happen to existing hosted Temple links? | Keep links valid with a version-aware reader. Migrate by copy first, then make the new writer authoritative only after round-trip tests | P8 migration |
| D5 | Where does parenting live? | Core Schéma supports parenting for every scene object. Direct edits retain the parent. Reparent and Clear Parent preserve world pose by default. Builder contributes optional placement aids | P1, P2, P4, P5, P6 |
| D6 | What collaboration is required initially? | Asynchronous handoff with revision conflict detection. Defer simultaneous editing and presence | P2 revision model |
| D7 | How are extensions distributed? | Ship trusted bundled modules first. Design for separately installable, versioned packages from controlled sources. Defer an open marketplace and sandbox | P3 packaging and compatibility |
| D8 | Where do engine and Studio live? | Consolidate into one Schéma monorepo. Keep the current Studio as the canonical UI and preserve independent build and release targets | P0 and all downstream tracks |

### Open engineering decisions

| ID | Question to settle | Proposed owner and evidence |
|---|---|---|
| E1 | Which repository URL and release jobs carry forward after the baseline? | Integration lead verifies the proposed destination, history import, existing consumers, build matrix and rollback tags before cutover |
| E2 | Should the new envelope live in a shared crate or extend an existing project codec? | Engine and storage leads compare a minimal round trip, unknown-file preservation, memory cost and legacy readers |
| E3 | What version and ID guarantees are needed for blocks, parent links and effect membership? | Authoring lead tests duplicate, manual branch edits, import, driver routes and undo across revisions |
| E4 | Which archive encoding, asset limits and cloud storage layout meet device budgets? | Storage and hosting leads measure real Temple and larger installation packages, streaming, revision retention and failure recovery |
| E5 | What visual fidelity and performance thresholds are required for WGPU cutover? | Stage lead records target devices, camera fixtures, atlas quality, permissible visual differences and capture latency budgets |
| E6 | Which commands are available in connected or live sessions? | Engine and Studio leads specify authority, preview isolation, transport review and refusal cases. Keep the pilot capture-only |
| E7 | How much history is retained, and what is allowed into AI context? | Stagehand and hosting leads specify retention, project disclosure, context limits, quotas and redaction tests |

**Immediate coordination request.** Review the P0 baseline and identify the P1–P3 implementers. Use G2 and G7 as the first shared demonstrations. Remaining decisions can stay open until their dependency points. Do not retire the working prototype or change existing project links during this phase.

[Active implementation notes and test checklist](coordination/README.md)
