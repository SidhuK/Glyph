import { normalizeRelPath } from "../utils/path";
import { setCachedDefaultEditorViewMode } from "./editorMode";
import { type CustomTheme, customThemeId, isCustomThemeId } from "./customThemes";
import {
	DURABLE_SETTINGS,
	INTERNAL_SETTING_KEYS,
	SPACE_SETTINGS,
	type SpaceSettingDefinition,
	emitSettingsUpdated,
} from "./settings/definitions";
import type {
	AppSettings,
	EffectiveShortcutBindings,
	RecentFile,
	ShortcutBindings,
	ShortcutSettings,
	SpaceScopedSettings,
	SpaceScopedSettingsMap,
} from "./settings/model";
import { queryClient } from "./queryClient";
import {
	SETTINGS_QUERY_KEY,
	getSettingsStore,
	invalidateSettingsCache,
	loadSettingsEntries,
	saveSettingsStore,
	settingsStoreFirstLoadAgeMs,
	withSettingsStoreWriteLock,
} from "./settingsStore";
import { emitSpacePathsUpdated } from "./spaceRegistry";
import {
	type Shortcut,
	areShortcutsEqual,
	getShortcutSignature,
	normalizeShortcut,
	validateConfigurableShortcut,
} from "./shortcuts";
import { SHORTCUT_ACTIONS, type ShortcutActionId, isShortcutActionId } from "./shortcuts/registry";
import { invoke } from "./tauri";
import { GLYPH_DEFAULT_DARK_THEME_ID, GLYPH_DEFAULT_LIGHT_THEME_ID } from "./uiThemes";

export {
	DEFAULT_QUICK_NOTES_FOLDER,
	DEFAULT_UI_CORNER_RADIUS_STYLE,
	DURABLE_SETTINGS,
	MAX_EDITOR_FONT_SIZE,
	MAX_UI_FONT_SIZE,
	MIN_EDITOR_FONT_SIZE,
	MIN_UI_FONT_SIZE,
	SPACE_SETTINGS,
	isEditorWidthMode,
	isFileTreeSortMode,
	isFocusMode,
	isUiCornerRadiusStyle,
	isUiWindowFrame,
} from "./settings/definitions";
export type {
	AppSettings,
	AttachmentStorageMode,
	EditorWidthMode,
	EffectiveShortcutBindings,
	FileTreeSortMode,
	FocusMode,
	RecentFile,
	ReleaseChannel,
	ShortcutBindings,
	ShortcutSettings,
	ThemeMode,
	UiCornerRadiusStyle,
	UiFontFamily,
	UiFontSize,
	UiWindowFrame,
} from "./settings/model";
export type { AiAssistantMode } from "./tauri";
export type { DateDisplayFormat } from "./dateDisplayFormat";
export {
	DATE_DISPLAY_FORMAT_OPTIONS,
	DEFAULT_DATE_DISPLAY_FORMAT,
	isDateDisplayFormat,
} from "./dateDisplayFormat";
export type { UiDarkThemeId, UiLightThemeId } from "./uiThemes";

const DEFAULT_SHORTCUT_SETTINGS: ShortcutSettings = {
	version: 1,
	bindings: {},
};

/** Falls back to the Glyph preset when a selected custom theme no longer exists. */
function resolveSelectedThemeId<T extends string>(
	themeId: T,
	customThemes: readonly CustomTheme[],
	fallback: T,
): T {
	if (!isCustomThemeId(themeId)) return themeId;
	return customThemes.some((theme) => customThemeId(theme.name) === themeId) ? themeId : fallback;
}

export interface SettingsScope {
	spacePath?: string | null;
}

function isShortcutBindingRecord(value: unknown): value is Record<string, Shortcut | null> {
	return typeof value === "object" && value !== null && !Array.isArray(value);
}

function sanitizeShortcutBindingsInput(value: unknown): ShortcutBindings {
	if (!isShortcutBindingRecord(value)) return {};
	const next: ShortcutBindings = {};
	for (const [actionId, shortcutValue] of Object.entries(value)) {
		if (!isShortcutActionId(actionId)) continue;
		if (shortcutValue === null) {
			next[actionId] = null;
			continue;
		}
		if (typeof shortcutValue !== "object" || shortcutValue === null) continue;
		const raw = shortcutValue as Partial<Shortcut>;
		if (typeof raw.key !== "string") continue;
		const normalized = normalizeShortcut(raw as Shortcut);
		if (!validateConfigurableShortcut(normalized).valid) continue;
		next[actionId] = normalized;
	}
	return next;
}

function getDefaultShortcutBindings(): EffectiveShortcutBindings {
	return Object.fromEntries(
		SHORTCUT_ACTIONS.map((action) => [
			action.id,
			action.defaultBinding ? normalizeShortcut(action.defaultBinding) : null,
		]),
	) as EffectiveShortcutBindings;
}

