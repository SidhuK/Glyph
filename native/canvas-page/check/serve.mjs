import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { extname, normalize } from "node:path";
import { fileURLToPath } from "node:url";
import { gunzipSync } from "node:zlib";

const built = fileURLToPath(new URL("../../crates/glyph-app/assets/canvas", import.meta.url));
const fonts = fileURLToPath(new URL("../../crates/glyph-app/assets/fonts", import.meta.url));
const TYPES = {
	".ttf": "font/ttf",
	".html": "text/html; charset=utf-8",
	".js": "text/javascript",
	".css": "text/css",
	".woff2": "font/woff2",
};

async function pageFile(path) {
	if (/\.(js|css)$/.test(path)) return gunzipSync(await readFile(`${built}${path}.gz`));
	if (path.startsWith("/fonts/Geist/")) return readFile(path.replace("/fonts/Geist", fonts));
	return readFile(`${built}${path}`);
}

export async function servePage() {
	const missing = [];
	const server = createServer(async (request, response) => {
		const path = normalize(new URL(request.url, "http://page").pathname);
		try {
			const body = await pageFile(path === "/" ? "/index.html" : path);
			response.setHeader("content-type", TYPES[extname(path)] ?? TYPES[".html"]);
			response.end(body);
		} catch {
			missing.push(path);
			response.statusCode = 404;
			response.end();
		}
	});
	await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
	return { address: `http://127.0.0.1:${server.address().port}/`, missing, server };
}
