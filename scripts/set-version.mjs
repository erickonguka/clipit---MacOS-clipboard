import { readFile, writeFile } from "node:fs/promises";

const version = process.argv[2];
if (!version || !/^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/.test(version)) {
  throw new Error("Provide a stable semantic version, for example: npm run version:set -- 0.2.0");
}

async function readJson(path) {
  return JSON.parse(await readFile(path, "utf8"));
}

const packageJson = await readJson("package.json");
const packageLock = await readJson("package-lock.json");
const tauriConfig = await readJson("src-tauri/tauri.conf.json");
let cargoToml = await readFile("src-tauri/Cargo.toml", "utf8");
let cargoLock = await readFile("src-tauri/Cargo.lock", "utf8");

packageJson.version = version;
packageLock.version = version;
packageLock.packages[""].version = version;
tauriConfig.version = version;

const cargoVersion = /^(\[package\][\s\S]*?\nversion = ")[^"]+(")/m;
const lockVersion = /(\[\[package\]\]\nname = "clipit"\nversion = ")[^"]+(")/;
if (!cargoVersion.test(cargoToml) || !lockVersion.test(cargoLock)) {
  throw new Error("Could not locate Clipit's package version in Cargo manifests.");
}
cargoToml = cargoToml.replace(cargoVersion, `$1${version}$2`);
cargoLock = cargoLock.replace(lockVersion, `$1${version}$2`);

await Promise.all([
  writeFile("package.json", `${JSON.stringify(packageJson, null, 2)}\n`),
  writeFile("package-lock.json", `${JSON.stringify(packageLock, null, 2)}\n`),
  writeFile("src-tauri/tauri.conf.json", `${JSON.stringify(tauriConfig, null, 2)}\n`),
  writeFile("src-tauri/Cargo.toml", cargoToml),
  writeFile("src-tauri/Cargo.lock", cargoLock),
]);

console.log(`Clipit version set to ${version}.`);
