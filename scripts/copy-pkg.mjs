import { readdirSync, mkdirSync, mkdtempSync, rmSync } from "fs";
import { tmpdir } from "os";
import { join } from "path";
import { execFileSync } from "child_process";
import { readFileSync } from "fs";

const bundleDir = "src-tauri/target/aarch64-apple-darwin/release/bundle/macos";
const outDir = "dist";

mkdirSync(outDir, { recursive: true });

const app = readdirSync(bundleDir).find((f) => f.endsWith(".app"));
if (!app) {
  console.error("No .app found in", bundleDir);
  process.exit(1);
}

const { version } = JSON.parse(readFileSync("package.json", "utf8"));
const pkgName = `omp-launcher_${version}_aarch64.pkg`;
const dest = join(outDir, pkgName);

// Non-relocatable: otherwise Installer updates whichever copy with the same
// CFBundleIdentifier it finds (e.g. the build output) instead of /Applications.
const tmp = mkdtempSync(join(tmpdir(), "omp-pkg-"));
try {
  const root = join(tmp, "root");
  const plist = join(tmp, "components.plist");
  mkdirSync(root);
  execFileSync("ditto", [join(bundleDir, app), join(root, app)]);
  execFileSync("pkgbuild", ["--analyze", "--root", root, plist], { stdio: "inherit" });
  execFileSync("plutil", ["-replace", "0.BundleIsRelocatable", "-bool", "false", plist]);
  execFileSync("pkgbuild", [
    "--root", root,
    "--component-plist", plist,
    "--identifier", "mp.open.launcher",
    "--version", version,
    "--install-location", "/Applications",
    "--scripts", "scripts/pkg-scripts",
    dest,
  ], { stdio: "inherit" });
} finally {
  rmSync(tmp, { recursive: true, force: true });
}

console.log("→", dest);
