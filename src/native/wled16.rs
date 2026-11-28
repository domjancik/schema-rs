use super::{num, pixels, text, Spec};
use crate::{
    inputs::Inputs,
    model::{Bank, Fixture, Result},
    scenic,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, sync::OnceLock};
use wasmi::{
    Config, Engine, Instance, Linker, Memory, Module, Store, StoreLimits, StoreLimitsBuilder,
};

const PREFIX: &str = "Create.Color.Pixel.WLED16.";
static BACKEND: OnceLock<Backend> = OnceLock::new();
const PAGE: usize = 65536;
const MEMORY_LIMIT: usize = 16 * PAGE;
const CHUNK: usize = 256;
const FRAME_MS: u64 = 23;
const FRAME_FUEL: u64 = 5_000_000;

type Properties = BTreeMap<String, Value>;

#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct State {
    module: String,
    width: usize,
    height: usize,
    start: f64,
    step: u64,
    length: usize,
    chunks: Vec<(usize, Vec<u8>)>,
    pixels: Vec<u32>,
    image: Option<(String, f64)>,
}

impl State {
    pub(crate) fn is_empty(&self) -> bool {
        self.module.is_empty() && self.image.is_none()
    }

    pub(crate) fn validate(&self, time: f64) -> Result<()> {
        if self
            .image
            .as_ref()
            .is_some_and(|(name, start)| name.len() > 200 || !(0. ..=time).contains(start))
        {
            return Err("Invalid WLED Image checkpoint".into());
        }
        if self.module.is_empty() {
            if self.length != 0 || !self.chunks.is_empty() || !self.pixels.is_empty() {
                return Err("Invalid empty WLED renderer state".into());
            }
            return Ok(());
        }
        if !self.start.is_finite()
            || !(0. ..=time).contains(&self.start)
            || self.width.checked_mul(self.height) != Some(self.pixels.len())
            || !(1..=512).contains(&self.pixels.len())
            || self.step > (((time - self.start) * 1000. / FRAME_MS as f64) + 1e-6) as u64
            || self.length > MEMORY_LIMIT
            || self.length == 0
            || !self.length.is_multiple_of(PAGE)
            || self.chunks.len() > self.length / CHUNK
            || self.chunks.windows(2).any(|pair| pair[0].0 >= pair[1].0)
            || self
                .chunks
                .iter()
                .any(|(index, data)| *index >= self.length / CHUNK || data.len() != CHUNK)
            || backend().is_none_or(|b| b.fingerprint != self.module)
        {
            return Err("Invalid or incompatible WLED renderer checkpoint".into());
        }
        Ok(())
    }
}

struct Effect {
    index: u32,
    shape: u32,
    spec: Spec,
    info: Map<String, Value>,
}

struct Backend {
    module: Module,
    fingerprint: String,
    baseline: Vec<u8>,
    effects: BTreeMap<String, Effect>,
}

struct Guest {
    instance: Instance,
    memory: Memory,
    store: Store<StoreLimits>,
}

impl Guest {
    fn new(module: &Module) -> Result<Self> {
        let mut store = Store::new(
            module.engine(),
            StoreLimitsBuilder::new()
                .memory_size(MEMORY_LIMIT)
                .table_elements(4096)
                .instances(1)
                .memories(1)
                .tables(1)
                .build(),
        );
        store.limiter(|limits| limits);
        store.set_fuel(FRAME_FUEL).map_err(problem)?;
        let instance = Linker::new(module.engine())
            .instantiate(&mut store, module)
            .and_then(|pre| pre.start(&mut store))
            .map_err(problem)?;
        let memory = instance
            .get_memory(&store, "memory")
            .ok_or("Missing WLED guest memory")?;
        let mut guest = Self {
            instance,
            memory,
            store,
        };
        guest.call::<(), ()>("_initialize", ())?;
        Ok(guest)
    }

    fn call<P, R>(&mut self, name: &str, params: P) -> Result<R>
    where
        P: wasmi::WasmParams,
        R: wasmi::WasmResults,
    {
        self.instance
            .get_typed_func::<P, R>(&self.store, name)
            .and_then(|func| func.call(&mut self.store, params))
            .map_err(problem)
    }

