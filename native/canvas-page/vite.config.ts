import { cp, readFile, readdir, rm, writeFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { gzipSync } from "node:zlib";
import react from "@vitejs/plugin-react";
import { type Plugin, defineConfig } from "vite-plus";

const KEPT_LOCALES = [
	"percentages",
	"de-DE",
	"en",
	"es-ES",
	"fr-FR",
	"ja-JP",
	"ko-KR",
	"pl-PL",
	"pt-BR",
];
const FONT_FAMILIES = [
	"Assistant",
	"Cascadia",
	"ComicShanns",
	"Excalifont",
	"Liberation",
	"Lilita",
	"Nunito",
	"Virgil",
];
const POLICY = [
	"default-src 'none'",
	"script-src 'self' 'wasm-unsafe-eval'",
	"style-src 'self' 'unsafe-inline'",
	"img-src 'self' data: blob:",
	"font-src 'self' data:",
	"connect-src 'self' data: blob:",
	"worker-src 'self' blob:",
	"base-uri 'none'",
	"form-action 'none'",
].join("; ");

const output = fileURLToPath(new URL("../crates/glyph-app/assets/canvas", import.meta.url));
const excalidraw = fileURLToPath(
	new URL("../../node_modules/@excalidraw/excalidraw/dist/prod", import.meta.url),
);

async function compressAssets() {
	const folder = `${output}/assets`;
	for (const name of await readdir(folder)) {
		if (!/\.(js|css)$/.test(name)) continue;
		const file = `${folder}/${name}`;
		await writeFile(`${file}.gz`, gzipSync(await readFile(file), { level: 9 }));
		await rm(file);
	}
}

async function copyFonts() {
	for (const family of FONT_FAMILIES) {
		const from = `${excalidraw}/fonts/${family}`;
		await cp(from, `${output}/fonts/${family}`, { recursive: true });
	}
}

function offlinePage(): Plugin {
	return {
		name: "glyph-offline-canvas-page",
		apply: "build",
		transformIndexHtml: () => [
			{
				tag: "meta",
				attrs: { "http-equiv": "Content-Security-Policy", content: POLICY },
				injectTo: "head-prepend",
			},
		],
		generateBundle(_, bundle) {
			for (const [file, chunk] of Object.entries(bundle)) {
				if (chunk.type !== "chunk") continue;
				const source = chunk.facadeModuleId ?? "";
				const locale = /excalidraw\/dist\/prod\/locales\/([^/]+)-[A-Z0-9]{8}\.js$/.exec(source);
				if (locale && !KEPT_LOCALES.includes(locale[1])) delete bundle[file];
			}
		},
		async closeBundle() {
			await Promise.all([compressAssets(), copyFonts()]);
		},
	};
}

export default defineConfig({
	root: fileURLToPath(new URL(".", import.meta.url)),
	base: "./",
	plugins: [react(), offlinePage()],
	build: {
		outDir: output,
		emptyOutDir: true,
		target: "safari16.4",
		assetsInlineLimit: 0,
		license: { fileName: "licenses.md" },
		modulePreload: { polyfill: false },
		chunkSizeWarningLimit: 4000,
	},
});