export function getEffectiveShortcutBindings(
	bindings: ShortcutBindings = {},
): EffectiveShortcutBindings {
	const sanitized = sanitizeShortcutBindingsInput(bindings);
	const effective = getDefaultShortcutBindings();
	const claimed = new Map<string, ShortcutActionId>();

	for (const action of SHORTCUT_ACTIONS) {
		const binding = effective[action.id];
		if (!binding) continue;
		claimed.set(getShortcutSignature(binding), action.id);
	}

	for (const action of SHORTCUT_ACTIONS) {
		if (!Object.prototype.hasOwnProperty.call(sanitized, action.id)) continue;
		const override = sanitized[action.id];
		const defaultBinding = effective[action.id];
		if (defaultBinding) claimed.delete(getShortcutSignature(defaultBinding));
		if (override === null) {
			effective[action.id] = null;
			continue;
		}
		if (!override) {
			if (defaultBinding) claimed.set(getShortcutSignature(defaultBinding), action.id);
			continue;
		}
		const signature = getShortcutSignature(override);
		if (claimed.has(signature)) {
			if (defaultBinding) claimed.set(getShortcutSignature(defaultBinding), action.id);
			continue;
		}
		effective[action.id] = override;
		claimed.set(signature, action.id);
	}

	return effective;
}

function sanitizeShortcutBindings(bindings: unknown): ShortcutBindings {
	const sanitized = sanitizeShortcutBindingsInput(bindings);
	const effective = getEffectiveShortcutBindings(sanitized);
	const next: ShortcutBindings = {};
	for (const action of SHORTCUT_ACTIONS) {
		if (!Object.prototype.hasOwnProperty.call(sanitized, action.id)) continue;
		const override = sanitized[action.id];
		const effectiveBinding = effective[action.id];
		if (override === null) {
			if (action.defaultBinding !== null) next[action.id] = null;
			continue;
		}
		if (!override || !effectiveBinding) continue;
		const defaultBinding = action.defaultBinding ? normalizeShortcut(action.defaultBinding) : null;
		if (defaultBinding && areShortcutsEqual(defaultBinding, effectiveBinding)) {
			continue;
		}
		next[action.id] = effectiveBinding;
	}
	return next;
}

function isRecord(value: unknown): value is Record<string, unknown> {
	return typeof value === "object" && value !== null && !Array.isArray(value);
}

function normalizeSpaceScopedSettings(value: unknown): SpaceScopedSettings {
	if (!isRecord(value)) return {};
	const out: SpaceScopedSettings = {};
	if ("dailyNotesFolder" in value) {
		out.dailyNotesFolder = SPACE_SETTINGS.dailyNotesFolder.normalize(value.dailyNotesFolder);
	}
	if ("dailyNotesWeeklyNotes" in value) {
		out.dailyNotesWeeklyNotes = SPACE_SETTINGS.dailyNotesWeeklyNotes.normalize(
			value.dailyNotesWeeklyNotes,
		);
	}
	if ("dailyNotesMonthlyNotes" in value) {
		out.dailyNotesMonthlyNotes = SPACE_SETTINGS.dailyNotesMonthlyNotes.normalize(
			value.dailyNotesMonthlyNotes,
		);
	}
	if ("dailyNotesQuarterlyNotes" in value) {
		out.dailyNotesQuarterlyNotes = SPACE_SETTINGS.dailyNotesQuarterlyNotes.normalize(
			value.dailyNotesQuarterlyNotes,
		);
	}
	if ("quickNotesFolder" in value) {
		out.quickNotesFolder = SPACE_SETTINGS.quickNotesFolder.normalize(value.quickNotesFolder);
	}
	if ("sidebarFolderTabs" in value) {
		out.sidebarFolderTabs = SPACE_SETTINGS.sidebarFolderTabs.normalize(value.sidebarFolderTabs);
	}
	if ("archiveEnabled" in value) {
		out.archiveEnabled = SPACE_SETTINGS.archiveEnabled.normalize(value.archiveEnabled);
	}
	if ("showNonMarkdownFiles" in value) {
		out.showNonMarkdownFiles = SPACE_SETTINGS.showNonMarkdownFiles.normalize(
			value.showNonMarkdownFiles,
		);
	}
	if ("noteCreationDefaultFolder" in value) {
		const folder = SPACE_SETTINGS.noteCreationDefaultFolder.normalize(
			value.noteCreationDefaultFolder,
		);
		out.noteCreationDefaultFolder = SPACE_SETTINGS.noteCreationDefaultFolder.validate?.(folder)
			? null
			: folder;
	}
	if ("tasksExcludedFolders" in value) {
		out.tasksExcludedFolders = SPACE_SETTINGS.tasksExcludedFolders.normalize(
			value.tasksExcludedFolders,
		);
	}
	if ("appleCalendar" in value) {
		out.appleCalendar = SPACE_SETTINGS.appleCalendar.normalize(value.appleCalendar);
	}
	if ("templatesFolder" in value) {
		out.templatesFolder =
			typeof value.templatesFolder === "string" ? normalizeRelPath(value.templatesFolder) : null;
	}
	if ("templatesDailyNoteTemplate" in value) {
		out.templatesDailyNoteTemplate = SPACE_SETTINGS.templatesDailyNoteTemplate.normalize(
			value.templatesDailyNoteTemplate,
		);
	}
	if ("templatesWeeklyNoteTemplate" in value) {
		out.templatesWeeklyNoteTemplate = SPACE_SETTINGS.templatesWeeklyNoteTemplate.normalize(
			value.templatesWeeklyNoteTemplate,
		);
	}
	if ("templatesMonthlyNoteTemplate" in value) {
		out.templatesMonthlyNoteTemplate = SPACE_SETTINGS.templatesMonthlyNoteTemplate.normalize(
			value.templatesMonthlyNoteTemplate,
		);
	}
	if ("templatesQuarterlyNoteTemplate" in value) {
		out.templatesQuarterlyNoteTemplate = SPACE_SETTINGS.templatesQuarterlyNoteTemplate.normalize(
			value.templatesQuarterlyNoteTemplate,
		);
	}
	if ("attachmentStorageMode" in value) {
		out.attachmentStorageMode = SPACE_SETTINGS.attachmentStorageMode.normalize(
			value.attachmentStorageMode,
		);
	}
	if ("attachmentFolder" in value) {
		out.attachmentFolder = SPACE_SETTINGS.attachmentFolder.normalize(value.attachmentFolder);
	}
	if ("connectionsGraph" in value) {
		out.connectionsGraph = SPACE_SETTINGS.connectionsGraph.normalize(value.connectionsGraph);
	}
	return out;
}

