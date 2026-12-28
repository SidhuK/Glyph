// @vitest-environment jsdom

import { QueryObserver } from "@tanstack/react-query";
import { beforeEach, describe, expect, it, vi } from "vite-plus/test";
import type { AppSettings, SettingsUpdatedPayload } from "./settings/model";

const { emitMock, listenMock, storeState, diskState, afterStoreSet } = vi.hoisted(() => ({
	afterStoreSet: vi.fn<(key: string) => Promise<void>>(() => Promise.resolve()),
	diskState: new Map<string, unknown>(),
	emitMock: vi.fn(() => Promise.resolve()),
	listenMock: vi.fn<
		(
			event: string,
			handler: (event: { payload: SettingsUpdatedPayload }) => void,
		) => Promise<() => void>
	>(() => Promise.resolve(() => {})),
	storeState: new Map<string, unknown>(),
}));

vi.mock("@tauri-apps/api/event", () => ({
	emit: emitMock,
	emitTo: emitMock,
	listen: listenMock,
}));

vi.mock("@tauri-apps/plugin-store", () => ({
	LazyStore: class {
		init() {
			return Promise.resolve();
		}

		get<T>(key: string) {
			return Promise.resolve((storeState.get(key) as T | undefined) ?? null);
		}

		entries<T>() {
			return Promise.resolve(Array.from(storeState.entries()) as Array<[string, T]>);
		}

		set(key: string, value: unknown) {
			storeState.set(key, value);
			return afterStoreSet(key);
		}

		delete(key: string) {
			storeState.delete(key);
			return Promise.resolve();
		}

		save() {
			diskState.clear();
			for (const [key, value] of storeState) diskState.set(key, value);
			return Promise.resolve();
		}

		reload() {
			for (const [key, value] of diskState) storeState.set(key, value);
			return Promise.resolve();
		}
	},
}));

function resetSettingsHarness() {
	vi.resetModules();
	emitMock.mockClear();
	listenMock.mockClear();
	afterStoreSet.mockReset();
	afterStoreSet.mockImplementation(() => Promise.resolve());
	storeState.clear();
	diskState.clear();
}

