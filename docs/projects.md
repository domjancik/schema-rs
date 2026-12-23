# Saved projects

Open **Projects** in Studio or the **SAVE / Projects** control in schémaboy. Choose **New saved project**, enter a display name and filesystem ID, then **Save new project**. Select an existing entry to **Save changes** or **Load selected project**. IDs use letters, digits, hyphens and underscores. The selected save target is remembered in that browser; it is a library selection, independent of engine undo.

Saving captures one published revision and does not alter the running scene, clock or undo history. Overwriting is explicit through selecting a saved entry and using Save changes. The API rejects an existing ID unless overwrite is true. Concurrent authored changes cause a revision conflict; refresh and retry.

Loading replaces the whole scene for all connected clients as one validated engine command. It resets node runtime, keeps the global clock, and disables Art-Net output. Undo restores the previous scene and output configuration; redo restores the loaded scene. The existing durable session preserves this history across restarts. Invalid or stale loads leave the running project unchanged.

## Project folders

Run Schéma with a folder containing a versioned `schema.json`. This manifest stores the project UUID, display name, format versions and file membership. A folder can move between computers. Its name and filesystem location can change without changing its identity.

```text
schema.json
layouts/main.json                  fixtures, geometry, groups and patch
models/dmx.json                    fixture models
config/outputs.json                transport, destinations, packing and defaults
config/dimming.json                daily schedule
config/authoring.json              palette, LED recipes and extensions
shows/main.json                    Show program
content/init.json                  per-fixture layers
content/director.json              Director layers
content/presets.json
content/sequences.json
stacks/*.json                      reusable stacks
resources/                         original binary files by relative path
resources-data/{audio,textures}.json
plugins/packages.json
studio/                            optional editor data
```

Use one writer per folder. A save rewrites changed files, journals previous versions under `.schema/` and publishes the manifest last. An interrupted update reads the previous generation until the next successful save. Unlisted files stay on disk and are excluded from the portable file set. Keep `.schema/` and `.session/` private. To transfer a project use the folder API or export a bundle. A bundle includes the engine's resources and packages and omits editor extras.

A named library save creates a self-contained folder under `projects/<id>/revisions/<generation>/` and switches `projects/<id>/project.json` once complete. Overwriting a named save keeps its UUID. Save As from a mounted project creates another UUID. Old generations remain available on disk. Existing paired registry snapshots and legacy generations remain readable. Saving a named legacy entry creates a new generation. Layout and content operations on a mounted folder's `init` update that folder. Save a structural change involving both together. Other named partial snapshots continue to use the registry.

## Migrate without replacing an original

```sh
schema-rs init --project new-show
schema-rs migrate-project old-workspace converted
schema-rs migrate-project old-workspace converted-show --name show
schema-rs migrate-project scene.bundle.json converted-bundle
schema-rs migrate-project session.json recovered
schema-rs offline --project recovered bundle
schema-rs serve --project recovered --fresh-session
```

The destination must be new. The converter also accepts plain Rust project JSON. It validates the result, reopens it and builds a capture engine. For session imports, the disarmed checkpoint with undo, redo and named checkpoints is at `recovered/.schema/legacy-session.json`. To resume that history explicitly use `schema-rs serve --project recovered --resume-session recovered/.schema/legacy-session.json` before editing. This restores the checkpoint's project. A normal folder open uses the saved project. The host can still resume its own `.session/session.json` or protected startup baseline. Use `--fresh-session` to start from folder data instead. Keep original files until you have checked the new copy.

## Machine settings

The project owns its output topology, including transport, destination IDs, default addresses or device, packing, and fixture universes and channels. Machine settings can replace the primary target, named endpoint addresses, USB device or frame rate. A missing file inherits the defaults. A malformed file, unknown destination, mismatched UUID or conflicting address blocks output. The native sender resolves overrides on arming and configuration changes. Disarm and re-arm after editing an override file. The folder and the resolved configuration both open disarmed.

Place `overrides/<project-uuid>.json` below the absolute `SCHEMA_MACHINE_DIR` or the current account's default machine directory.

- Windows uses `%LOCALAPPDATA%/Schema/machine`.
- macOS uses `~/Library/Application Support/Schema/machine`.
- Linux uses `$XDG_CONFIG_HOME/schema/machine` or `~/.config/schema/machine`.

For a project with a destination named left, an example override is

```json
{
  "project_id": "8268b639-26cc-43d6-aef7-86930fb79d8f",
  "destinations": {"left": "127.0.0.3:6454"},
  "fps": 30
}
```

## Studio integration