    fn string(&self, pointer: u32) -> Result<String> {
        let memory = self.memory.data(&self.store);
        let offset = pointer as usize;
        if pointer == 0 || offset >= memory.len() {
            return Err("Invalid WLED metadata pointer".into());
        }
        let view = &memory[offset..(offset + 1024).min(memory.len())];
        let end = view
            .iter()
            .position(|&value| value == 0)
            .ok_or("WLED metadata exceeds 1024 bytes")?;
        std::str::from_utf8(&view[..end])
            .map(str::to_owned)
            .map_err(problem)
    }

    fn write(&mut self, offset: u32, bytes: &[u8]) -> Result<()> {
        if offset == 0 {
            return Err("Invalid WLED input buffer".into());
        }
        self.memory
            .write(&mut self.store, offset as usize, bytes)
            .map_err(problem)
    }

    fn restore(&mut self, state: &State) -> Result<()> {
        let original = self.memory.data(&self.store).len();
        if state.length < original || state.length > MEMORY_LIMIT {
            return Err("Incompatible WLED memory size".into());
        }
        if state.length > original {
            self.memory
                .grow(&mut self.store, ((state.length - original) / PAGE) as u64)
                .map_err(problem)?;
        }
        let target = self.memory.data_mut(&mut self.store);
        for (index, bytes) in &state.chunks {
            let start = index * CHUNK;
            target[start..start + CHUNK].copy_from_slice(bytes);
        }
        Ok(())
    }
}

fn problem(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn backend() -> Option<&'static Backend> {
    BACKEND.get()
}

pub(crate) fn install(bytes: &[u8]) -> Result<()> {
    if scenic::catalog_initialized() {
        return Err("Install the WLED renderer before opening the engine catalog".into());
    }
    let backend = load_backend(bytes)?;
    BACKEND
        .set(backend)
        .map_err(|_| "WLED renderer already installed".into())
}

fn load_backend(bytes: &[u8]) -> Result<Backend> {
    if bytes.is_empty() || bytes.len() > 2 * 1024 * 1024 {
        return Err("No WLED renderer installed".into());
    }
    let mut config = Config::default();
    config.consume_fuel(true);
    let engine = Engine::new(&config);
    let module = Module::new(&engine, bytes).map_err(problem)?;
    if module.imports().len() != 0 {
        return Err("WLED renderer must have no host imports".into());
    }
    let mut guest = Guest::new(&module)?;
    let baseline = guest.memory.data(&guest.store).to_vec();
    if guest.call::<(), u32>("abi_version", ())? != 3 {
        return Err("Unsupported WLED renderer ABI".into());
    }

    let count = guest.call::<(), u32>("effect_count", ())?;
    let palette_count = guest.call::<(), u32>("palette_count_v2", ())?;
    if count != 223 || palette_count != 72 {
        return Err("WLED renderer manifest mismatch".into());
    }
    let palette = (0..palette_count)
        .map(|id| {
            let pointer = guest.call::<u32, u32>("palette_name_v2", id)?;
            guest.string(pointer)
        })
        .collect::<Result<Vec<_>>>()?;
    let names: BTreeMap<String, String> =
        serde_json::from_str(include_str!("wled16-effects.json")).map_err(problem)?;
    let ids: BTreeMap<_, _> = names.iter().map(|(id, name)| (name.as_str(), id)).collect();
    let mut effects = BTreeMap::new();
    for index in 0..count {
        let name_ptr = guest.call::<u32, u32>("effect_name_ptr", index)?;
        let name = guest.string(name_ptr)?;
        let Some(id) = ids.get(name.as_str()) else {
            continue;
        };
        let meta_ptr = guest.call::<u32, u32>("effect_meta", index)?;
        let meta = guest.string(meta_ptr)?;
        let shape = guest.call::<u32, u32>("effect_dimensions", index)?;
        if effects
            .insert(
                format!("{PREFIX}{id}"),
                describe(id, &name, &meta, index, shape, &palette),
            )
            .is_some()
        {
            return Err("Duplicate WLED renderer effect".into());
        }
    }
    if effects.len() != 214
        || effects
            .keys()
            .any(|key| matches!(key.strip_prefix(PREFIX), Some("53" | "77")))
    {
        return Err("Unexpected WLED renderer effects".into());
    }
    let mut copy = describe("77", "Copy Segment", "Copy Segment@,Color shift,Lighten,Brighten,,Transpose,Full stack (last frame);;;12;ix=0,c1=0,c2=0", 0, 3, &palette);
    copy.info
        .insert("wled_adapter".into(), json!("copy_segment"));
    copy.spec.defaults.insert("Fixture".into(), json!(""));
    for (key, max) in [
        ("Source Columns", 512),
        ("Source Layer", crate::model::MAX_LAYERS - 1),
    ] {
        copy.spec.defaults.insert(key.into(), json!(0));
        copy.spec.types.insert(key.into(), "Int32".into());
        copy.spec.ranges.insert(key.into(), [0., max as f64]);
    }
    copy.info.insert("description".into(), json!("Copy a current-frame color input or the previous frame of another fixture. Source Columns sets the logical matrix width. Transpose swaps its axes."));
    effects.insert(format!("{PREFIX}77"), copy);
    let mut image = describe(
        "53",
        "Image",
        "Image@!,Blur,;;;12;sx=128,ix=0",
        0,
        3,
        &palette,
    );
    image.info.insert("wled_adapter".into(), json!("gif_image"));
    image.info.insert("description".into(), json!("Animate a GIF resource from the current project bundle. Set Columns for a row-major matrix."));
    image.spec.defaults.insert("Image".into(), json!(""));
    effects.insert(format!("{PREFIX}53"), image);
    Ok(Backend {
        module,
        fingerprint: format!("{:x}", Sha256::digest(bytes)),
        baseline,
        effects,
    })
}