const DURABLE_SETTING_CASES = [
	{
		name: "colorful headings",
		storeKey: "editor.colorfulHeadings",
		read: (settings: AppSettings) => settings.editor.colorfulHeadings,
		defaultValue: false,
		storedValue: true,
		writeKey: "editorColorfulHeadings",
		writes: [{ value: true, payload: { editor: { colorfulHeadings: true } } }],
	},
	{
		name: "spell check",
		storeKey: "editor.spellCheck",
		read: (settings: AppSettings) => settings.editor.spellCheck,
		defaultValue: true,
		storedValue: false,
		writeKey: "editorSpellCheck",
		writes: [{ value: false, payload: { editor: { spellCheck: false } } }],
	},
	{
		name: "Raw Markdown Vim Mode",
		storeKey: "editor.rawMarkdownVimMode",
		read: (settings: AppSettings) => settings.editor.rawMarkdownVimMode,
		defaultValue: false,
		storedValue: true,
		writeKey: "editorRawMarkdownVimMode",
		writes: [{ value: true, payload: { editor: { rawMarkdownVimMode: true } } }],
	},
	{
		name: "formatting bar",
		storeKey: "editor.showFormatBar",
		read: (settings: AppSettings) => settings.editor.showFormatBar,
		defaultValue: true,
		storedValue: false,
		writeKey: "editorShowFormatBar",
		writes: [{ value: false, payload: { editor: { showFormatBar: false } } }],
	},
	{
		name: "note side peek",
		storeKey: "ui.noteSidePeek",
		read: (settings: AppSettings) => settings.ui.noteSidePeek,
		defaultValue: false,
		storedValue: true,
		invalidStoredValue: "yes",
		writeKey: "noteSidePeek",
		writes: [{ value: true, payload: { ui: { noteSidePeek: true } } }],
	},
	{
		name: "Folio Mode",
		storeKey: "ui.folioMode",
		read: (settings: AppSettings) => settings.ui.folioMode,
		defaultValue: true,
		storedValue: false,
		writeKey: "folioMode",
		writes: [{ value: false, payload: { ui: { folioMode: false } } }],
	},
	{
		name: "task progress rings",
		storeKey: "ui.showTaskProgressRings",
		read: (settings: AppSettings) => settings.ui.showTaskProgressRings,
		defaultValue: true,
		storedValue: false,
		invalidStoredValue: "yes",
		writeKey: "showTaskProgressRings",
		writes: [{ value: false, payload: { ui: { showTaskProgressRings: false } } }],
	},
	{
		name: "resume last session",
		storeKey: "ui.resumeLastSession",
		read: (settings: AppSettings) => settings.ui.resumeLastSession,
		defaultValue: true,
		storedValue: false,
		writeKey: "resumeLastSession",
		writes: [{ value: false, payload: { ui: { resumeLastSession: false } } }],
	},
	{
		name: "community invitation",
		storeKey: "ui.communityInvite",
		read: (settings: AppSettings) => settings.ui.communityInvite,
		defaultValue: true,
		storedValue: false,
		invalidStoredValue: "yes",
		writeKey: "communityInvite",
		writes: [{ value: false, payload: { ui: { communityInvite: false } } }],
	},
	{
		name: "corner radius style",
		storeKey: "ui.cornerRadiusStyle",
		read: (settings: AppSettings) => settings.ui.cornerRadiusStyle,
		defaultValue: "default",
		storedValue: "round",
		invalidStoredValue: "invalid",
		writeKey: "cornerRadiusStyle",
		writes: [
			{ value: "sharp", payload: { ui: { cornerRadiusStyle: "sharp" } } },
			{ value: "round", payload: { ui: { cornerRadiusStyle: "round" } } },
		],
	},
	{
		name: "window frame",
		storeKey: "ui.windowFrame",
		read: (settings: AppSettings) => settings.ui.windowFrame,
		defaultValue: "frame",
		storedValue: "frameless",
		invalidStoredValue: "invalid",
		writeKey: "windowFrame",
		writes: [
			{ value: "frame", payload: { ui: { windowFrame: "frame" } } },
			{ value: "frameless", payload: { ui: { windowFrame: "frameless" } } },
		],
	},
	{
		name: "app translucency",
		storeKey: "ui.translucentApp",
		read: (settings: AppSettings) => settings.ui.translucentApp,
		defaultValue: false,
		storedValue: true,
		writeKey: "translucentApp",
		writes: [
			{ value: true, payload: { ui: { translucentApp: true } } },
			{ value: false, payload: { ui: { translucentApp: false } } },
		],
	},
	{
		name: "editor width mode",
		storeKey: "editor.editorWidthMode",
		read: (settings: AppSettings) => settings.editor.editorWidthMode,
		defaultValue: "compact",
		storedValue: "wide",
		writeKey: "editorWidthMode",
		writes: [
			{
				value: "comfortable",
				payload: { editor: { editorWidthMode: "comfortable" } },
			},
		],
	},
	{
		name: "frontmatter visibility",
		storeKey: "editor.showFrontmatterInEditor",
		read: (settings: AppSettings) => settings.editor.showFrontmatterInEditor,
		defaultValue: false,
		storedValue: true,
		writeKey: "editorShowFrontmatterInEditor",
		writes: [
			{
				value: true,
				payload: { editor: { showFrontmatterInEditor: true } },
			},
		],
	},
	{
		name: "editor font",
		storeKey: "ui.editorFontFamily",
		read: (settings: AppSettings) => settings.ui.editorFontFamily,
		defaultValue: "Geist",
		storedValue: "Literata",
		writeKey: "editorFontFamily",
		writes: [{ value: "Literata", payload: { ui: { editorFontFamily: "Literata" } } }],
	},
	{
		name: "language",
		storeKey: "ui.language",
		read: (settings: AppSettings) => settings.ui.language,
		defaultValue: "en",
		storedValue: "ja",
		invalidStoredValue: "system",
		writeKey: "language",
		writes: [{ value: "es", payload: { ui: { language: "es" } } }],
	},
] as const;