function normalizeSpaceScopedSettingsMap(value: unknown): SpaceScopedSettingsMap {
	if (!isRecord(value)) return {};
	const out: SpaceScopedSettingsMap = {};
	for (const [spacePath, settings] of Object.entries(value)) {
		const key = spacePath.trim();
		if (!key) continue;
		out[key] = normalizeSpaceScopedSettings(settings);
	}
	return out;
}

let currentSpacePathInFlight: Promise<string | null> | null = null;

function currentWindowSpacePath(): Promise<string | null> {
	currentSpacePathInFlight ??= invoke("space_get_current")
		.catch(() => null)
		.finally(() => {
			currentSpacePathInFlight = null;
		});
	return currentSpacePathInFlight;
}

async function activeSpacePath(scope?: SettingsScope): Promise<string | null> {
	if (scope && "spacePath" in scope) {
		const path = scope.spacePath?.trim();
		return path || null;
	}
	return currentWindowSpacePath();
}

async function patchSpaceSettings(
	spacePath: string,
	patch: (current: SpaceScopedSettings) => SpaceScopedSettings | null,
): Promise<void> {
	await withSettingsStoreWriteLock(async () => {
		const store = await getSettingsStore();
		const map = normalizeSpaceScopedSettingsMap(
			await store.get<unknown>(INTERNAL_SETTING_KEYS.spaceScopedSettings),
		);
		const current = map[spacePath] ?? {};
		const changes = patch(current);
		if (!changes) return;
		map[spacePath] = { ...current, ...changes };
		await store.set(INTERNAL_SETTING_KEYS.spaceScopedSettings, map);
		await saveSettingsStore(store);
	});
}

async function updateActiveSpaceSettings(
	patch: SpaceScopedSettings,
	scope?: SettingsScope,
): Promise<string | null> {
	const spacePath = await activeSpacePath(scope);
	if (!spacePath) return null;
	await patchSpaceSettings(spacePath, () => patch);
	return spacePath;
}

export async function updateSpaceSetting<Value>(
	definition: SpaceSettingDefinition<Value>,
	spacePath: string,
	update: (current: Value) => Value,
): Promise<Value> {
	let value = definition.defaultValue;
	let changed = false;
	await patchSpaceSettings(spacePath, (current) => {
		const previous = definition.normalize(current[definition.field]);
		const next = update(previous);
		changed = next !== previous;
		value = definition.normalize(next);
		return changed ? definition.patch(value) : null;
	});
	if (changed) void emitSettingsUpdated({ ...definition.change(value), spacePath });
	return value;
}

export async function writeSpaceSetting<Value>(
	definition: SpaceSettingDefinition<Value>,
	value: Value,
	scope?: SettingsScope,
): Promise<void> {
	const normalized = definition.normalize(value);
	const validationError = definition.validate?.(normalized);
	if (validationError) throw new Error(validationError);

	const spacePath = await updateActiveSpaceSettings(definition.patch(normalized), scope);
	if (spacePath) {
		void emitSettingsUpdated({
			...definition.change(normalized),
			spacePath,
		});
		return;
	}

	const store = await getSettingsStore();
	if (normalized === null) {
		await store.delete(definition.legacyKey);
	} else {
		await store.set(definition.legacyKey, normalized);
	}
	await saveSettingsStore(store);
	void emitSettingsUpdated(definition.change(normalized));
}

