// Only host configuration may supply modules. Project bundles contain graph declarations.
const MAX_MESSAGE_BYTES = 64 * 1024;
const MAX_MODULE_BYTES = 4 * 1024 * 1024;
const encoder = new TextEncoder();
const decoder = new TextDecoder("utf-8", {fatal: true});

async function readBounded(response, maximum) {
  if (!response.ok || !response.body) throw Error("Pixel extension asset could not be read");
  const data = new Uint8Array(maximum);
  const reader = response.body.getReader();
  let length = 0;
  while (true) {
    const {done, value} = await reader.read();
    if (done) return data.subarray(0, length);
    if (length + value.length > data.length) {
      await reader.cancel();
      throw Error("Pixel extension asset exceeds its size limit");
    }
    data.set(value, length);
    length += value.length;
  }
}

function drawModule(plugin, request) {
  const input = encoder.encode(request);
  if (input.length > MAX_MESSAGE_BYTES) throw Error("Pixel extension request exceeds its limit");
  let start = plugin.request_buffer();
  new Uint8Array(plugin.memory.buffer, start, input.length).set(input);
  const length = plugin.render(input.length);
  if (!(length > 0 && length <= MAX_MESSAGE_BYTES)) {
    throw Error("Invalid pixel extension response length");
  }
  start = plugin.response_buffer();
  return decoder.decode(new Uint8Array(plugin.memory.buffer, start, length));
}

async function verifiedAsset(url, sha256, maximum) {
  const response = await fetch(url, {redirect: "error", signal: AbortSignal.timeout(5000)});
  const bytes = await readBounded(response, maximum);
  const digest = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));
  const hex = Array.from(digest, byte => byte.toString(16).padStart(2, "0")).join("");
  if (hex !== sha256.toLowerCase()) throw Error("Pixel extension asset hash differs");
  return bytes;
}

// Host deployments can stage separately licensed providers beside the app.
export async function hostedPixelExtensions(excluded) {
  const providers = new Map();
  try {
    const response = await fetch(new URL("/pixel-extensions.json", location.origin),
      {redirect: "error", cache: "no-cache", signal: AbortSignal.timeout(5000)});
    if (response.status === 404) return providers;
    const config = JSON.parse(decoder.decode(await readBounded(response, 16384)));
    if (config.protocol !== 1 || !Array.isArray(config.extensions) || config.extensions.length > 8) {
      throw Error("Invalid hosted pixel extension configuration");
    }
    for (const item of config.extensions) {
      if (excluded.has(item.id) || providers.has(item.id)) continue;
      try {
        const manifest = new URL(item.manifest_url, import.meta.url);
        if (manifest.origin !== location.origin || !manifest.pathname.endsWith("/plugin.json")
            || !/^[0-9a-f]{64}$/i.test(item.manifest_sha256)) {
          throw Error("Invalid hosted pixel extension manifest identity");
        }
        const [text, render] = await Promise.all([
          verifiedAsset(manifest, item.manifest_sha256, 1024 * 1024)
            .then(bytes => decoder.decode(bytes)),
          pixelExtensionBridge([item]),
        ]);
        if (JSON.parse(text).id !== item.id) throw Error("Pixel extension manifest ID differs");
        providers.set(item.id, {text, render});
      } catch (error) {
        console.warn("Hosted pixel extension unavailable", item.id, error.message);
      }
    }
  } catch (error) {
    console.warn("Hosted pixel extensions unavailable", error.message);
  }
  return providers;
}

export async function pixelExtensionBridge(configurations = []) {
  if (!Array.isArray(configurations) || configurations.length > 8) {
    throw Error("Invalid pixel extension configurations");
  }
  const modules = new Map();
  for (const configuration of configurations) {
    const {id, url, sha256} = configuration;
    const normalized = new URL(url, import.meta.url);
    if (!/^[A-Za-z0-9_-]{1,64}$/.test(id) || modules.has(id)
        || normalized.origin !== location.origin || !normalized.pathname.endsWith(".wasm")
        || !/^[0-9a-f]{64}$/i.test(sha256)) {
      throw Error("Invalid pixel extension module identity");
    }
    const bytes = await verifiedAsset(normalized, sha256, MAX_MODULE_BYTES);
    const module = await WebAssembly.compile(bytes);
    if (WebAssembly.Module.imports(module).length) throw Error("Pixel extension cannot import host APIs");
    const plugin = (await WebAssembly.instantiate(module)).exports;
    if (plugin.abi_version() !== 1) throw Error("Unsupported pixel extension ABI");
    const hello = JSON.parse(drawModule(plugin, JSON.stringify({protocol: 1, request: "handshake"})));
    if (hello.protocol !== 1 || hello.id !== id) throw Error("Pixel extension handshake differs");
    modules.set(id, plugin);
  }
  return (id, request) => {
    const plugin = modules.get(id);
    if (!plugin) throw Error("Pixel extension runtime unavailable");
    return drawModule(plugin, request);
  };
}