describe("durable settings", () => {
	beforeEach(resetSettingsHarness);

	it.each(DURABLE_SETTING_CASES)("defaults $name", async ({ read, defaultValue }) => {
		const { loadSettings } = await import("./settings");
		expect(read(await loadSettings())).toBe(defaultValue);
	});

	it.each(DURABLE_SETTING_CASES.filter((setting) => "storedValue" in setting))(
		"loads $name from the store",
		async ({ storeKey, storedValue, read }) => {
			storeState.set(storeKey, storedValue);
			const { loadSettings } = await import("./settings");
			expect(read(await loadSettings())).toBe(storedValue);
		},
	);

	it.each(DURABLE_SETTING_CASES.filter((setting) => "invalidStoredValue" in setting))(
		"falls back to the default for invalid $name values",
		async ({ storeKey, invalidStoredValue, read, defaultValue }) => {
			storeState.set(storeKey, invalidStoredValue);
			const { loadSettings } = await import("./settings");
			expect(read(await loadSettings())).toBe(defaultValue);
		},
	);

	it.each(DURABLE_SETTING_CASES)(
		"persists and emits $name changes",
		async ({ writeKey, writes, storeKey }) => {
			const { DURABLE_SETTINGS } = await import("./settings");
			const setting = DURABLE_SETTINGS[writeKey] as {
				write: (value: unknown) => Promise<unknown>;
			};
			for (const write of writes) {
				await setting.write(write.value);
				expect(storeState.get(storeKey)).toBe(write.value);
				expect(emitMock).toHaveBeenCalledWith("settings:updated", write.payload);
			}
		},
	);
});

describe("settings query refresh", () => {
	beforeEach(resetSettingsHarness);

	it("refreshes an observed note peek setting after a disk reload", async () => {
		const { loadSettings, reloadFromDisk } = await import("./settings");
		const { queryClient } = await import("./queryClient");
		const { SETTINGS_QUERY_KEY } = await import("./settingsStore");
		const options = {
			queryKey: SETTINGS_QUERY_KEY,
			queryFn: () => loadSettings(),
			staleTime: Infinity,
		};
		await queryClient.fetchQuery(options);
		const observer = new QueryObserver(queryClient, options);
		const unsubscribe = observer.subscribe(() => {});
		try {
			expect(observer.getCurrentResult().data?.ui.noteSidePeek).toBe(false);
			storeState.set("ui.noteSidePeek", true);
			await reloadFromDisk();
			expect(observer.getCurrentResult().data?.ui.noteSidePeek).toBe(true);
		} finally {
			unsubscribe();
			queryClient.clear();
		}
	});

	it.each([
		{ payload: { ui: { noteSidePeek: true } }, invalidated: true },
		{ payload: { editor: { zenMode: true } }, invalidated: true },
		{ payload: { shortcuts: { bindings: {} } }, invalidated: false },
		{
			payload: { spacePath: "/tmp/space", editor: { attachmentFolder: "Assets" } },
			invalidated: false,
		},
	] satisfies { payload: SettingsUpdatedPayload; invalidated: boolean }[])(
		"invalidates application queries only for relevant changes: $payload",
		async ({ payload, invalidated }) => {
			const { getSettingsStore, SETTINGS_QUERY_KEY } = await import("./settingsStore");
			const { queryClient } = await import("./queryClient");
			await getSettingsStore();
			queryClient.setQueryData(SETTINGS_QUERY_KEY, {});
			try {
				const handler = listenMock.mock.calls.find(([event]) => event === "settings:updated")?.[1];
				expect(handler).toBeDefined();
				handler?.({ payload });
				expect(queryClient.getQueryState(SETTINGS_QUERY_KEY)?.isInvalidated).toBe(invalidated);
			} finally {
				queryClient.clear();
			}
		},
	);
});

describe("last-opened space", () => {
	beforeEach(resetSettingsHarness);

	it("survives a disk reload that starts while it is being saved", async () => {
		const { reloadFromDisk, setCurrentSpacePath } = await import("./settings");
		storeState.set("space.currentPath", "/spaces/previous");
		diskState.set("space.currentPath", "/spaces/previous");
		let reload: Promise<void> = Promise.resolve();
		afterStoreSet.mockImplementationOnce(async () => {
			reload = reloadFromDisk();
			await new Promise((resolve) => setTimeout(resolve));
		});

		await setCurrentSpacePath("/spaces/next");
		await reload;

		expect(diskState.get("space.currentPath")).toBe("/spaces/next");
		expect(storeState.get("space.currentPath")).toBe("/spaces/next");
	});
});

