const fs = require("node:fs");
const path = require("node:path");
const { pathToFileURL } = require("node:url");
const { chromium } = require("playwright");

const [repo, outputDir, fixtureDir] = process.argv.slice(2);
const output = path.join(outputDir, "builtin.json");
const esbuild = require(process.env.ESBUILD_PATH);
const tokensCss = path.join(repo, "src/design-tokens.css");
const sources = [
	"src/styles/themes/primitives.css",
	"src/styles/themes/semantic-base.css",
	"src/styles/themes/light-themes.css",
	"src/styles/themes/dark-themes.css",
	"src/styles/app/04a-menu.css",
	"src/styles/app/03-app-shell.css",
];

const customThemes = [
	{
		version: 2,
		name: "Fixture One",
		light: {
			background: "#FFF9EF", surface: "#F4EBDD", sidebar: "#EADFCB", elevated: "#E4D7C0", canvas: "#F8F0E2",
			foreground: "#2B2118", border: "#CDBB9C", accent: "#A8431E", accentHover: "#8A3516", link: "#1C5F8C",
			selection: "#E0A030", success: "#2F7D32", warning: "#B26A00", info: "#0B6E99", danger: "#B3261E",
			palette: {
				red: "#B3261E", orange: "#C4580A", yellow: "#9A7400", green: "#2F7D32",
				cyan: "#00796B", blue: "#0B5CAD", purple: "#6A3FB5", gray: "#6F675C",
			},
		},
		dark: {
			background: "#101820", surface: "#0B1218", sidebar: "#081016", elevated: "#1B2733", canvas: "#0D151C",
			foreground: "#E6EDF3", border: "#2A3947", accent: "#58D6C2", accentHover: "#86E6D7", link: "#7CC4FF",
			selection: "#3D7EA6", success: "#7EE787", warning: "#E3B341", info: "#79C0FF", danger: "#FF7B72",
			palette: {
				red: "#FF7B72", orange: "#FFA657", yellow: "#E3B341", green: "#7EE787",
				cyan: "#56D4DD", blue: "#79C0FF", purple: "#D2A8FF", gray: "#8B949E",
			},
		},
	},
];

function readOptions(source, name) {
	const body = source.match(new RegExp(`${name} = (\\[[\\s\\S]*?\\n\\]) as const`))[1];
	return new Function(`return ${body}`)();
}

function tokenNames() {
	const names = new Set();
	for (const file of sources) {
		const css = fs.readFileSync(path.join(repo, file), "utf8");
		for (const match of css.matchAll(/(--[a-z0-9-]+)\s*:/g)) names.add(match[1]);
	}
	return [...names].sort();
}

function customThemeBundle() {
	return esbuild.buildSync({
		entryPoints: [path.join(repo, "src/lib/customThemeCss.ts")],
		bundle: true,
		write: false,
		format: "iife",
		globalName: "customThemeCss",
	}).outputFiles[0].text;
}

async function resolveTheme(page, mode, id, names, scope = "root") {
	return page.evaluate(
		({ mode, id, names, scope }) => {
			const root = document.documentElement;
			root.className = mode;
			root.dataset.lightTheme = mode === "light" ? id : "glyph-default";
			root.dataset.darkTheme = mode === "dark" ? id : "glyph-default-dark";
			root.dataset.translucentAppFrame = "false";
			const host = scope === "sidebar" ? document.querySelector(".sidebarContentRoot") : root;
			const probe = host.querySelector(".probe");
			const colors = {};
			const percentages = {};
			for (const name of names) {
				const raw = getComputedStyle(host).getPropertyValue(name).trim();
				if (/^\d+(\.\d+)?%$/.test(raw)) percentages[name.slice(2)] = Number.parseFloat(raw) / 100;
				if (!raw || !CSS.supports("color", raw)) continue;
				probe.style.backgroundColor = `color-mix(in srgb, var(${name}) 100%, var(${name}))`;
				const value = getComputedStyle(probe).backgroundColor;
				const match = value.match(/^color\(srgb ([^)]+)\)$/);
				if (!match) throw new Error(`${id} ${name}: unexpected colour ${value}`);
				const [r, g, b, a = 1] = match[1].split(/[ /]+/).map(Number);
				const round = (channel) => Math.round(channel * 1e6) / 1e6;
				colors[name.slice(2)] = [r, g, b, a].map(round);
			}
			return { colors, percentages };
		},
		{ mode, id, names, scope },
	);
}

async function sidebarColors(page, mode, id, names, colors) {
	const sidebar = await resolveTheme(page, mode, id, names, "sidebar");
	const isOwn = names.some((name) => String(sidebar.colors[name.slice(2)]) !== String(colors[name.slice(2)]));
	return isOwn ? { sidebar: sidebar.colors } : {};
}

async function main() {
	const options = fs.readFileSync(path.join(repo, "src/lib/uiThemes.ts"), "utf8");
	const names = tokenNames();
	const browser = await chromium.launch();
	const page = await browser.newPage();
	const html = path.join(path.resolve(outputDir), ".theme-probe.html");
	const links = [tokensCss, path.join(repo, "src/styles/app/04a-menu.css"), path.join(repo, "src/styles/app/03-app-shell.css")]
		.map((file) => `<link rel="stylesheet" href="${pathToFileURL(file).href}">`)
		.join("");
	fs.writeFileSync(html, `<!doctype html><html><head>${links}</head><body><div class="probe"></div><div class="sidebarContentRoot"><div class="probe"></div></div></body></html>`);
	await page.goto(pathToFileURL(html).href, { waitUntil: "load" });
	const bases = {};
	for (const mode of ["light", "dark"]) bases[mode] = await resolveTheme(page, mode, "custom:none", names);
	const themes = [];
	for (const [mode, constant] of [
		["light", "LIGHT_THEME_OPTIONS"],
		["dark", "DARK_THEME_OPTIONS"],
	]) {
		for (const option of readOptions(options, constant)) {
			const resolved = await resolveTheme(page, mode, option.id, names);
			const sidebar = await sidebarColors(page, mode, option.id, names, resolved.colors);
			themes.push({ id: option.id, label: option.label, mode, ...resolved, ...sidebar });
		}
	}
	await page.addScriptTag({ content: customThemeBundle() });
	const fixtures = [];
	for (const theme of customThemes) {
		await page.evaluate((value) => customThemeCss.applyCustomThemes([value]), theme);
		const id = `custom:${theme.name.toLowerCase().replaceAll(" ", "-")}`;
		fixtures.push({
			theme,
			light: await resolveTheme(page, "light", id, names),
			dark: await resolveTheme(page, "dark", id, names),
		});
	}
	await browser.close();
	fs.unlinkSync(html);
	fs.mkdirSync(fixtureDir, { recursive: true });
	fs.writeFileSync(path.join(fixtureDir, "custom-themes.json"), `${JSON.stringify(fixtures, null, "\t")}\n`);
	const lines = themes.map((theme) => `\t\t${JSON.stringify(theme)}`).join(",\n");
	const baseLines = ["light", "dark"].map((mode) => `\t\t"${mode}": ${JSON.stringify(bases[mode])}`).join(",\n");
	fs.writeFileSync(output, `{\n\t"bases": {\n${baseLines}\n\t},\n\t"themes": [\n${lines}\n\t]\n}\n`);
	console.log(themes.length, "themes,", Object.keys(themes[0].colors).length, "colours");
}

main();