export function findShortcutConflict(
	binding: Shortcut,
	bindings: ShortcutBindings = {},
	excludingActionId?: ShortcutActionId,
): ShortcutActionId | null {
	const normalized = normalizeShortcut(binding);
	const signature = getShortcutSignature(normalized);
	const effective = getEffectiveShortcutBindings(bindings);
	for (const action of SHORTCUT_ACTIONS) {
		if (action.id === excludingActionId) continue;
		const existing = effective[action.id];
		if (!existing) continue;
		if (getShortcutSignature(existing) === signature) return action.id;
	}
	return null;
}

const SETTINGS_FIRST_LOAD_FRESH_MS = 3000;

let reloadFromDiskInFlight: Promise<void> | null = null;

// Several window-focus listeners reload at once; they share one disk read and one query refresh.
export function reloadFromDisk(): Promise<void> {
	reloadFromDiskInFlight ??= (async () => {
		await withSettingsStoreWriteLock(async () => {
			const store = await getSettingsStore();
			await store.reload();
		});
		invalidateSettingsCache();
		await queryClient.invalidateQueries({ queryKey: SETTINGS_QUERY_KEY });
	})().finally(() => {
		reloadFromDiskInFlight = null;
	});
	return reloadFromDiskInFlight;
}

export async function reloadFromDiskIfStale(): Promise<boolean> {
	if (settingsStoreFirstLoadAgeMs() < SETTINGS_FIRST_LOAD_FRESH_MS) return false;
	await reloadFromDisk();
	return true;
}

function isRecentFileArray(value: unknown): value is RecentFile[] {
	return (
		Array.isArray(value) &&
		value.every(
			(item) =>
				typeof item === "object" &&
				item !== null &&
				"path" in item &&
				"spacePath" in item &&
				"openedAt" in item &&
				typeof item.path === "string" &&
				typeof item.spacePath === "string" &&
				typeof item.openedAt === "number",
		)
	);
}

function loadSpaceSettingValue<Value>(
	definition: SpaceSettingDefinition<Value>,
	entries: ReadonlyMap<string, unknown>,
	activeSettings: SpaceScopedSettings | undefined,
	hasActiveSpace: boolean,
): Value {
	const storedValue = hasActiveSpace
		? activeSettings?.[definition.field]
		: entries.get(definition.legacyKey);
	const normalized = definition.normalize(storedValue);
	return definition.validate?.(normalized) ? definition.defaultValue : normalized;
}