describe("settings workspace session restore", () => {
	beforeEach(resetSettingsHarness);

	it("saves normalized per-space workspace session snapshots", async () => {
		const { loadWorkspaceSessionSnapshot, saveWorkspaceSessionSnapshot } =
			await import("./workspaceSession");

		const snapshot: Parameters<typeof saveWorkspaceSessionSnapshot>[1] = {
			version: 1,
			savedAt: 123.5,
			tabs: [
				{
					kind: "file",
					target: "Notes/A.md",
					paneId: "editor-pane-primary",
					isPinned: true,
				},
				{
					kind: "special",
					target: "all-docs",
					paneId: "editor-pane-primary",
					isPinned: false,
				},
			],
			activeTabTarget: "all-docs",
			activeTabTargetByPane: {
				"editor-pane-primary": "all-docs",
			},
			focusedPaneId: "editor-pane-primary",
			splitLayout: {
				type: "pane",
				paneId: "editor-pane-primary",
			},
		};
		await saveWorkspaceSessionSnapshot("/tmp/space", snapshot);

		expect(await loadWorkspaceSessionSnapshot("/tmp/space")).toEqual({ ...snapshot, savedAt: 123 });
	});

	it("normalizes malformed persisted workspace session snapshots", async () => {
		const { loadWorkspaceSessionSnapshot } = await import("./workspaceSession");

		storeState.set("workspace.sessionBySpace", {
			"/tmp/space": {
				version: 1,
				savedAt: Number.POSITIVE_INFINITY,
				tabs: [
					{ kind: "file", target: "Notes/A.md" },
					{ kind: "special", target: "Notes/A.md" },
					{ kind: "file", target: "Notes/B.markdown" },
					{ kind: "file", target: "Notes/C.txt" },
					{ kind: "unknown", target: "Notes/D.md" },
					{ kind: "special", target: "x".repeat(121) },
					{ kind: "special", target: "__glyph_pinned_docs__" },
					{ kind: "special", target: "all-docs" },
				],
				activeTabTarget: "missing",
			},
		});

		expect(await loadWorkspaceSessionSnapshot("/tmp/missing")).toBeNull();
		expect(await loadWorkspaceSessionSnapshot("/tmp/space")).toEqual({
			version: 1,
			savedAt: 0,
			tabs: [
				{
					kind: "file",
					target: "Notes/A.md",
					paneId: "editor-pane-primary",
					isPinned: false,
				},
				{
					kind: "file",
					target: "Notes/B.markdown",
					paneId: "editor-pane-primary",
					isPinned: false,
				},
				{
					kind: "special",
					target: "all-docs",
					paneId: "editor-pane-primary",
					isPinned: false,
				},
			],
			activeTabTarget: null,
			activeTabTargetByPane: {
				"editor-pane-primary": null,
			},
			focusedPaneId: null,
			splitLayout: null,
		});
	});
});

describe("settings editor font family", () => {
	beforeEach(resetSettingsHarness);

	it("derives the editor font from the UI font when unset", async () => {
		storeState.set("ui.fontFamily", "Atkinson Hyperlegible");
		const { loadSettings } = await import("./settings");

		const settings = await loadSettings();

		expect(settings.ui.editorFontFamily).toBe("Atkinson Hyperlegible");
		expect(storeState.get("ui.editorFontFamily")).toBeUndefined();
	});

	it("preserves an existing editor font instead of deriving it from the UI font", async () => {
		storeState.set("ui.fontFamily", "Atkinson Hyperlegible");
		storeState.set("ui.editorFontFamily", "Literata");
		const { loadSettings } = await import("./settings");

		const settings = await loadSettings();

		expect(settings.ui.fontFamily).toBe("Atkinson Hyperlegible");
		expect(settings.ui.editorFontFamily).toBe("Literata");
		expect(storeState.get("ui.editorFontFamily")).toBe("Literata");
	});
});