fn describe(
    id: &str,
    name: &str,
    metadata: &str,
    index: u32,
    shape: u32,
    palettes: &[String],
) -> Effect {
    let mut fields = metadata
        .split_once('@')
        .map_or("", |(_, rest)| rest)
        .split(';');
    let sliders = fields.next().unwrap_or("");
    let colors = fields.next().unwrap_or("");
    let palette = fields.next().unwrap_or("");
    let flags = fields.next().unwrap_or("");
    let effect_defaults: BTreeMap<&str, f64> = fields
        .next()
        .unwrap_or("")
        .split(',')
        .filter_map(|pair| {
            let (key, text) = pair.split_once('=')?;
            Some((key, text.parse().ok()?))
        })
        .collect();
    let d = |key, fallback| effect_defaults.get(key).copied().unwrap_or(fallback);
    let mut spec = Spec {
        basis: String::new(),
        defaults: [("Seed".into(), json!(0))].into_iter().collect(),
        types: [("Seed".into(), "Int32".into())].into_iter().collect(),
        options: BTreeMap::new(),
        ranges: BTreeMap::new(),
    };
    let mut labels = Properties::new();
    let keys = [
        "Speed",
        "Intensity",
        "Custom 1",
        "Custom 2",
        "Custom 3",
        "Option 1",
        "Option 2",
        "Option 3",
    ];
    let sources = ["sx", "ix", "c1", "c2", "c3", "o1", "o2", "o3"];
    for (slot, label) in sliders.split(',').take(keys.len()).enumerate() {
        if label.is_empty() {
            continue;
        }
        let key = keys[slot];
        if slot < 5 {
            let max = if slot == 4 { 31. } else { 255. };
            let fallback = if slot == 4 { 16. } else { 128. };
            spec.defaults
                .insert(key.into(), json!(d(sources[slot], fallback) / max));
            spec.ranges.insert(key.into(), [0., 1.]);
        } else {
            spec.defaults
                .insert(key.into(), json!(d(sources[slot], 0.) != 0.));
        }
        if label != "!" {
            labels.insert(key.into(), json!(label));
        }
    }
    for (slot, key) in ["Color", "Background", "Accent"].into_iter().enumerate() {
        let label = colors.split(',').nth(slot).unwrap_or("");
        if label.is_empty() && !(slot == 0 && id == "0") {
            continue;
        }
        spec.defaults.insert(
            key.into(),
            json!(if slot == 0 { "#ffa000" } else { "#000000" }),
        );
        spec.types.insert(key.into(), "Color".into());
        if !label.is_empty() && label != "!" {
            labels.insert(key.into(), json!(label));
        }
    }
    if !palette.is_empty() {
        spec.defaults
            .insert("Palette".into(), json!(d("pal", 0.) as u32));
        spec.options.insert("Palette".into(), palettes.to_vec());
        spec.types.insert("Palette".into(), "EnumIndex".into());
    }
    if shape & 2 != 0 {
        spec.defaults.insert("Columns".into(), json!(0));
        spec.types.insert("Columns".into(), "Int32".into());
        spec.ranges.insert("Columns".into(), [0., 512.]);
    }
    if flags.contains('v') || flags.contains('f') {
        spec.defaults.insert("Audio slot".into(), json!(-1));
        spec.types.insert("Audio slot".into(), "Int32".into());
        spec.ranges.insert("Audio slot".into(), [-1., 63.]);
    }
    if id == "122" {
        spec.defaults.insert("Text".into(), json!("Schéma"));
    }
    let domain = match shape {
        1 => "strip",
        2 => "matrix",
        _ => "strip matrix",
    };
    let info = json!({
        "name": format!("WLED {name}"),
        "category": "WLED 16",
        "domain": "Color",
        "summary": format!("{name} from WLED 16.0.1"),
        "description": format!("Original WLED effect {id} on {domain} pixels. A matrix uses a row-major color bank."),
        "keywords": ["wled", "pixel", domain, id],
        "inputs": "Optional ordered foreground, background and accent colors",
        "output": "Colors",
        "icon": "icons/Create.Color.Pixel.Rainbow.svg",
        "options": spec.options,
        "parameter_types": spec.types,
        "wled_shape": shape,
        "property_labels": labels,
        "driver_exclusions": ["Seed", "Columns", "Audio slot"]
    }).as_object().unwrap().clone();
    Effect {
        index,
        shape,
        spec,
        info,
    }
}