Use `project_folder::Folder { id, bundle, extras }` and the engine's `Bundle`. Supply a lowercase v4 UUID using `uuid(random_bytes)` or native `new_id()`. Detect `schema.json` then use `Folder::load` and `save` on desktop or `from_files` and `files` on web. For a slot replacement with a different UUID, save in a fresh directory and switch the slot pointer. The extras key `editor.json` maps to `studio/editor.json`. Use `into_bundle()` for engine transfer. It carries the UUID under the reserved `authoring.schema_project_id` key, which is omitted from the folder's authoring file. The manifest remains authoritative. Use `Overrides::load(&machine_root()?, &folder.id)` and `folder.effective_output(&overrides)` for review. Never write resolved settings into the project. Arming is a separate host action.

API: GET /api/projects; POST /api/projects/save with id, title, overwrite, expected_revision; POST /api/projects/load with id, expected_revision. Existing token and same-origin guards apply. Disk I/O and validation run outside engine evaluation; IDs and filesystem containment are checked.


## Transfer projects and content between servers

Open **Projects → Transfer manager** in Studio or Schémaboy. The manager shows **This server** and **Other server**, including their actual addresses and current project names. Each side lists the running project, named saves, content presets, and received portable copies. Search narrows the list.

Choose a saved server or enter the Orange Pi engine address, such as `http://lighting-server.local:8787`, using its wired or access-point connection. Enter that server’s Schéma access key and press Connect. This is the engine key, not the captive-portal administrator PIN. Addresses can be remembered through the existing saved-server list; remote keys remain only in the open dialog and are cleared on close. Native transfers accept private LAN/loopback addresses, with normal certificate verification for HTTPS endpoints. They do not discover or scan the network.

Select an item on This server, review its **Copy ID** and **Display name**, then **Send copy →**. Selecting an item on Other server changes the action to **← Receive copy**. A transfer saves a portable copy; it never loads the project, replaces the destination scene, changes output settings or adds undo entries. Existing portable IDs require an explicit Replace choice and the current content hash. A concurrent replacement is rejected, and successful replacements retain the previous file in library backups. Publishing under an existing conflicting preset name requires a new copy ID.

Received copies appear under **Portable library**. Select a local copy and choose **Load project · output off**, or **Apply content**. A project load restores its resources/component definitions, retains the destination server’s hardware routing, and disables physical output as one undoable change. Content applies its saved fixture IDs/layers, retaining fixture layout, output configuration and unaffected layer runtime state. It does not remap fixture IDs: transfer/load the complete project first when the other server has a different layout. Receiving content does not register it with the active Director: an armed cue could otherwise react merely to a file arriving. Choose **Publish preset** separately to make it available in ordinary Content library/Director selectors. Publishing may cause active cues using that name to run. Existing different presets cannot be replaced by publishing; use a different copy ID. When a preset introduces component dependencies, apply it from the manager to install those dependencies before publishing. Resource or component-name conflicts are reported instead of overwriting existing definitions. An unreferenced workspace startup snapshot (`init`) stays in the archive without replacing the destination’s startup provider; an explicit dependency on that name still receives the ordinary conflict check.

**Download file** and **Import file… → Save file here** provide the same portable workflow without a simultaneous network connection. Files contain authored data, registered assets, bounded resource bytes and component definitions; they do not transfer live undo history, engine credentials or hardware enablement. The complete shared workspace asset set is included, matching portable bundles. Current library files use `schema-library-item` version 1, containing existing versioned bundle/content documents. Older portable project bundles can also be imported. Unsupported future versions fail without changing existing saved data.

The public/browser-only editor supports file download/import and persistent portable copies in IndexedDB. Direct server-to-server connections require a hosted PC/Pi instance; the browser UI offers the file path instead of bypassing browser network protections. Its IndexedDB upgrade adds a library store (schema 3), preserving existing projects, sessions and migration backups.

Native copies are saved as `library/project/<id>.json` or `library/content/<id>.json`; replacements retain `library/backups/…` files. Stored project copies remain distinct from the existing named project saves. Payloads preserve typed numbers as JSON text across JavaScript relays, preventing `1.0`/`1` conversion from creating false resource conflicts. Transfers are limited to 64 MiB and use the existing API authentication/same-origin protections. The peer bridge pins resolved private addresses, refuses redirects/proxies and does not forward a key to another host. Network and disk work stays outside engine evaluation.

API: `GET /api/library`; `POST /api/library/export {key}`; `/api/library/import {item, expected_hash?}`; `/api/library/load {key, expected_revision}`; `/api/library/publish {key, expected_revision}`. Hosted instances also expose `/api/library/peer {peer:{origin,token}, operation:list|export|import, …}` for the fixed library operations only. Direct copies require both engines to support library protocol 1; update older devices before connecting.