describe("attachment storage settings", () => {
	beforeEach(resetSettingsHarness);

	it("persists and emits attachment mode changes", async () => {
		const { SPACE_SETTINGS, writeSpaceSetting } = await import("./settings");
		const { isAttachmentStorageMode } = await import("./settings/definitions");
		expect(isAttachmentStorageMode("invalid-mode")).toBe(false);

		await writeSpaceSetting(SPACE_SETTINGS.attachmentStorageMode, "space-root");
		await writeSpaceSetting(SPACE_SETTINGS.attachmentStorageMode, "note-subfolder");

		expect(storeState.get("editor.attachmentStorageMode")).toBe("note-subfolder");
		expect(emitMock).toHaveBeenCalledWith("settings:updated", {
			editor: { attachmentStorageMode: "note-subfolder" },
		});
	});

	it("persists and emits attachment folder changes", async () => {
		const { SPACE_SETTINGS, writeSpaceSetting } = await import("./settings");

		await writeSpaceSetting(SPACE_SETTINGS.attachmentFolder, "assets/uploads");

		expect(storeState.get("editor.attachmentFolder")).toBe("assets/uploads");
		expect(emitMock).toHaveBeenCalledWith("settings:updated", {
			editor: { attachmentFolder: "assets/uploads" },
		});
	});

	it("rejects invalid attachment folder paths", async () => {
		const { SPACE_SETTINGS, writeSpaceSetting } = await import("./settings");

		await expect(writeSpaceSetting(SPACE_SETTINGS.attachmentFolder, "../secret")).rejects.toThrow(
			"..",
		);
		await expect(writeSpaceSetting(SPACE_SETTINGS.attachmentFolder, ".hidden")).rejects.toThrow(
			"hidden",
		);
	});
});

describe("space-scoped settings", () => {
	beforeEach(resetSettingsHarness);

	it("does not inherit legacy global space settings for a fresh space", async () => {
		storeState.set("dailyNotes.folder", "Old Daily");
		storeState.set("quickNotes.folder", "Old Quick");
		storeState.set("templates.folder", "Old Templates");
		storeState.set("templates.dailyNoteTemplate", "Old Templates/Daily.md");
		storeState.set("editor.attachmentStorageMode", "specific-folder");
		storeState.set("editor.attachmentFolder", "old-assets");
		const { loadSettings } = await import("./settings");

		const settings = await loadSettings({ spacePath: "/spaces/fresh" });

		expect(settings.dailyNotes.folder).toBeNull();
		expect(settings.dailyNotes.weeklyNotes).toBe(false);
		expect(settings.dailyNotes.monthlyNotes).toBe(false);
		expect(settings.dailyNotes.quarterlyNotes).toBe(false);
		expect(settings.quickNotes.folder).toBe("Quick Notes");
		expect(settings.templates.folder).toBeNull();
		expect(settings.templates.dailyNoteTemplate).toBeNull();
		expect(settings.templates.weeklyNoteTemplate).toBeNull();
		expect(settings.templates.monthlyNoteTemplate).toBeNull();
		expect(settings.templates.quarterlyNoteTemplate).toBeNull();
		expect(settings.editor.attachmentStorageMode).toBe("note-folder");
		expect(settings.editor.attachmentFolder).toBe("assets");
	});

	it("persists folder settings under the explicit space path", async () => {
		const { SPACE_SETTINGS, setTemplatesFolder, writeSpaceSetting } = await import("./settings");

		await writeSpaceSetting(SPACE_SETTINGS.dailyNotesFolder, "Daily", {
			spacePath: "/spaces/work",
		});
		await writeSpaceSetting(SPACE_SETTINGS.quickNotesFolder, "Inbox", {
			spacePath: "/spaces/work",
		});
		await setTemplatesFolder("Templates", { spacePath: "/spaces/work" });
		await writeSpaceSetting(SPACE_SETTINGS.attachmentStorageMode, "specific-folder", {
			spacePath: "/spaces/work",
		});

		expect(storeState.get("space.scopedSettings")).toEqual({
			"/spaces/work": {
				dailyNotesFolder: "Daily",
				quickNotesFolder: "Inbox",
				templatesFolder: "Templates",
				attachmentStorageMode: "specific-folder",
			},
		});
		expect(storeState.has("dailyNotes.folder")).toBe(false);
		expect(storeState.has("quickNotes.folder")).toBe(false);
		expect(storeState.has("templates.folder")).toBe(false);
		expect(storeState.has("editor.attachmentStorageMode")).toBe(false);
	});

	it("keeps only the top excluded task folders and applies overlapping updates in order", async () => {
		const { SPACE_SETTINGS, loadSettings, updateSpaceSetting } = await import("./settings");
		const spacePath = "/spaces/work";
		const add = (folder: string) =>
			updateSpaceSetting(SPACE_SETTINGS.tasksExcludedFolders, spacePath, (current) => [
				...current,
				folder,
			]);

		await Promise.all([add("Projects/Archive"), add("Templates/"), add("Projects2"), add("../x")]);
		await add("Projects");

		const settings = await loadSettings({ spacePath });
		expect(settings.tasks.excludedFolders).toEqual(["Projects", "Projects2", "Templates"]);
	});

	it("follows quick successive renames above an excluded task folder", async () => {
		const { SPACE_SETTINGS, loadSettings, writeSpaceSetting } = await import("./settings");
		const { renameTasksExcludedFolder } = await import("./tasksExcludedFolders");
		const spacePath = "/spaces/work";
		await writeSpaceSetting(
			SPACE_SETTINGS.tasksExcludedFolders,
			["Projects/Archive", "Projects2"],
			{ spacePath },
		);

		await Promise.all([
			renameTasksExcludedFolder(spacePath, "Projects", "Work"),
			renameTasksExcludedFolder(spacePath, "Work", "Areas/Work"),
		]);

		const settings = await loadSettings({ spacePath });
		expect(settings.tasks.excludedFolders).toEqual(["Areas/Work/Archive", "Projects2"]);
	});
});

