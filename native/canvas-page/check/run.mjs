import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { openPage } from "./open.mjs";
import { DARK_LOOK, EMPTY, LOOK, agentCanvas, load } from "./samples.mjs";

const pictures = process.argv[2];
const samples = JSON.parse(await readFile(new URL("../messages.json", import.meta.url), "utf8"));
const canvas = await openPage();
const { address, close, page, read, send, told, waitFor } = canvas;

async function picture(name) {
	if (pictures) await page.screenshot({ path: `${pictures}/${name}.png` });
}

async function drag(from, to) {
	await page.mouse.move(...from);
	await page.mouse.down();
	await page.mouse.move(...to, { steps: 8 });
	await page.mouse.up();
}

const checks = {
	async "loads an empty canvas and hands back the same drawing"() {
		await waitFor("ready");
		await send({ type: "look", look: LOOK });
		await send({ type: "active", active: true });
		await send(load(1, EMPTY));
		assert.equal((await waitFor("loaded")).revision, 1);
		const saved = JSON.parse(await read());
		assert.deepEqual(saved.elements, []);
		assert.equal(saved.source, "tauri://localhost");
		assert.equal(saved.appState.viewBackgroundColor, "#ffffff");
		assert.equal(await page.locator(".HintViewer").isVisible(), true);
		await picture("empty");
	},
	async "reports drawing and includes it in the saved text"() {
		await page.keyboard.press("r");
		await drag([400, 300], [560, 400]);
		await waitFor("changed");
		await waitFor("drawn");
		const [shape] = JSON.parse(await read()).elements;
		assert.deepEqual([shape.type, shape.width, shape.height], ["rectangle", 160, 100]);
		await page.keyboard.press("Escape");
		await page.mouse.click(900, 650);
		assert.equal(await page.locator(".HintViewer").isVisible(), false);
	},
	async "undoes with the keyboard"() {
		for (let presses = 0; presses < 2; presses += 1) await page.keyboard.press("Control+z");
		assert.equal(JSON.parse(await read()).elements.length, 0);
		for (let presses = 0; presses < 2; presses += 1) await page.keyboard.press("Control+Shift+z");
		assert.equal(JSON.parse(await read()).elements.length, 1);
	},
	async "puts a dropped note under the pointer and opens it from its link"() {
		await send({ type: "dropNote", path: "Plans/Trip to Pärnu.md", x: 700, y: 500 });
		const { elements } = JSON.parse(await read());
		const card = elements.find((element) => element.customData?.glyph);
		assert.deepEqual(
			[card.width, card.height, card.link],
			[280, 112, "/Plans/Trip%20to%20P%C3%A4rnu.md"],
		);
		assert.deepEqual(card.customData.glyph, {
			kind: "glyph-note",
			path: "Plans/Trip to Pärnu.md",
			version: 1,
		});
		const label = elements.find((element) => element.containerId === card.id);
		assert.equal(label.originalText, "Trip to Pärnu\nPlans");
		await picture("note-card");
		await page.mouse.click(620, 480);
		await page.locator("a.excalidraw-hyperlinkContainer-link").click();
		assert.equal((await waitFor("openNote")).path, "Plans/Trip to Pärnu.md");
	},
	async "tells the app when text is being typed"() {
		await page.keyboard.press("Escape");
		await page.keyboard.press("t");
		await page.mouse.click(420, 640);
		assert.equal((await waitFor("typing")).typing, true);
		await page.keyboard.type("Hello");
		await page.keyboard.press("Escape");
		assert.equal((await waitFor("typing", 2)).typing, false);
		assert.match(await read(), /"Hello"/);
	},
	async "shows an agent's canvas as cards and an arrow"() {
		await send(load(2, agentCanvas()));
		await waitFor("loaded", 2);
		const { elements } = JSON.parse(await read());
		const kinds = elements.map((element) => element.type).toSorted();
		assert.deepEqual(kinds, ["arrow", "rectangle", "rectangle", "text", "text", "text"]);
		await picture("agent");
	},
	async "refuses broken files without losing the page"() {
		await send(load(3, agentCanvas([])));
		assert.equal((await waitFor("loadFailed")).reason, "agentCanvas");
		await send(load(4, "{ not a drawing"));
		const failure = await waitFor("loadFailed", 2);
		assert.deepEqual([failure.revision, failure.reason], [4, "document"]);
		await send(load(5, EMPTY, true));
		await waitFor("loaded", 3);
		assert.equal(await page.locator(".HintViewer").isVisible(), false);
	},
	async "follows the theme and the language"() {
		await send({ type: "look", look: DARK_LOOK });
		await page.locator(".excalidraw.theme--dark").waitFor();
		for (const code of ["de-DE", "es-ES", "fr-FR", "ja-JP", "ko-KR", "pl-PL", "pt-BR"]) {
			await send({ type: "language", code });
			await page.locator(".excalidraw").waitFor();
			await page.waitForFunction((lang) => document.documentElement.lang === lang, code);
		}
		await picture("dark-portuguese");
		await send({ type: "language", code: "en" });
		await page.waitForFunction(() => document.documentElement.lang === "en");
	},
	async "exports pictures through the app"() {
		await page.keyboard.press("r");
		await drag([400, 300], [560, 400]);
		await page.keyboard.press("Control+Shift+e");
		await page.locator(".ImageExportModal").waitFor();
		await page.getByRole("button", { name: /SVG/ }).click();
		const svg = await waitFor("export");
		assert.match(svg.name, /\.svg$/);
		assert.match(Buffer.from(svg.data, "base64").toString(), /^<svg/);
		await page.getByRole("button", { name: /PNG/ }).first().click();
		const png = await waitFor("export", 2);
		assert.equal(Buffer.from(png.data, "base64").subarray(1, 4).toString(), "PNG");
		await page.keyboard.press("Escape");
	},
	async "sends web links to the app and stays on its page"() {
		await page.evaluate(() => window.open("https://example.com/one"));
		await page.evaluate(() => {
			const link = document.createElement("a");
			link.href = "https://example.com/two";
			link.click();
		});
		const links = (await told("openLink")).map((message) => message.address);
		assert.deepEqual(links, ["https://example.com/one", "https://example.com/two"]);
		assert.equal(page.url(), address);
	},
	async "cannot reach the network"() {
		const reached = await page.evaluate(() =>
			fetch("https://example.com/").then(
				() => true,
				() => false,
			),
		);
		assert.equal(reached, false);
		assert.ok(canvas.refused.length > 0);
		assert.deepEqual(canvas.outside, []);
		assert.deepEqual(canvas.missing, []);
	},
	async "speaks the messages the app expects"() {
		const shape = (message) =>
			Object.fromEntries(Object.entries(message).map(([key, value]) => [key, typeof value]));
		const known = samples.fromPage.map((message) => JSON.stringify(shape(message)));
		const all = await page.evaluate(() => window.told);
		for (const message of all) {
			assert.ok(known.includes(JSON.stringify(shape(message))), JSON.stringify(message));
		}
		assert.deepEqual(await told("failed"), []);
		for (const message of samples.fromApp) await send(message);
		assert.deepEqual(await told("failed"), []);
		await send({ type: "read", id: "seven" });
		assert.equal((await told("failed")).length, 1);
	},
};

let failures = 0;
for (const [name, check] of Object.entries(checks)) {
	try {
		await check();
		console.log(`ok   ${name}`);
	} catch (error) {
		failures += 1;
		await picture(`failed-${failures}`);
		console.log(`FAIL ${name}\n${error.message}`);
	}
}
await close();
process.exitCode = failures > 0 ? 1 : 0;