export async function loadSettings(scope?: SettingsScope): Promise<AppSettings> {
	const entries = await loadSettingsEntries();
	const currentSpacePathRaw = entries.get(INTERNAL_SETTING_KEYS.currentSpacePath);
	const recentSpacesRaw = entries.get(INTERNAL_SETTING_KEYS.recentSpaces);
	const rawRecentFiles = entries.get(INTERNAL_SETTING_KEYS.recentFiles);
	const rawShortcutSettingsVersion = entries.get(INTERNAL_SETTING_KEYS.shortcutsVersion);
	const rawShortcutBindings = entries.get(INTERNAL_SETTING_KEYS.shortcutsBindings);
	const rawSpaceScopedSettings = entries.get(INTERNAL_SETTING_KEYS.spaceScopedSettings);
	const scopedSettings = normalizeSpaceScopedSettingsMap(rawSpaceScopedSettings);
	const activeSettingsSpacePath = await activeSpacePath(scope);
	const currentSpacePath =
		activeSettingsSpacePath ??
		(typeof currentSpacePathRaw === "string" ? currentSpacePathRaw : null);
	const activeScopedSettings = activeSettingsSpacePath
		? scopedSettings[activeSettingsSpacePath]
		: undefined;
	const hasActiveSpace = Boolean(activeSettingsSpacePath);
	const recentSpaces = Array.isArray(recentSpacesRaw)
		? recentSpacesRaw.filter((path): path is string => typeof path === "string")
		: [];
	const recentFiles = isRecentFileArray(rawRecentFiles) ? rawRecentFiles : [];
	const aiEnabled = DURABLE_SETTINGS.aiEnabled.load(entries);
	const language = DURABLE_SETTINGS.language.load(entries);
	const dateDisplayFormat = DURABLE_SETTINGS.dateDisplayFormat.load(entries);
	const aiAssistantMode = DURABLE_SETTINGS.aiAssistantMode.load(entries);
	const theme = DURABLE_SETTINGS.theme.load(entries);
	const autoUpdateCheckInterval = DURABLE_SETTINGS.autoUpdateCheckInterval.load(entries);
	const releaseChannel = DURABLE_SETTINGS.releaseChannel.load(entries);
	const customThemes = DURABLE_SETTINGS.customThemes.load(entries);
	const lightThemeId = resolveSelectedThemeId(
		DURABLE_SETTINGS.lightThemeId.load(entries),
		customThemes,
		GLYPH_DEFAULT_LIGHT_THEME_ID,
	);
	const darkThemeId = resolveSelectedThemeId(
		DURABLE_SETTINGS.darkThemeId.load(entries),
		customThemes,
		GLYPH_DEFAULT_DARK_THEME_ID,
	);
	const fontFamily = DURABLE_SETTINGS.fontFamily.load(entries);
	const editorFontFamily =
		entries.get(DURABLE_SETTINGS.editorFontFamily.key) == null
			? fontFamily
			: DURABLE_SETTINGS.editorFontFamily.load(entries);
	const headingFontEnabled = DURABLE_SETTINGS.headingFontEnabled.load(entries);
	const headingFontFamily = DURABLE_SETTINGS.headingFontFamily.load(entries);
	const monoFontFamily = DURABLE_SETTINGS.monoFontFamily.load(entries);
	const fontSize = DURABLE_SETTINGS.fontSize.load(entries);
	const editorFontSize = DURABLE_SETTINGS.editorFontSize.load(entries);
	const translucentApp = DURABLE_SETTINGS.translucentApp.load(entries);
	const cornerRadiusStyle = DURABLE_SETTINGS.cornerRadiusStyle.load(entries);
	const windowFrame = DURABLE_SETTINGS.windowFrame.load(entries);
	const showToc = DURABLE_SETTINGS.showToc.load(entries);
	const sidebarVisibility = DURABLE_SETTINGS.sidebarVisibility.load(entries);
	const sidebarOrder = DURABLE_SETTINGS.sidebarOrder.load(entries);
	const sidebarCalendar = DURABLE_SETTINGS.sidebarCalendar.load(entries);
	const showFileTreeFolderCounts = DURABLE_SETTINGS.showFileTreeFolderCounts.load(entries);
	const fileTreeSortMode = DURABLE_SETTINGS.fileTreeSortMode.load(entries);
	const folioMode = DURABLE_SETTINGS.folioMode.load(entries);
	const folioSortMode = DURABLE_SETTINGS.folioSortMode.load(entries);
	const folioVisibility = DURABLE_SETTINGS.folioVisibility.load(entries);
	const showTaskProgressRings = DURABLE_SETTINGS.showTaskProgressRings.load(entries);
	const folioNotesWidth = DURABLE_SETTINGS.folioNotesWidth.load(entries);
	const noteSidePeek = DURABLE_SETTINGS.noteSidePeek.load(entries);
	const developerMode = DURABLE_SETTINGS.developerMode.load(entries);
	const diagnosticLogging = DURABLE_SETTINGS.diagnosticLogging.load(entries);
	const resumeLastSession = DURABLE_SETTINGS.resumeLastSession.load(entries);
	const communityInvite = DURABLE_SETTINGS.communityInvite.load(entries);
	const dailyNotesFolder = loadSpaceSettingValue(
		SPACE_SETTINGS.dailyNotesFolder,
		entries,
		activeScopedSettings,
		hasActiveSpace,
	);
	const dailyNotesWeeklyNotes = loadSpaceSettingValue(
		SPACE_SETTINGS.dailyNotesWeeklyNotes,
		entries,
		activeScopedSettings,
		hasActiveSpace,
	);
	const dailyNotesMonthlyNotes = loadSpaceSettingValue(
		SPACE_SETTINGS.dailyNotesMonthlyNotes,
		entries,
		activeScopedSettings,
		hasActiveSpace,
	);
	const dailyNotesQuarterlyNotes = loadSpaceSettingValue(
		SPACE_SETTINGS.dailyNotesQuarterlyNotes,
		entries,
		activeScopedSettings,
		hasActiveSpace,
	);
	const quickNotesFolder = loadSpaceSettingValue(
		SPACE_SETTINGS.quickNotesFolder,
		entries,
		activeScopedSettings,
		hasActiveSpace,
	);
	const sidebarFolderTabs = loadSpaceSettingValue(
		SPACE_SETTINGS.sidebarFolderTabs,
		entries,
		activeScopedSettings,
		hasActiveSpace,
	);
	const archiveEnabled = loadSpaceSettingValue(
		SPACE_SETTINGS.archiveEnabled,
		entries,
		activeScopedSettings,
		hasActiveSpace,
	);
	const showNonMarkdownFiles = loadSpaceSettingValue(
		SPACE_SETTINGS.showNonMarkdownFiles,
		entries,
		activeScopedSettings,
		hasActiveSpace,
	);
	const noteCreationDefaultFolder = loadSpaceSettingValue(
		SPACE_SETTINGS.noteCreationDefaultFolder,
		entries,
		activeScopedSettings,
		hasActiveSpace,
	);
	const tasksExcludedFolders = loadSpaceSettingValue(
		SPACE_SETTINGS.tasksExcludedFolders,
		entries,
		activeScopedSettings,
		hasActiveSpace,
	);
	const appleCalendar = loadSpaceSettingValue(
		SPACE_SETTINGS.appleCalendar,
		entries,
		activeScopedSettings,
		hasActiveSpace,
	);
	const legacyTemplatesFolder = entries.get(INTERNAL_SETTING_KEYS.templatesFolder);
	const templatesFolder = hasActiveSpace
		? (activeScopedSettings?.templatesFolder ?? null)
		: typeof legacyTemplatesFolder === "string"
			? normalizeRelPath(legacyTemplatesFolder)
			: null;
	const templatesDailyNoteTemplate = loadSpaceSettingValue(
		SPACE_SETTINGS.templatesDailyNoteTemplate,
		entries,
		activeScopedSettings,
		hasActiveSpace,
	);
	const templatesWeeklyNoteTemplate = loadSpaceSettingValue(
		SPACE_SETTINGS.templatesWeeklyNoteTemplate,
		entries,
		activeScopedSettings,
		hasActiveSpace,
	);
	const templatesMonthlyNoteTemplate = loadSpaceSettingValue(
		SPACE_SETTINGS.templatesMonthlyNoteTemplate,
		entries,
		activeScopedSettings,
		hasActiveSpace,
	);
	const templatesQuarterlyNoteTemplate = loadSpaceSettingValue(
		SPACE_SETTINGS.templatesQuarterlyNoteTemplate,
		entries,
		activeScopedSettings,
		hasActiveSpace,
	);
	const shortcutBindings = sanitizeShortcutBindings(rawShortcutBindings);
	const shortcuts: ShortcutSettings = {
		version: rawShortcutSettingsVersion === 1 ? 1 : DEFAULT_SHORTCUT_SETTINGS.version,
		bindings: shortcutBindings,
	};
	const attachmentStorageMode = loadSpaceSettingValue(
		SPACE_SETTINGS.attachmentStorageMode,
		entries,
		activeScopedSettings,
		hasActiveSpace,
	);
	const attachmentFolder = loadSpaceSettingValue(
		SPACE_SETTINGS.attachmentFolder,
		entries,
		activeScopedSettings,
		hasActiveSpace,
	);
	const connectionsGraph = loadSpaceSettingValue(
		SPACE_SETTINGS.connectionsGraph,
		entries,
		activeScopedSettings,
		hasActiveSpace,
	);
	const editor: AppSettings["editor"] = {
		showCollapsibleHeadings: DURABLE_SETTINGS.editorShowCollapsibleHeadings.load(entries),
		showCollapsibleLists: DURABLE_SETTINGS.editorShowCollapsibleLists.load(entries),
		showFrontmatterInEditor: DURABLE_SETTINGS.editorShowFrontmatterInEditor.load(entries),
		showHeadingPrefixes: DURABLE_SETTINGS.editorShowHeadingPrefixes.load(entries),
		colorfulHeadings: DURABLE_SETTINGS.editorColorfulHeadings.load(entries),
		headingPaletteId: DURABLE_SETTINGS.editorHeadingPaletteId.load(entries),
		beautifulTags: DURABLE_SETTINGS.editorBeautifulTags.load(entries),
		editorWidthMode: DURABLE_SETTINGS.editorWidthMode.load(entries),
		defaultEditorMode: DURABLE_SETTINGS.editorDefaultEditorMode.load(entries),
		attachmentStorageMode,
		attachmentFolder,
		enablePeopleMentionsAsTags: DURABLE_SETTINGS.editorEnablePeopleMentionsAsTags.load(entries),
		rawMarkdownVimMode: DURABLE_SETTINGS.editorRawMarkdownVimMode.load(entries),
		rawMarkdownLivePreview: DURABLE_SETTINGS.editorRawMarkdownLivePreview.load(entries),
		spellCheck: DURABLE_SETTINGS.editorSpellCheck.load(entries),
		showFormatBar: DURABLE_SETTINGS.editorShowFormatBar.load(entries),
		zenMode: DURABLE_SETTINGS.editorZenMode.load(entries),
		focusMode: DURABLE_SETTINGS.editorFocusMode.load(entries),
	};
	setCachedDefaultEditorViewMode(editor.defaultEditorMode);
	return {
		currentSpacePath,
		recentSpaces,
		recentFiles,
		ui: {
			aiEnabled,
			language,
			theme,
			autoUpdateCheckInterval,
			releaseChannel,
			lightThemeId,
			darkThemeId,
			customThemes,
			fontFamily,
			editorFontFamily,
			headingFontEnabled,
			headingFontFamily,
			monoFontFamily,
			fontSize,
			editorFontSize,
			translucentApp,
			appIcon: DURABLE_SETTINGS.appIcon.load(entries),
			cornerRadiusStyle,
			windowFrame,
			showToc,
			sidebarVisibility,
			sidebarOrder,
			sidebarCalendar,
			showFileTreeFolderCounts,
			showNonMarkdownFiles,
			fileTreeSortMode,
			sidebarFolderTabs,
			folioMode,
			folioSortMode,
			folioVisibility,
			showTaskProgressRings,
			folioNotesWidth,
			noteSidePeek,
			developerMode,
			diagnosticLogging,
			resumeLastSession,
			communityInvite,
			aiAssistantMode,
			dateDisplayFormat,
		},
		dailyNotes: {
			folder: dailyNotesFolder,
			weeklyNotes: dailyNotesWeeklyNotes,
			monthlyNotes: dailyNotesMonthlyNotes,
			quarterlyNotes: dailyNotesQuarterlyNotes,
		},
		quickNotes: {
			folder: quickNotesFolder,
		},
		archive: { enabled: archiveEnabled },
		noteCreation: {
			defaultFolder: noteCreationDefaultFolder,
		},
		tasks: { excludedFolders: tasksExcludedFolders },
		appleCalendar,
		templates: {
			folder: templatesFolder,
			dailyNoteTemplate: templatesDailyNoteTemplate,
			weeklyNoteTemplate: templatesWeeklyNoteTemplate,
			monthlyNoteTemplate: templatesMonthlyNoteTemplate,
			quarterlyNoteTemplate: templatesQuarterlyNoteTemplate,
		},
		shortcuts,
		editor,
		connectionsGraph,
	};
}