describe("shortcut settings", () => {
	beforeEach(resetSettingsHarness);

	it("persists custom shortcut overrides and emits updates", async () => {
		const { setShortcutBinding } = await import("./settings");

		await setShortcutBinding("open-command-palette", {
			meta: true,
			shift: true,
			key: "k",
		});

		expect(storeState.get("shortcuts.version")).toBe(1);
		expect(storeState.get("shortcuts.bindings")).toEqual({
			"open-command-palette": {
				meta: true,
				ctrl: false,
				alt: false,
				shift: true,
				key: "k",
			},
		});
		expect(emitMock).toHaveBeenCalledWith("settings:updated", {
			shortcuts: {
				bindings: {
					"open-command-palette": {
						meta: true,
						ctrl: false,
						alt: false,
						shift: true,
						key: "k",
					},
				},
			},
		});
	});

	it("rejects conflicting shortcut assignments", async () => {
		const { setShortcutBinding } = await import("./settings");

		await expect(
			setShortcutBinding("open-search-palette", {
				meta: true,
				key: "k",
			}),
		).rejects.toThrow("Shortcut already used by open-command-palette");
	});

	it("drops malformed and conflicting stored bindings on load", async () => {
		storeState.set("shortcuts.version", 1);
		storeState.set("shortcuts.bindings", {
			"open-command-palette": { key: "k" },
			"open-search-palette": { meta: true, key: "k" },
			"new-note": { meta: true, key: "n" },
			"not-a-real-action": { meta: true, key: "y" },
		});

		const { loadShortcutSettings, getEffectiveShortcutBindings } = await import("./settings");

		const shortcutSettings = await loadShortcutSettings();
		const effective = getEffectiveShortcutBindings(shortcutSettings.bindings);

		expect(shortcutSettings.bindings).toEqual({});
		expect(effective["open-command-palette"]).toEqual({
			meta: true,
			ctrl: false,
			alt: false,
			shift: false,
			key: "k",
		});
		expect(effective["open-search-palette"]).toBeNull();
		expect(effective["open-settings"]).toEqual({
			meta: true,
			ctrl: false,
			alt: false,
			shift: false,
			key: ",",
		});
	});
});
