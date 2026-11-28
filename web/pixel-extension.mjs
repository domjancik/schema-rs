// Only host configuration may supply modules. Project bundles contain graph declarations.
const MAX_MESSAGE_BYTES = 64 * 1024;
const MAX_MODULE_BYTES = 4 * 1024 * 1024;
const encoder = new TextEncoder();
const decoder = new TextDecoder("utf-8", {fatal: true});

async function moduleBytes(response) {
  if (!response.ok || !response.body) throw Error("Pixel extension module could not be read");
  const data = new Uint8Array(MAX_MODULE_BYTES);
  const reader = response.body.getReader();
  let length = 0;
  while (true) {
    const {done, value} = await reader.read();
    if (done) return data.subarray(0, length);
    if (length + value.length > data.length) {
      await reader.cancel();
      throw Error("Pixel extension module exceeds its size limit");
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
    const response = await fetch(normalized, {redirect: "error"});
    const bytes = await moduleBytes(response);
    const digest = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));
    const hex = Array.from(digest, byte => byte.toString(16).padStart(2, "0")).join("");
    if (hex !== sha256.toLowerCase()) throw Error("Pixel extension module hash differs");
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
