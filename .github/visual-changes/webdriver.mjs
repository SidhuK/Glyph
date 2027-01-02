import { setTimeout as sleep } from "node:timers/promises";

const DRIVER_URL = "http://127.0.0.1:4444";
const ELEMENT_KEY = "element-6066-11e4-a52e-4f735466cecf";
const POLL_INTERVAL_MS = 250;
const READY_TIMEOUT_MS = 30_000;
const STABLE_TIMEOUT_MS = 20_000;
const STABLE_CAPTURES = 4;
const WINDOW = { width: 1440, height: 900 };
const HIDE_SCROLLBARS = "* { scrollbar-width: none !important; }";

async function request(method, path, body) {
	const response = await fetch(`${DRIVER_URL}${path}`, {
		method,
		body: body === undefined ? undefined : JSON.stringify(body),
	});
	const { value } = await response.json();
	if (!response.ok) throw new Error(`${method} ${path}: ${value.error}: ${value.message}`);
	return value;
}

export async function waitUntil(description, check, timeoutMs = READY_TIMEOUT_MS) {
	const deadline = Date.now() + timeoutMs;
	while (Date.now() < deadline) {
		const result = await check();
		if (result) return result;
		await sleep(POLL_INTERVAL_MS);
	}
	throw new Error(`Timed out after ${timeoutMs / 1000}s waiting for ${description}`);
}

export async function waitForDriver() {
	await waitUntil("WebKitWebDriver", () =>
		request("GET", "/status").then(
			() => true,
			() => false,
		),
	);
}

export async function launchApp(binary) {
	const { sessionId } = await request("POST", "/session", {
		capabilities: { alwaysMatch: { "webkitgtk:browserOptions": { binary, args: [] } } },
	});
	const session = `/session/${sessionId}`;
	const execute = (script, args = []) =>
		request("POST", `${session}/execute/sync`, { script, args });
	const screenshot = async () =>
		Buffer.from(await request("GET", `${session}/screenshot`), "base64");

	await request("POST", `${session}/window/rect`, { x: 0, y: 0, ...WINDOW });
	await waitUntil(`a ${WINDOW.width}px wide window`, async () => {
		const width = await execute("return window.innerWidth");
		return width === WINDOW.width;
	});

	return {
		screenshot,
		pageText: () => execute("return document.body.innerText"),
		async click(selector) {
			const element = await waitUntil(selector, () =>
				request("POST", `${session}/element`, { using: "css selector", value: selector }).catch(
					() => null,
				),
			);
			await request("POST", `${session}/element/${element[ELEMENT_KEY]}/click`, {});
		},
		async runCommand(commandId) {
			await execute(
				`window.__TAURI_INTERNALS__.invoke("plugin:event|emit", {
					event: "menu:app_command",
					payload: { command_id: arguments[0] },
				});`,
				[commandId],
			);
		},
		async waitForText(selector, text = "") {
			await waitUntil(`"${text}" in ${selector}`, () =>
				execute(
					`return [...document.querySelectorAll(arguments[0])].some((element) =>
						element.textContent.includes(arguments[1]),
					);`,
					[selector, text],
				),
			);
		},
		async stableScreenshot(hiddenSelector) {
			const hideBackdrop = hiddenSelector ? `${hiddenSelector} { visibility: hidden; }` : "";
			await execute(
				`const style = document.createElement("style");
				style.textContent = arguments[0];
				document.head.append(style);`,
				[`${HIDE_SCROLLBARS} ${hideBackdrop}`],
			);
			let previous = await screenshot();
			let matches = 1;
			await waitUntil(
				"the screen to stop changing",
				async () => {
					const next = await screenshot();
					matches = next.equals(previous) ? matches + 1 : 1;
					previous = next;
					return matches >= STABLE_CAPTURES;
				},
				STABLE_TIMEOUT_MS,
			);
			return previous;
		},
		quit: () => request("DELETE", session),
	};
}