pub(crate) fn specs() -> impl Iterator<Item = (&'static str, &'static Spec)> {
    backend().into_iter().flat_map(|backend| {
        backend
            .effects
            .iter()
            .map(|(key, effect)| (key.as_str(), &effect.spec))
    })
}

pub(crate) fn info(key: &str) -> Option<Map<String, Value>> {
    Some(backend()?.effects.get(key)?.info.clone())
}

pub(crate) fn supported(key: &str) -> bool {
    key.starts_with(PREFIX) && backend().is_some_and(|backend| backend.effects.contains_key(key))
}

pub(crate) struct Context<'a> {
    pub fixture: &'a Fixture,
    pub inputs: &'a Inputs,
    pub prior: &'a crate::model::Snapshot,
    pub resources: &'a BTreeMap<String, Vec<u8>>,
    pub identity: &'a str,
    pub time: f64,
}

pub(crate) fn evaluate(
    key: &str,
    props: &Properties,
    children: &[Bank],
    bank: &mut Bank,
    state: &mut State,
    context: Context<'_>,
) -> Result<()> {
    let backend = backend().ok_or("WLED renderer unavailable")?;
    if key == "Create.Color.Pixel.WLED16.53" {
        return image(backend, props, bank, state, context);
    }
    if key == "Create.Color.Pixel.WLED16.77" {
        return copy_segment(backend, props, children, bank, context);
    }
    let effect = backend.effects.get(key).ok_or("WLED effect unavailable")?;
    let count = pixels::count(bank, context.fixture);
    let columns = num(props, "Columns", 0.) as usize;
    let (width, height) = if columns == 0 && effect.shape & 1 != 0 {
        (count, 1)
    } else if effect.shape & 2 != 0
        && (2..count).contains(&columns)
        && count.is_multiple_of(columns)
    {
        (columns, count / columns)
    } else {
        return Err("Set Columns so the fixture has a complete WLED matrix with at least two rows and columns".into());
    };

    if state.module != backend.fingerprint || (state.width, state.height) != (width, height) {
        let mut next = State {
            module: backend.fingerprint.clone(),
            width,
            height,
            start: context.time,
            ..State::default()
        };
        render(backend, effect, props, children, &mut next, &context, 0)?;
        *state = next;
    }
    let target =
        ((context.time - state.start).max(0.) * 1000. / FRAME_MS as f64 + 1e-9).floor() as u64;
    if state.length == 0 || state.step < target {
        render(backend, effect, props, children, state, &context, target)?;
    }
    let mut out: Vec<_> = state
        .pixels
        .iter()
        .map(|&packed| rgba(packed, 1.))
        .collect();
    if context.fixture.pixel_reverse {
        out.reverse();
    }
    bank.colors = Some(out);
    Ok(())
}

