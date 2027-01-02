import { execFileSync } from "node:child_process";
import { appendFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { SCREENS, THEMES } from "./screens.mjs";

const [beforeDir, afterDir, outDir] = process.argv.slice(2);
const names = SCREENS.flatMap((screen) => THEMES.map((theme) => `${screen.name}-${theme}`));
const changed = names.filter((name) => {
	const [before, after] = [beforeDir, afterDir].map((dir) =>
		readFileSync(path.join(dir, `${name}.png`)),
	);
	return !before.equals(after);
});

mkdirSync(outDir, { recursive: true });
for (const name of changed) {
	for (const [side, dir] of [
		["before", beforeDir],
		["after", afterDir],
	]) {
		execFileSync("cwebp", [
			"-quiet",
			"-q",
			"90",
			path.join(dir, `${name}.png`),
			"-o",
			path.join(outDir, `${name}-${side}.webp`),
		]);
	}
}
writeFileSync(path.join(outDir, "result.json"), JSON.stringify({ total: names.length, changed }));

const summary = changed.length
	? `${changed.length} of ${names.length} screens changed: ${changed.join(", ")}`
	: `None of the ${names.length} screens changed.`;
console.log(summary);
appendFileSync(process.env.GITHUB_STEP_SUMMARY, `${summary}\n`);