function normalizeRegisteredSpacePaths(value: unknown): string[] {
	if (!Array.isArray(value)) return [];
	return [
		...new Set(value.filter((item): item is string => typeof item === "string" && item.length > 0)),
	].slice(-20);
}

export async function loadRegisteredSpacePaths(): Promise<string[]> {
	const store = await getSettingsStore();
	return normalizeRegisteredSpacePaths(
		await store.get<unknown>(INTERNAL_SETTING_KEYS.recentSpaces),
	);
}

export async function setCurrentSpacePath(path: string): Promise<void> {
	await withSettingsStoreWriteLock(async () => {
		const store = await getSettingsStore();
		await store.set(INTERNAL_SETTING_KEYS.currentSpacePath, path);
		const recent = normalizeRegisteredSpacePaths(
			await store.get<unknown>(INTERNAL_SETTING_KEYS.recentSpaces),
		);
		const registered = recent.includes(path) ? recent : [...recent.slice(-19), path];
		await store.set(INTERNAL_SETTING_KEYS.recentSpaces, registered);
		await saveSettingsStore(store);
	});
	await emitSpacePathsUpdated();
}

export async function removeRegisteredSpacePath({ path }: { path: string }): Promise<void> {
	await withSettingsStoreWriteLock(async () => {
		const store = await getSettingsStore();
		const registered = normalizeRegisteredSpacePaths(
			await store.get<unknown>(INTERNAL_SETTING_KEYS.recentSpaces),
		).filter((value) => value !== path);
		await store.set(INTERNAL_SETTING_KEYS.recentSpaces, registered);
		await saveSettingsStore(store);
	});
	await emitSpacePathsUpdated();
}

