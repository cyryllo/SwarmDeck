// Buduje program swarmdeck-czat (czat z Ollamą / LiteLLM w terminalu panelu) i kopiuje go do
// src-tauri/binaries/swarmdeck-czat-<triple>[.exe] - stamtąd Tauri dołącza go do paczek (bundle.externalBin)
// i kładzie obok głównego programu (także w target/debug przy `tauri dev`).
// Wołany przez Tauri przed budowaniem (build.beforeBuildCommand / beforeDevCommand).
// Użycie: node scripts/czat-sidecar.mjs [--release]
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const korzen = join(dirname(fileURLToPath(import.meta.url)), "..", "src-tauri");
const release = process.argv.includes("--release");
const triple = /host: (\S+)/.exec(execFileSync("rustc", ["-vV"]).toString())[1];
const exe = process.platform === "win32" ? ".exe" : "";

execFileSync("cargo", ["build", "-p", "swarmdeck-czat", ...(release ? ["--release"] : [])], { cwd: korzen, stdio: "inherit" });
mkdirSync(join(korzen, "binaries"), { recursive: true });
copyFileSync(
  join(korzen, "target", release ? "release" : "debug", `swarmdeck-czat${exe}`),
  join(korzen, "binaries", `swarmdeck-czat-${triple}${exe}`),
);
console.log(`swarmdeck-czat -> binaries/swarmdeck-czat-${triple}${exe}`);
