import {
	cpSync,
	mkdirSync,
	readFileSync,
	readdirSync,
	rmSync,
	utimesSync,
	writeFileSync,
} from "node:fs";
import path from "node:path";

const DAY_MS = 86_400_000;
const TEMPLATE = path.join(import.meta.dirname, "space");
const OPEN_NOTE = "Projects/Product launch.md";
const PANE_ID = "editor-pane-primary";

function localDay(offset) {
	const date = new Date();
	date.setDate(date.getDate() + offset);
	const month = String(date.getMonth() + 1).padStart(2, "0");
	return `${date.getFullYear()}-${month}-${String(date.getDate()).padStart(2, "0")}`;
}

function writeNotes(space) {
	cpSync(TEMPLATE, space, { recursive: true });
	const notes = readdirSync(space, { recursive: true })
		.filter((file) => file.endsWith(".md"))
		.sort();
	for (const [index, note] of notes.entries()) {
		const file = path.join(space, note);
		const text = readFileSync(file, "utf8").replace(/\{\{today([+-]\d+)?\}\}/g, (_, offset) =>
			localDay(Number(offset ?? 0)),
		);
		writeFileSync(file, text);
		const edited = new Date(Date.now() - (index + 2) * DAY_MS);
		utimesSync(file, edited, edited);
	}
}

function writeCollection(space) {
	const createdAt = "2026-01-05T09:00:00+00:00";
	const column = (id, label) => ({ id, type: id, label, visible: true });
	const status = {
		id: "property:status",
		type: "property",
		label: "Status",
		visible: true,
		property_key: "status",
		property_kind: "status",
	};
	const glyphDir = path.join(space, ".glyph");
	mkdirSync(path.join(glyphDir, "Glyph"), { recursive: true });
	writeFileSync(path.join(glyphDir, "Glyph", "onboarding-note-v2.json"), "");
	writeFileSync(
		path.join(glyphDir, "databases.json"),
		JSON.stringify({
			version: 1,
			databases: [
				{
					id: "projects",
					name: "Projects",
					source: { kind: "folder", value: "Projects", recursive: true },
					new_note: { folder: "Projects" },
					views: [
						{
							id: "projects-board",
							name: "Board",
							layout: "board",
							columns: [column("title", "Title"), status, column("tags", "Tags")],
							grouping: { column_id: status.id, ascending: true },
							created_at: createdAt,
							updated_at: createdAt,
						},
					],
					created_at: createdAt,
					updated_at: createdAt,
				},
			],
		}),
	);
}

function writeSettings(dataDir, space, theme) {
	const appDir = path.join(dataDir, "com.karatsidhu.glyph");
	mkdirSync(appDir, { recursive: true });
	writeFileSync(
		path.join(appDir, "settings.json"),
		JSON.stringify({
			"space.currentPath": space,
			"space.recent": [space],
			"ui.theme": theme,
			"ui.communityInvite": false,
			"workspace.sessionBySpace": {
				[space]: {
					version: 1,
					savedAt: 0,
					tabs: [{ kind: "file", target: OPEN_NOTE, paneId: PANE_ID, isPinned: false }],
					activeTabTarget: OPEN_NOTE,
					activeTabTargetByPane: { [PANE_ID]: OPEN_NOTE },
					focusedPaneId: PANE_ID,
					splitLayout: null,
				},
			},
		}),
	);
}

export function prepareHome(home, theme) {
	rmSync(home, { recursive: true, force: true });
	const space = path.join(home, "Field notes");
	const dataDir = path.join(home, "data");
	const configDir = path.join(home, "config");
	writeNotes(space);
	writeCollection(space);
	writeSettings(dataDir, space, theme);
	mkdirSync(path.join(configDir, "gtk-3.0"), { recursive: true });
	writeFileSync(
		path.join(configDir, "gtk-3.0", "settings.ini"),
		"[Settings]\ngtk-enable-animations=0\ngtk-cursor-blink=0\n",
	);
	return {
		HOME: home,
		XDG_DATA_HOME: dataDir,
		XDG_CONFIG_HOME: configDir,
		XDG_CACHE_HOME: path.join(home, "cache"),
	};
}