async function saveShortcutBindingsToStore(bindings: ShortcutBindings) {
	const store = await getSettingsStore();
	const sanitized = sanitizeShortcutBindings(bindings);
	await store.set(INTERNAL_SETTING_KEYS.shortcutsVersion, DEFAULT_SHORTCUT_SETTINGS.version);
	await store.set(INTERNAL_SETTING_KEYS.shortcutsBindings, sanitized);
	await saveSettingsStore(store);
	void emitSettingsUpdated({ shortcuts: { bindings: sanitized } });
	return sanitized;
}

let shortcutBindingsWriteQueue: Promise<unknown> = Promise.resolve();

function withShortcutBindingsWriteLock<T>(operation: () => Promise<T>): Promise<T> {
	const run = shortcutBindingsWriteQueue.then(operation, operation);
	shortcutBindingsWriteQueue = run.catch(() => {});
	return run;
}

export async function loadShortcutSettings(): Promise<ShortcutSettings> {
	const settings = await loadSettings();
	return settings.shortcuts;
}

export async function setShortcutBinding(
	actionId: ShortcutActionId,
	binding: Shortcut | null,
): Promise<ShortcutBindings> {
	return withShortcutBindingsWriteLock(async () => {
		const current = await loadShortcutSettings();
		const next = { ...current.bindings };
		if (binding === null) {
			next[actionId] = null;
			return saveShortcutBindingsToStore(next);
		}
		const normalized = normalizeShortcut(binding);
		const validation = validateConfigurableShortcut(normalized);
		if (!validation.valid) {
			throw new Error(validation.reason ?? "Invalid shortcut");
		}
		const conflict = findShortcutConflict(
			normalized,
			getEffectiveShortcutBindings(current.bindings),
			actionId,
		);
		if (conflict) {
			throw new Error(`Shortcut already used by ${conflict}`);
		}
		const definition = SHORTCUT_ACTIONS.find((action) => action.id === actionId);
		if (!definition) throw new Error(`Unknown shortcut action: ${actionId}`);
		const defaultBinding = definition.defaultBinding
			? normalizeShortcut(definition.defaultBinding)
			: null;
		if (defaultBinding && areShortcutsEqual(defaultBinding, normalized)) {
			delete next[actionId];
		} else {
			next[actionId] = normalized;
		}
		return saveShortcutBindingsToStore(next);
	});
}

