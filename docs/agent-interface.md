# CLI and MCP

Schéma uses the same engine commands, project models, ScenicScript parser and validators across the CLI and MCP tools. Connected operations forward the requests to the native node. Offline operations evaluate an in-memory `EngineSession`.

## Offline capture and editing

```sh
schema-rs offline --project scene.json capture --frames 60 --dt 0.016666666666666666
schema-rs offline --project studio-project --name init capture
schema-rs offline --bundle scene.bundle.json capture
schema-rs offline --bundle scene.bundle.json validate --yaml look.scnq.yaml
```

`--project` accepts a full project JSON file or a project directory. Directories use the named layout, defaulting to `init`, and load local registry stacks, stored content, configured graph plugins and portable resources. Bundles carry their embedded registry and resources. Offline capture defaults to 120 frames at 60 Hz. Every offline host is capture-only and leaves its input files untouched.

`state` and `capture` return `{project,snapshot,...}` like the compact native state endpoint. The existing top-level `schema-rs capture` command accepts the same source and timing flags and retains its snapshot-only JSON shape. Without a source, offline mode uses the built-in demo.

Use `command` for typed revision-checked edits and `import` for putting a ScenicScript stack into a zero-based layer. Other operations include `catalog`, `inspect`, `history`, `performance_status`, `performance` and `bundle`. Pass operation arguments as JSON with `--input FILE`, or use `--input -` to read stdin. The catalog comes from the running engine. Command payloads use the engine's typed JSON definitions. For a one-shot offline edit, save the resulting bundle explicitly to a new file.

```sh
schema-rs offline --project scene.json command --input edit.json --output edited.bundle.json
```

```json
{"expected_revision":0,"command":{"type":"set_dimmer","fixture":"fixture-1","value":0.5}}
```

Get the expected revision from `state`. Loading a bundle can advance the revision during import. Put related edits in a single Batch to keep validation atomic.

## Project palettes and block usage

A palette is an ordered list of groups in `project.authoring.palette`. Read the current project, preserve its other authoring fields and send a revision-checked `set_authoring` command. If authoring is absent, start with `{"version":1}`. Palette-only changes are undoable and keep running cues intact. Projects without a palette load unchanged.

```json
{"version":1,"groups":[{"name":"Motion","blocks":["Create.Value.LFO","Modify.Color.Dim"]}]}
```

Use up to 64 groups with distinct trimmed names (case insensitive, 1-80 characters). Each group holds up to 512 unique canonical block keys. Keys are case sensitive, 1-256 bytes, without whitespace or control characters. An unavailable plugin key remains in its group. Adding a key neither loads a plugin nor restricts other blocks. Personal favorites and interaction histories stay outside the project.

```sh
schema-rs offline --project scene.json usage
schema-rs offline --bundle scene.bundle.json usage
schema-rs connected --server http://127.0.0.1:8787 usage
```

The read-only MCP tool `schema_usage` takes `{}`. HTTP and browser clients use `GET /api/usage`. Rust clients can call `Project::usage()` for authored stacks or `EngineSession::usage()` to include loaded registry assets. The report is computed only on request. It does not advance the clock.

Each `blocks` entry is keyed by block ID. `fixtures` counts distinct fixtures containing that block. Scope counts separate fixture stacks (`installed`), `director`, saved Show `cues`, registry `templates` and `stored_content`. A saved copy and an installed copy count once in their respective scopes. Each scope includes all `instances`, owners with drivers (`driven`), nodes anywhere in driver trees (`in_driver`), explicitly `bypassed` nodes and nodes in a `disabled_stack`. These subsets overlap. `skipped_cue_items` flags unreadable cue entries.

Counts describe authored structure, including disabled programs. They exclude palette entries, unused effect presets, execution frequency, plugin internals, history and personal actions.

## Connected CLI

```sh
schema-rs connected --server http://127.0.0.1:8787 catalog
schema-rs connected --server http://127.0.0.1:8787 capture
schema-rs connected --server http://127.0.0.1:8787 command --input edit.json
schema-rs connected --server http://127.0.0.1:8787 api GET /api/storage/versions
```

Connected capture reads the current publication. It does not advance the live clock. `preview_status` reads the installation preview status and `preview` accepts the existing [lease operations](installation-preview-api.md). The raw `api` command accepts GET or POST to the selected node's `/api/` paths for other operations. The client uses `SCHEMA_TOKEN` for direct engine authentication. For a device portal, `SCHEMA_PORTAL_SESSION` accepts an existing admin session cookie value. The client sends the node's Origin for POST requests and leaves login to the portal. Connected validation uses `POST /api/validate/stack` on builds with this interface.

## MCP over stdio

```json
{
  "mcpServers": {
    "schema": {
      "command": "schema-rs",
      "args": ["mcp", "offline", "--bundle", "/absolute/path/scene.bundle.json"]
    }
  }
}
```

Use the same executable with `["mcp","connected","--server","http://127.0.0.1:8787"]` for a running node. Connected MCP exposes read and validation tools by default. Start it with `--allow-write` to expose command, import, performance and preview actions on that node. Pass authentication through the client's environment. Offline MCP keeps a mutable in-memory session for the lifetime of the process. Use `schema_bundle` to retrieve the portable result. MCP uses newline-delimited JSON-RPC over stdio and supports the initialize-based protocol versions from 2024-11-05 through 2025-11-25.

The tool list describes the operation envelopes. Command variants and project data are governed by the Rust engine types, and block parameters by the live catalog. MCP does not maintain a separate model or command implementation.
