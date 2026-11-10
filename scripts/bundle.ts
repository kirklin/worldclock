import { execFileSync } from "node:child_process";
import { copyFileSync, cpSync, mkdirSync, rmSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const app = join(root, "dist", "World Clock.app");
const contents = join(app, "Contents");

function run(command: string, args: string[]): void {
  execFileSync(command, args, { cwd: root, stdio: "inherit" });
}

run("cargo", ["build", "--release"]);

rmSync(app, { recursive: true, force: true });
mkdirSync(join(contents, "MacOS"), { recursive: true });
mkdirSync(join(contents, "Resources"), { recursive: true });

copyFileSync(join(root, "target", "release", "worldclock"), join(contents, "MacOS", "worldclock"));
copyFileSync(join(root, "bundle", "Info.plist"), join(contents, "Info.plist"));
for (const language of ["en.lproj", "zh-Hans.lproj"]) {
  cpSync(join(root, "bundle", language), join(contents, "Resources", language), { recursive: true });
}

run("codesign", ["--force", "--sign", "-", app]);
console.log(app);
