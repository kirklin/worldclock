import { execFileSync } from "node:child_process";
import { copyFileSync, cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const dist = join(root, "dist");
const app = join(dist, "build.noindex", "World Clock.app");
const contents = join(app, "Contents");
const resources = join(contents, "Resources");
const identity = process.env.CODESIGN_IDENTITY;
const notaryProfile = process.env.NOTARY_PROFILE;

function run(command: string, args: string[]): void {
  execFileSync(command, args, { cwd: root, stdio: "inherit" });
}

function metadata(): { version: string; target: string } {
  const args = ["metadata", "--no-deps", "--format-version", "1"];
  const { packages, target_directory } = JSON.parse(
    execFileSync("cargo", args, { cwd: root, encoding: "utf8" }),
  );
  return { version: packages[0].version, target: target_directory };
}

function archive(path: string): void {
  rmSync(path, { force: true });
  run("ditto", ["-c", "-k", "--keepParent", app, path]);
}

if (notaryProfile && !identity) {
  throw new Error("NOTARY_PROFILE needs CODESIGN_IDENTITY");
}

const { version, target } = metadata();
run("cargo", ["build", "--release", "--locked"]);

rmSync(app, { recursive: true, force: true });
mkdirSync(join(contents, "MacOS"), { recursive: true });
mkdirSync(resources, { recursive: true });

copyFileSync(join(target, "release", "worldclock"), join(contents, "MacOS", "worldclock"));
const plist = readFileSync(join(root, "bundle", "Info.plist"), "utf8");
writeFileSync(join(contents, "Info.plist"), plist.replaceAll("VERSION", version));
for (const language of ["en.lproj", "zh-Hans.lproj"]) {
  cpSync(join(root, "bundle", language), join(resources, language), { recursive: true });
}
run("xcrun", [
  "actool",
  join(root, "bundle", "AppIcon.icon"),
  "--compile",
  resources,
  "--app-icon",
  "AppIcon",
  "--platform",
  "macosx",
  "--minimum-deployment-target",
  "13.0",
  "--output-partial-info-plist",
  join(target, "icon.plist"),
  "--output-format",
  "human-readable-text",
]);

const signing = identity
  ? ["--options", "runtime", "--timestamp", "--sign", identity]
  : ["--sign", "-"];
run("codesign", ["--force", ...signing, app]);
run("codesign", ["--verify", "--strict", app]);

const zip = join(dist, `World-Clock-${version}.zip`);
archive(zip);
if (notaryProfile) {
  run("xcrun", ["notarytool", "submit", zip, "--keychain-profile", notaryProfile, "--wait"]);
  run("xcrun", ["stapler", "staple", app]);
  archive(zip);
}
console.log(app);
console.log(zip);