fn image(
    backend: &Backend,
    props: &Properties,
    bank: &mut Bank,
    state: &mut State,
    context: Context<'_>,
) -> Result<()> {
    let file = text(props, "Image", "");
    if !file.to_ascii_lowercase().ends_with(".gif") {
        return Err("Choose a GIF filename from the project bundle".into());
    }
    let bytes = context
        .resources
        .get(file)
        .ok_or("WLED Image GIF is missing from the project bundle")?;
    let count = pixels::count(bank, context.fixture);
    let columns = num(props, "Columns", 0.) as usize;
    let width = if columns == 0 { count } else { columns };
    if !count.is_multiple_of(width) {
        return Err("WLED Image needs complete matrix rows".into());
    }
    let height = count / width;
    let previous = state.image.as_ref().filter(|(name, _)| name == file);
    let start = previous.map_or(context.time, |(_, start)| *start);
    let milliseconds = ((context.time - start).max(0.) * 1000. + 1e-6) as u64;
    let option = |key, default| (num(props, key, default).clamp(0., 1.) * 255.).round() as u32;
    let mut frame = super::wled_image::frame(
        bytes,
        width,
        height,
        milliseconds,
        u64::from(option("Speed", 128. / 255.)),
    )?;
    let blur = option("Intensity", 0.);
    if blur > 1 {
        let mut guest = Guest::new(&backend.module)?;
        let offset = guest.call::<(), u32>("image_pixels_v3", ())?;
        let bytes: Vec<u8> = frame.iter().flat_map(|value| value.to_le_bytes()).collect();
        guest.write(offset, &bytes)?;
        if guest.call::<_, u32>("blur_image_v3", (width as u32, height as u32, blur))? == 0 {
            return Err("The WLED Image blur pass failed".into());
        }
        let mut output = vec![0; bytes.len()];
        guest
            .memory
            .read(&guest.store, offset as usize, &mut output)
            .map_err(problem)?;
        frame = output
            .chunks_exact(4)
            .map(|pixel| u32::from_le_bytes(pixel.try_into().unwrap()))
            .collect();
    }
    if previous.is_none() {
        state.image = Some((file.to_owned(), start));
    }
    let mut colors: Vec<_> = frame.into_iter().map(|color| rgba(color, 1.)).collect();
    if context.fixture.pixel_reverse {
        colors.reverse();
    }
    bank.colors = Some(colors);
    Ok(())
}

