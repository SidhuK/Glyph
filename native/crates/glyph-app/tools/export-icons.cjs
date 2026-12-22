const fs = require("node:fs");
const path = require("node:path");
const { pathToFileURL } = require("node:url");
const esbuild = require(process.env.ESBUILD_PATH);

const [repo, assetsDir] = process.argv.slice(2);
const iconPackage = path.join(repo, "node_modules/@hugeicons/core-free-icons/dist/esm/index.js");

function sourceFiles(directory) {
	return fs.readdirSync(directory, { withFileTypes: true }).flatMap((entry) => {
		const target = path.join(directory, entry.name);
		if (entry.isDirectory()) return sourceFiles(target);
		return /\.tsx?$/.test(entry.name) ? [target] : [];
	});
}

function importedIconNames() {
	const names = new Set();
	const pattern = /import\s*\{([^}]*)\}\s*from\s*"@hugeicons\/core-free-icons"/g;
	for (const file of sourceFiles(path.join(repo, "src"))) {
		for (const match of fs.readFileSync(file, "utf8").matchAll(pattern)) {
			for (const specifier of match[1].split(",")) {
				const name = specifier.trim().split(/\s+as\s+/)[0];
				if (name) names.add(name);
			}
		}
	}
	return [...names].sort();
}

const kebab = (name) => name.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`);

function renderElement([tag, attributes]) {
	const pairs = Object.entries(attributes)
		.filter(([name]) => !["key", "stroke", "strokeWidth"].includes(name))
		.map(([name, value]) => `${kebab(name)}="${value}"`);
	return `<${tag} ${pairs.join(" ")}/>`;
}

function renderIcon(icons, name) {
	const elements = icons[name];
	if (!elements) throw new Error(`Unknown icon ${name}`);
	const ordered = [...elements].sort(([, a], [, b]) =>
		b.opacity !== undefined ? 1 : a.opacity !== undefined ? -1 : 0,
	);
	return `<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5">${ordered.map(renderElement).join("")}</svg>\n`;
}

function loadModule(contents) {
	const bundle = esbuild.buildSync({
		stdin: { contents, resolveDir: repo, loader: "ts" },
		bundle: true,
		write: false,
		format: "cjs",
		platform: "node",
	});
	const module = { exports: {} };
	new Function("module", "exports", "require", bundle.outputFiles[0].text)(module, module.exports, require);
	return module.exports;
}

async function exportCatalog() {
	const source = fs.readFileSync(path.join(repo, "src/lib/tagIcons.ts"), "utf8");
	const aliases = source.match(/PREDEFINED_TAG_ICON_ALIASES = (\{[\s\S]*?\n\})/)[1];
	const catalog = loadModule(`
		import { DATABASE_COLUMN_ICON_OPTIONS, ICON_CATEGORIES } from "./src/lib/database/columnIcons";
		import { loadAppearanceEmojiGroups } from "./src/lib/appearanceEmoji";
		export { DATABASE_COLUMN_ICON_OPTIONS as icons, ICON_CATEGORIES as categories, loadAppearanceEmojiGroups };
	`);
	const data = {
		categories: catalog.categories,
		icons: catalog.icons.map(({ id, label, iconKey, category }) => ({ id, label, icon: iconKey, category })),
		tagAliases: new Function(`return ${aliases}`)(),
		emojiGroups: await catalog.loadAppearanceEmojiGroups(),
	};
	fs.writeFileSync(path.join(assetsDir, "icon-catalog.json"), `${JSON.stringify(data)}\n`);
	return new Set(data.icons.map((option) => option.icon));
}

async function main() {
	const icons = await import(pathToFileURL(iconPackage).href);
	const names = new Set(importedIconNames());
	for (const name of await exportCatalog()) names.add(name);
	const directory = path.join(assetsDir, "icons");
	fs.mkdirSync(directory, { recursive: true });
	for (const name of names) fs.writeFileSync(path.join(directory, `${name}.svg`), renderIcon(icons, name));
	console.log(names.size, "icons");
}

main();
