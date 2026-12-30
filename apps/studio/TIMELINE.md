# Timeline development build

Open **Widgets → Programming → Timeline** and choose **Create timeline**. Press the timeline name to switch definitions. Editing a definition never starts playback. Play, seek and loop share one engine playhead. Changing the active playback definition resets it. The daily dimmer schedule remains separate.

- Use the ruler to seek or enter seconds and beats precisely. Beats snaps to quarter beats. Editing BPM places a tempo change at the cursor. Key and clip times stay anchored to seconds.
- Expose a Block parameter and use **+ Parameter**. Enter a value to add or replace a key. Use Previous key and Next key for precise corrections. Use **Live override** and **Release** for temporary numeric changes. Other types use stepped keys.
- Click a curve segment or its starting key, then choose **Transition**. Hold waits until the next key, Linear changes at a constant rate, Ease in accelerates, Ease out decelerates, and Smooth eases at both ends. Each segment has its own setting. Editing the key value preserves the transition. Floats start linear and integers start held with rounding during playback. Discrete parameters always hold.
- The highlighted span is the edited interval. The line shows the authored curve before modulation. The lane readout uses the current evaluated value when available. The last key has no outgoing segment.
- Choose **Stack → Oscillate** for a playhead-synced oscillator. With keys present, the engine scales the curve above the parameter minimum. **Use stack only** removes keys with one undoable edit and drives the whole range. Copying a supported active Stack takes a snapshot. Advanced editing currently uses Stack JSON. Free-running, stateful and driven stacks outside the engine's seekable subset are rejected.
- Create a second timeline, return to the first and choose **+ Nested**. Instances share the source until you choose **Make independent**. Editing the new definition keeps its own nested links. Use the clip controls for start, length, offset, speed, repeat, gain and mute.
- Choose **+ Audio** to import. Browser and Windows open a file picker. Other desktop builds accept a local path. Native playback uses Rodio with WAV, MP3, FLAC and Vorbis support. Browser decoding depends on the installed browser. Playback speed also changes pitch.

## Media ownership

Small assets travel with the bundle within the shared 256 file and 8 MiB resource ceiling. Save a desktop project before adding a larger file. Long tracks live in the project's media/audio directory under the validated asset ID. The player streams the file. Keep the media folder with the project. Browser long files are session links and need relinking after a reload. The desktop importer refuses to overwrite an existing external track. Removing a clip does not delete underlying media.

Full editor connections send transport to the show host via /api/timeline. The connected project must have the corresponding timeline IDs. Commit draft changes separately. Host playback requires an installed player adapter. The standalone engine callback alone produces no sound. **Audition here** mirrors the host using locally available assets. Host position is polled, so audition is unsuitable for sample-accurate monitoring. No automatic media upload, hardware arming or instrument grant extension is involved.

## Workspace checks

Run `cargo test --locked -p schema-audio -p atelier --lib` and `cargo test --locked -p schema-rs --test timeline` from the repository root. Linux desktop builds require libasound2-dev. The engine stays device independent.

With Studio debug WASM staged using wasm-bindgen 0.2.129, run `node release/timeline-browser.cjs` and `node release/timeline-curves.cjs` from apps/studio with Chrome and playwright-core available. These checks use synthetic silence and an isolated browser profile. Legacy keys without easing still load. Keys with easing require an updated engine.