fn copy_segment(
    backend: &Backend,
    props: &Properties,
    children: &[Bank],
    bank: &mut Bank,
    context: Context<'_>,
) -> Result<()> {
    let reference = text(props, "Fixture", "");
    let source = if reference.is_empty() {
        children
            .iter()
            .find_map(|input| input.colors.as_deref())
            .ok_or("Copy Segment requires a color input or a fixture reference")?
    } else {
        if reference == context.fixture.id {
            return Err("Copy Segment needs another fixture or a higher-layer color input".into());
        }
        let Some(published) = context
            .prior
            .fixtures
            .iter()
            .find(|f| f.fixture.id == reference)
        else {
            // The referenced fixture may not have published its first frame yet.
            bank.colors = Some(vec![[0., 0., 0., 1.]; pixels::count(bank, context.fixture)]);
            return Ok(());
        };
        let layer = num(props, "Source Layer", 0.) as usize;
        let full_stack = super::flag(props, "Option 2", false);
        if full_stack {
            published.result.colors.as_deref()
        } else {
            published
                .layers
                .get(layer)
                .and_then(|bank| bank.colors.as_deref())
        }
        .unwrap_or_default()
    };
    let count = pixels::count(bank, context.fixture);
    let columns = num(props, "Columns", 0.) as usize;
    let source_columns = num(props, "Source Columns", 0.) as usize;
    if (columns != 0 && !count.is_multiple_of(columns))
        || (source_columns != 0
            && (source_columns > 512 || !source.len().is_multiple_of(source_columns)))
    {
        return Err("Copy Segment needs complete matrix rows in source and destination".into());
    }
    let transpose = super::flag(props, "Option 1", false);
    let color_control = |key| (num(props, key, 0.).clamp(0., 1.) * 255.).round() as u32;
    let controls = color_control("Intensity")
        | color_control("Custom 1") << 8
        | color_control("Custom 2") << 16;
    let mut guest = Guest::new(&backend.module)?;
    let mut out = Vec::with_capacity(count);
    for index in 0..count {
        let input = if source_columns > 0 {
            let (x, y) = if columns == 0 {
                (index, 0)
            } else {
                (index % columns, index / columns)
            };
            let (x, y) = if transpose { (y, x) } else { (x, y) };
            if x < source_columns {
                source.get(y * source_columns + x)
            } else {
                None
            }
        } else {
            source.get(index)
        };
        let original = input.copied().unwrap_or([0., 0., 0., 1.]);
        let packed = guest.call::<_, u32>("adjust_color_v3", (packed_rgb(original), controls))?;
        out.push(rgba(packed, original[3]));
    }
    if context.fixture.pixel_reverse {
        out.reverse();
    }
    bank.colors = Some(out);
    Ok(())
}

fn packed_rgb(color: [f64; 4]) -> u32 {
    color[..3].iter().fold(0, |value, channel| {
        (value << 8) | ((channel.clamp(0., 1.) * 255.).round() as u32)
    })
}

fn rgba(color: u32, alpha: f64) -> [f64; 4] {
    let white = (color >> 24) as u8;
    let [r, g, b] =
        [16, 8, 0].map(|shift| f64::from(((color >> shift) as u8).saturating_add(white)) / 255.);
    [r, g, b, alpha]
}

fn render(
    backend: &Backend,
    effect: &Effect,
    props: &Properties,
    children: &[Bank],
    state: &mut State,
    context: &Context<'_>,
    target: u64,
) -> Result<()> {
    let mut guest = Guest::new(&backend.module)?;
    let first = if state.length == 0 {
        let authored = num(props, "Seed", 0.) as i64 as u32;
        let seed = context
            .identity
            .bytes()
            .fold(authored ^ 2166136261, |hash, byte| {
                (hash ^ u32::from(byte)).wrapping_mul(16777619)
            });
        let status = guest.call::<_, u32>(
            "init",
            (state.width as u32, state.height as u32, effect.index, seed),
        )?;
        if status == 0 {
            return Err("WLED renderer rejected fixture dimensions".into());
        }
        0
    } else {
        guest.restore(state)?;
        state.step + 1
    };
    apply_controls(&mut guest, props, children, context.inputs)?;
    let last = target.min(first + 11);
    let mut pointer = 0;
    for step in first..=last {
        guest.store.set_fuel(FRAME_FUEL).map_err(problem)?;
        pointer = guest.call::<_, u32>("draw", step.wrapping_mul(FRAME_MS) as u32)?;
    }
    let length = state.width * state.height;
    let memory = guest.memory.data(&guest.store);
    let offset = pointer as usize;
    let screen = memory
        .get(
            offset
                ..offset
                    .checked_add(4 * length)
                    .ok_or("WLED output pointer overflow")?,
        )
        .filter(|_| pointer != 0)
        .ok_or("WLED renderer returned an invalid pixel bank")?;
    state.pixels = screen
        .chunks_exact(4)
        .map(|bytes| u32::from_le_bytes(bytes.try_into().unwrap()))
        .collect();
    state.chunks = memory
        .chunks_exact(CHUNK)
        .enumerate()
        .filter(|(index, bytes)| {
            let offset = index * CHUNK;
            backend.baseline.get(offset..offset + CHUNK).map_or_else(
                || bytes.iter().any(|&byte| byte != 0),
                |original| original != *bytes,
            )
        })
        .map(|(index, bytes)| (index, bytes.to_vec()))
        .collect();
    state.length = memory.len();
    state.step = last;
    Ok(())
}

