export const LOOK = {
	dark: false,
	variables: {
		"bg-primary": "#ffffff",
		"bg-hover": "#0000000d",
		"bg-active": "#00000014",
		"text-primary": "#1c1c1c",
		"text-secondary": "#5c5c5c",
		"text-quaternary": "#b0b0b0",
		"scrollbar-thumb": "#00000029",
		"border-default": "#e3e3e3",
		"interactive-accent": "#2563eb",
		"interactive-accent-hover": "#1d4ed8",
		"shadow-overlay": "0 8px 24px rgb(0 0 0 / 0.12)",
		"radius-md": "8px",
		rem: "16px",
		"font-sans": "Geist, sans-serif",
	},
};

export const DARK_LOOK = {
	dark: true,
	variables: { ...LOOK.variables, "bg-primary": "#1b1b1d", "text-primary": "#ededed" },
};

const node = (id, notePath, x) => ({ id, label: id, notePath, x, y: 0 });

export const agentCanvas = (nodes = [node("A", "Plans/Trip.md", 0), node("B", null, 420)]) =>
	JSON.stringify({
		glyphCanvas: { version: 1, nodes, edges: [{ from: "A", to: "B", label: "leads to" }] },
	});

const scene = (elements) =>
	JSON.stringify({
		type: "excalidraw",
		version: 2,
		source: "glyph",
		elements,
		appState: { gridSize: null, viewBackgroundColor: "#ffffff" },
		files: {},
	});

export const EMPTY = scene([]);

export const load = (revision, text, hintSeen = false) => ({
	type: "load",
	revision,
	text,
	name: "Plans/Sketch.excalidraw",
	hintSeen,
});