export async function resetShortcutBinding(actionId: ShortcutActionId): Promise<ShortcutBindings> {
	return withShortcutBindingsWriteLock(async () => {
		const current = await loadShortcutSettings();
		const next = { ...current.bindings };
		delete next[actionId];
		return saveShortcutBindingsToStore(next);
	});
}

export async function setTemplatesFolder(
	folder: string | null,
	scope?: SettingsScope,
): Promise<void> {
	const nextFolder = typeof folder === "string" ? normalizeRelPath(folder) : null;
	const scopedPatch: SpaceScopedSettings = { templatesFolder: nextFolder };
	if (nextFolder === null) {
		scopedPatch.templatesDailyNoteTemplate = null;
		scopedPatch.templatesWeeklyNoteTemplate = null;
		scopedPatch.templatesMonthlyNoteTemplate = null;
		scopedPatch.templatesQuarterlyNoteTemplate = null;
	}
	const spacePath = await updateActiveSpaceSettings(scopedPatch, scope);
	if (spacePath) {
		void emitSettingsUpdated({
			spacePath,
			templates: {
				folder: nextFolder,
				dailyNoteTemplate: nextFolder === null ? null : undefined,
				weeklyNoteTemplate: nextFolder === null ? null : undefined,
				monthlyNoteTemplate: nextFolder === null ? null : undefined,
				quarterlyNoteTemplate: nextFolder === null ? null : undefined,
			},
		});
		return;
	}
	const store = await getSettingsStore();
	if (nextFolder === null) {
		await store.delete(INTERNAL_SETTING_KEYS.templatesFolder);
		await store.delete(SPACE_SETTINGS.templatesDailyNoteTemplate.legacyKey);
		await store.delete(SPACE_SETTINGS.templatesWeeklyNoteTemplate.legacyKey);
		await store.delete(SPACE_SETTINGS.templatesMonthlyNoteTemplate.legacyKey);
		await store.delete(SPACE_SETTINGS.templatesQuarterlyNoteTemplate.legacyKey);
	} else {
		await store.set(INTERNAL_SETTING_KEYS.templatesFolder, nextFolder);
	}
	await saveSettingsStore(store);
	void emitSettingsUpdated({
		templates: {
			folder: nextFolder,
			dailyNoteTemplate: nextFolder === null ? null : undefined,
			weeklyNoteTemplate: nextFolder === null ? null : undefined,
			monthlyNoteTemplate: nextFolder === null ? null : undefined,
			quarterlyNoteTemplate: nextFolder === null ? null : undefined,
		},
	});
}

export async function setAutoUpdateLastCheckedAt(timestamp: number | null): Promise<void> {
	const store = await getSettingsStore();
	if (typeof timestamp !== "number" || !Number.isFinite(timestamp) || timestamp <= 0) {
		await store.delete(INTERNAL_SETTING_KEYS.autoUpdateLastCheckedAt);
	} else {
		await store.set(INTERNAL_SETTING_KEYS.autoUpdateLastCheckedAt, Math.floor(timestamp));
	}
	await saveSettingsStore(store);
}

export async function getRecentFiles(): Promise<RecentFile[]> {
	const store = await getSettingsStore();
	const raw = await store.get<unknown>(INTERNAL_SETTING_KEYS.recentFiles);
	return isRecentFileArray(raw) ? raw : [];
}

export async function addRecentFile(path: string, spacePath: string): Promise<void> {
	const store = await getSettingsStore();
	const raw = await store.get<unknown>(INTERNAL_SETTING_KEYS.recentFiles);
	const recent = isRecentFileArray(raw) ? raw : [];
	const filtered = recent.filter((r) => r.path !== path || r.spacePath !== spacePath);
	const next: RecentFile[] = [{ path, spacePath, openedAt: Date.now() }, ...filtered].slice(0, 20);
	await store.set(INTERNAL_SETTING_KEYS.recentFiles, next);
	await saveSettingsStore(store);
}

export async function updateRecentFilesForPathChange(
	change:
		| {
				kind: "remove";
				spacePath: string;
				path: string;
				recursive: boolean;
		  }
		| {
				kind: "rename";
				spacePath: string;
				fromPath: string;
				toPath: string;
				recursive: boolean;
		  },
): Promise<void> {
	const target = change.kind === "remove" ? change.path : change.fromPath;
	if (!target) return;
	const store = await getSettingsStore();
	const raw = await store.get<unknown>(INTERNAL_SETTING_KEYS.recentFiles);
	const recent = isRecentFileArray(raw) ? raw : [];
	const matches = (file: RecentFile) =>
		file.spacePath === change.spacePath &&
		(file.path === target || (change.recursive && file.path.startsWith(`${target}/`)));
	const next =
		change.kind === "remove"
			? recent.filter((file) => !matches(file))
			: recent.map((file) =>
					matches(file)
						? {
								...file,
								path: `${change.toPath}${file.path.slice(target.length)}`,
							}
						: file,
				);
	if (next.every((file, index) => file === recent[index])) return;
	await store.set(INTERNAL_SETTING_KEYS.recentFiles, next);
	await saveSettingsStore(store);
}