fn apply_controls(
    guest: &mut Guest,
    props: &Properties,
    children: &[Bank],
    inputs: &Inputs,
) -> Result<()> {
    let unit = |key, default| num(props, key, default).clamp(0., 1.);
    let byte = |key| (unit(key, 128. / 255.) * 255.).round() as u32;
    let packed =
        byte("Speed") | byte("Intensity") << 8 | byte("Custom 1") << 16 | byte("Custom 2") << 24;
    let mut settings = (unit("Custom 3", 16. / 31.) * 31.).round() as u32;
    for (i, key) in ["Option 1", "Option 2", "Option 3"].iter().enumerate() {
        settings |= u32::from(props.get(*key).and_then(Value::as_bool).unwrap_or(false)) << (5 + i);
    }
    settings |= (num(props, "Palette", 0.).round().clamp(0., 71.) as u32) << 8;
    let mask = [
        "Speed",
        "Intensity",
        "Custom 1",
        "Custom 2",
        "Custom 3",
        "Option 1",
        "Option 2",
        "Option 3",
        "Palette",
    ]
    .into_iter()
    .enumerate()
    .fold(0u32, |bits, (index, key)| {
        bits | (u32::from(props.contains_key(key)) << index)
    });
    guest.call::<_, ()>("controls_masked", (packed, settings, mask))?;
    let mut authored = ["Color", "Background", "Accent"].map(|key| {
        scenic::color(text(
            props,
            key,
            if key == "Color" { "#ffa000" } else { "#000000" },
        ))
        .unwrap_or([0.; 4])
    });
    let supplied = children
        .iter()
        .filter_map(|input| input.colors.as_ref()?.first());
    for (value, patch) in authored.iter_mut().zip(supplied) {
        *value = *patch;
    }
    let [primary, secondary, accent] = authored.map(packed_rgb);
    guest.call::<_, ()>("set_colors", (primary, secondary, accent))?;

    if let Some(text) = props.get("Text").and_then(Value::as_str) {
        let offset = guest.call::<(), u32>("text_ptr", ())?;
        let end = (0..=text.len().min(127))
            .rev()
            .find(|index| text.is_char_boundary(*index))
            .unwrap_or(0);
        let mut bytes = [0; 128];
        bytes[..end].copy_from_slice(&text.as_bytes()[..end]);
        guest.write(offset, &bytes)?;
        guest.call::<(), ()>("set_text", ())?;
    }
    let slot = num(props, "Audio slot", -1.) as i32;
    let audio = usize::try_from(slot)
        .ok()
        .and_then(|slot| inputs.audio.get(&slot));
    if slot >= 0 && audio.is_none() {
        return Err("The selected WLED audio slot has no analysis frame".into());
    }
    let offset = guest.call::<_, u32>("audio_input", u32::from(audio.is_some()))?;
    if let Some(audio) = audio {
        let mut bytes = [0; 32];
        bytes[..4].copy_from_slice(&((audio.level.clamp(0., 1.) * 255.) as f32).to_le_bytes());
        bytes[4..6]
            .copy_from_slice(&((audio.peak.clamp(0., 1.) * 255.).round() as u16).to_le_bytes());
        for (target, level) in bytes[6..22].iter_mut().zip(audio.bands.iter()) {
            *target = (level.clamp(0., 1.) * 255.).round() as u8;
        }
        bytes[22] = u8::from(audio.beats.iter().any(|&beat| beat));
        bytes[24..28].copy_from_slice(&(audio.pitch.clamp(1., 11025.) as f32).to_le_bytes());
        bytes[28..32].copy_from_slice(&((audio.power.clamp(0., 1.) * 255.) as f32).to_le_bytes());
        guest.write(offset, &bytes)?;
    }
    Ok(())
}
