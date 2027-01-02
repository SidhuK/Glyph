import { spawn } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { parseArgs } from "node:util";
import { prepareHome } from "./sampleSpace.mjs";
import { SCREENS, THEMES } from "./screens.mjs";
import { launchApp, waitForDriver, waitUntil } from "./webdriver.mjs";

const APP_URL = "http://localhost:1420";
const HOME = path.join(tmpdir(), "glyph-visual-changes");

const { values: options } = parseArgs({
	options: {
		binary: { type: "string" },
		project: { type: "string" },
		out: { type: "string" },
	},
});

function start(command, args, settings) {
	const child = spawn(command, args, { stdio: "inherit", detached: true, ...settings });
	const exited = new Promise((resolve) => child.once("exit", resolve));
	return async () => {
		if (child.exitCode === null) process.kill(-child.pid, "SIGTERM");
		await exited;
	};
}

async function captureTheme(theme) {
	const stopDriver = start("WebKitWebDriver", ["--port=4444"], {
		env: {
			...process.env,
			...prepareHome(HOME, theme),
			TAURI_WEBVIEW_AUTOMATION: "true",
			WEBKIT_DISABLE_COMPOSITING_MODE: "1",
		},
	});
	try {
		await waitForDriver();
		const app = await launchApp(path.resolve(options.binary));
		for (const screen of SCREENS) {
			const file = path.join(options.out, `${screen.name}-${theme}.png`);
			try {
				await screen.open(app);
				await app.waitForText(screen.ready.selector, screen.ready.text);
				writeFileSync(file, await app.stableScreenshot(screen.hide));
			} catch (error) {
				writeFileSync(file.replace(/\.png$/, "-failed.png"), await app.screenshot());
				console.error(`Page text when ${screen.name} failed:\n${await app.pageText()}`);
				throw new Error(`Could not capture ${screen.name} in ${theme}`, { cause: error });
			}
			console.log(`Captured ${file}`);
		}
		await app.quit();
	} finally {
		await stopDriver();
	}
}

mkdirSync(options.out, { recursive: true });
const stopPreview = start("vp", ["preview", "--port", "1420", "--strictPort"], {
	cwd: options.project,
});
try {
	await waitUntil("the built frontend", () =>
		fetch(APP_URL).then(
			(response) => response.ok,
			() => false,
		),
	);
	for (const theme of THEMES) await captureTheme(theme);
} finally {
	await stopPreview();
}
