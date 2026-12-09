import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";

const site = resolve(process.argv[2] ?? ".");
const read = (name) => readFileSync(resolve(site, name));
const files = JSON.parse(readFileSync(new URL("./landing-files.json", import.meta.url)));
const failures = [];

if (JSON.parse(read("vercel.json")).buildCommand !== "node verify-landing.mjs") {
  failures.push("vercel.json must run node verify-landing.mjs");
}
for (const [name, expected] of Object.entries(files)) {
  try {
    const hash = createHash("sha256").update(read(name)).digest("hex");
    if (hash !== expected) failures.push(name + " (checksum differs)");
  } catch (error) {
    failures.push(name + " (" + error.code + ")");
  }
}
if (failures.length) {
  console.error("Public landing check failed. Restore the approved landing bundle before publishing.");
  console.error(failures.join("\n"));
  process.exitCode = 1;
} else {
  console.log("Verified " + Object.keys(files).length + " public landing and manual files.");
}
