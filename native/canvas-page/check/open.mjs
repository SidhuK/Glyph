import { createRequire } from "node:module";
import { servePage } from "./serve.mjs";

const { chromium } = createRequire(import.meta.url)("playwright");
const PATIENCE = 10_000;

function webKitWithFakeHost() {
	delete window.showSaveFilePicker;
	delete window.showOpenFilePicker;
	window.told = [];
	const postMessage = (message) => window.told.push(JSON.parse(message));
	window.webkit = { messageHandlers: { glyph: { postMessage } } };
}

export async function openPage() {
	const { address, missing, server } = await servePage();
	const browser = await chromium.launch();
	const page = await browser.newPage({ viewport: { width: 1100, height: 760 } });
	const outside = [];
	const refused = [];
	const note = (request) => {
		if (/^https?:/.test(request.url()) && !request.url().startsWith(address)) {
			outside.push(request.url());
		}
	};
	page.on("requestfinished", note);
	page.on("requestfailed", (request) => {
		if (request.failure()?.errorText !== "csp") note(request);
	});
	page.on("console", (message) => {
		if (message.text().includes("Content Security Policy")) refused.push(message.text());
	});
	await page.addInitScript(webKitWithFakeHost);
	await page.goto(address);
	const told = (type) =>
		page.evaluate((wanted) => window.told.filter((message) => message.type === wanted), type);
	const waitFor = async (type, count = 1) => {
		await page.waitForFunction(
			([wanted, least]) => window.told.filter((message) => message.type === wanted).length >= least,
			[type, count],
			{ timeout: PATIENCE },
		);
		return (await told(type)).at(-1);
	};
	const send = (message) => page.evaluate((value) => window.glyph.receive(value), message);
	let reads = 0;
	const read = async () => {
		reads += 1;
		await send({ type: "read", id: reads });
		return (await waitFor("text", reads)).text;
	};
	const close = async () => {
		await browser.close();
		server.close();
	};
	return { address, close, missing, outside, page, read, refused, send, told, waitFor };
}
