import { i18n } from "../../i18n";
import { LANGUAGE_OPTIONS } from "../../i18n/locales";
import { customThemeOptions } from "../../lib/customThemes";
import { FILE_TREE_SORT_MODES, fileTreeSortLabel } from "../../lib/fileTreeSort";
import { HEADING_PALETTE_OPTIONS } from "../../lib/headingPalettes";
import {
	type AppSettings,
	DATE_DISPLAY_FORMAT_OPTIONS,
	DURABLE_SETTINGS,
	MAX_EDITOR_FONT_SIZE,
	MAX_UI_FONT_SIZE,
	MIN_EDITOR_FONT_SIZE,
	MIN_UI_FONT_SIZE,
	SPACE_SETTINGS,
	loadSettings,
	setTemplatesFolder,
	writeSpaceSetting,
} from "../../lib/settings";
import type {
	ApplicationSettingDefinition,
	SpaceSettingDefinition,
} from "../../lib/settings/definitions";
import { invoke } from "../../lib/tauri";
import { DARK_THEME_OPTIONS, LIGHT_THEME_OPTIONS, type UiThemeOption } from "../../lib/uiThemes";
import { warnAboutUnreadableNotes } from "../../lib/unreadableNotes";
import type { SettingsTab } from "../settings/settingsConfig";
import { SETTINGS_SEARCH_ENTRIES } from "../settings/settingsSearch";

type PaletteSettingValue = string | number | boolean | null;

export type PaletteSettingControl = "toggle" | "choice" | "number" | "text" | "path" | "action";

export interface PaletteSettingOption {
	value: string | number;
	label: string | (() => string);
}

export function paletteSettingOptionLabel(option: PaletteSettingOption): string {
	return typeof option.label === "function" ? option.label() : option.label;
}

export interface PaletteSettingDefinition {
	id: string;
	tab: SettingsTab;
	scope: "application" | "space";
	control: PaletteSettingControl;
	min?: number;
	max?: number;
	/** Static choices, or choices that depend on loaded settings (e.g. installed custom themes). */
	options?:
		| readonly PaletteSettingOption[]
		| ((settings: AppSettings | undefined) => readonly PaletteSettingOption[]);
	read: (settings: AppSettings) => PaletteSettingValue;
	write: (value: PaletteSettingValue, spacePath: string | null) => Promise<void>;
}

export function paletteSettingOptions(
	definition: PaletteSettingDefinition,
	settings: AppSettings | undefined,
): readonly PaletteSettingOption[] {
	const { options } = definition;
	return typeof options === "function" ? options(settings) : (options ?? []);
}

type EditablePaletteSettingDefinition = Omit<PaletteSettingDefinition, "tab">;
type SettingBinding = Pick<EditablePaletteSettingDefinition, "id" | "scope" | "read" | "write">;

function invalidValue(): never {
	throw new Error(i18n.t("shell:commandPalette.invalidSettingValue"));
}

function searchableId<Value>(
	definition: ApplicationSettingDefinition<Value> | SpaceSettingDefinition<Value>,
): string {
	if (definition.discovery.kind === "search") return definition.discovery.id;
	throw new Error(`Palette setting is hidden: ${definition.discovery.reason}`);
}

function bindApplicationSetting<Value extends PaletteSettingValue>(
	definition: ApplicationSettingDefinition<Value>,
): SettingBinding {
	return {
		id: searchableId(definition),
		scope: "application",
		read: definition.read,
		write: async (value) => {
			const result = definition.parse(value);
			if (!result.ok) invalidValue();
			await definition.write(result.value);
		},
	};
}

function bindSpaceSetting<Value extends PaletteSettingValue>(
	definition: SpaceSettingDefinition<Value>,
): SettingBinding {
	return {
		id: searchableId(definition),
		scope: "space",
		read: definition.read,
		write: async (value, spacePath) => {
			const result = definition.parse(value);
			if (!result.ok) invalidValue();
			await writeSpaceSetting(definition, result.value, { spacePath });
		},
	};
}

/** Built-in presets followed by the user's installed custom themes. */
function themeChoiceOptions(
	builtIns: readonly UiThemeOption<string>[],
	settings: AppSettings | undefined,
): PaletteSettingOption[] {
	return [...builtIns, ...customThemeOptions(settings?.ui.customThemes ?? [])].map(
		({ id, label }) => ({ value: id, label }),
	);
}

const fileTreeSortOptions = FILE_TREE_SORT_MODES.map((mode) => ({
	value: mode,
	label: () => fileTreeSortLabel(mode),
}));

const editableDefinitions: readonly EditablePaletteSettingDefinition[] = [
	{
		...bindApplicationSetting(DURABLE_SETTINGS.language),
		control: "choice",
		options: LANGUAGE_OPTIONS.map(({ id, nativeLabel }) => ({
			value: id,
			label: nativeLabel,
		})),
	},
	{
		...bindApplicationSetting(DURABLE_SETTINGS.dateDisplayFormat),
		control: "choice",
		options: DATE_DISPLAY_FORMAT_OPTIONS,
	},
	{
		...bindApplicationSetting(DURABLE_SETTINGS.resumeLastSession),
		control: "toggle",
	},
	{
		...bindApplicationSetting(DURABLE_SETTINGS.theme),
		control: "choice",
		options: (["system", "light", "dark"] as const).map((mode) => ({
			value: mode,
			label: () => i18n.t(`settings.appearance:theme.modes.${mode}.label`),
		})),
	},
	{
		...bindApplicationSetting(DURABLE_SETTINGS.lightThemeId),
		control: "choice",
		options: (settings) => themeChoiceOptions(LIGHT_THEME_OPTIONS, settings),
	},
	{
		...bindApplicationSetting(DURABLE_SETTINGS.darkThemeId),
		control: "choice",
		options: (settings) => themeChoiceOptions(DARK_THEME_OPTIONS, settings),
	},
	{
		...bindApplicationSetting(DURABLE_SETTINGS.translucentApp),
		control: "toggle",
	},
	{
		...bindApplicationSetting(DURABLE_SETTINGS.windowFrame),
		control: "choice",
		options: (["frameless", "frame"] as const).map((frame) => ({
			value: frame,
			label: () => i18n.t(`settings.appearance:layout.windowFrame.options.${frame}.label`),
		})),
	},
	{
		...bindApplicationSetting(DURABLE_SETTINGS.fontFamily),
		control: "text",
	},
	{
		...bindApplicationSetting(DURABLE_SETTINGS.editorFontFamily),
		control: "text",
	},
	{
		...bindApplicationSetting(DURABLE_SETTINGS.headingFontEnabled),
		control: "toggle",
	},
	{
		...bindApplicationSetting(DURABLE_SETTINGS.headingFontFamily),
		control: "text",
	},
	{
		...bindApplicationSetting(DURABLE_SETTINGS.monoFontFamily),
		control: "text",
	},
	{
		...bindApplicationSetting(DURABLE_SETTINGS.fontSize),
		control: "number",
		min: MIN_UI_FONT_SIZE,
		max: MAX_UI_FONT_SIZE,
	},
	{
		...bindApplicationSetting(DURABLE_SETTINGS.editorFontSize),
		control: "number",
		min: MIN_EDITOR_FONT_SIZE,
		max: MAX_EDITOR_FONT_SIZE,
	},
	{
		...bindApplicationSetting(DURABLE_SETTINGS.aiEnabled),
		control: "toggle",
	},
	{
		...bindApplicationSetting(DURABLE_SETTINGS.aiAssistantMode),
		control: "choice",
		options: [
			{ value: "chat", label: "Chat" },
			{ value: "create", label: "Create" },
		],
	},
	{
		...bindSpaceSetting(SPACE_SETTINGS.archiveEnabled),
		control: "toggle",
	},
	{
		...bindSpaceSetting(SPACE_SETTINGS.showNonMarkdownFiles),
		control: "toggle",
	},
	{
		...bindSpaceSetting(SPACE_SETTINGS.dailyNotesFolder),
		control: "path",
	},
	{
		...bindSpaceSetting(SPACE_SETTINGS.dailyNotesWeeklyNotes),
		control: "toggle",
	},
	{
		...bindSpaceSetting(SPACE_SETTINGS.dailyNotesMonthlyNotes),
		control: "toggle",
	},
	{
		...bindSpaceSetting(SPACE_SETTINGS.dailyNotesQuarterlyNotes),
		control: "toggle",
	},
	{
		...bindSpaceSetting(SPACE_SETTINGS.quickNotesFolder),
		control: "path",
	},
	{
		...bindSpaceSetting(SPACE_SETTINGS.attachmentStorageMode),
		control: "choice",
		options: [
			{ value: "space-root", label: "Space root" },
			{ value: "specific-folder", label: "Specific folder" },
			{ value: "note-folder", label: "Note folder" },
			{ value: "note-subfolder", label: "Note subfolder" },
		],
	},
	{
		id: "space-template-folder",
		scope: "space",
		control: "path",
		read: (settings) => settings.templates.folder,
		write: (value, spacePath) => {
			if (typeof value !== "string" && value !== null) invalidValue();
			return setTemplatesFolder(value, { spacePath });
		},
	},
	{
		id: "space-search-index-status",
		scope: "space",
		control: "action",
		read: () => null,
		write: async () => {
			const { unreadable } = await invoke("index_rebuild");
			warnAboutUnreadableNotes(unreadable);
		},
	},
	{
		...bindApplicationSetting(DURABLE_SETTINGS.showToc),
		control: "toggle",
	},
	{
		...bindApplicationSetting(DURABLE_SETTINGS.editorShowFrontmatterInEditor),
		control: "toggle",
	},
	{
		...bindApplicationSetting(DURABLE_SETTINGS.editorShowHeadingPrefixes),
		control: "toggle",
	},
	{
		...bindApplicationSetting(DURABLE_SETTINGS.editorColorfulHeadings),
		control: "toggle",
	},
	{
		...bindApplicationSetting(DURABLE_SETTINGS.editorHeadingPaletteId),
		control: "choice",
		options: HEADING_PALETTE_OPTIONS.map(({ id }) => ({
			value: id,
			label: () => i18n.t(`settings.general:editor.colorfulHeadings.palette.options.${id}`),
		})),
	},
	{
		...bindApplicationSetting(DURABLE_SETTINGS.editorBeautifulTags),
		control: "toggle",
	},
	{
		...bindApplicationSetting(DURABLE_SETTINGS.editorWidthMode),
		control: "choice",
		options: [
			{ value: "compact", label: "Compact" },
			{ value: "comfortable", label: "Comfortable" },
			{ value: "wide", label: "Wide" },
		],
	},
	{
		...bindApplicationSetting(DURABLE_SETTINGS.editorShowCollapsibleHeadings),
		control: "toggle",
	},
	{
		...bindApplicationSetting(DURABLE_SETTINGS.editorShowCollapsibleLists),
		control: "toggle",
	},
	{
		...bindApplicationSetting(DURABLE_SETTINGS.editorSpellCheck),
		control: "toggle",
	},
	{
		...bindApplicationSetting(DURABLE_SETTINGS.editorDefaultEditorMode),
		control: "choice",
		options: [
			{
				value: "rich",
				label: () => i18n.t("settings.general:editor.defaultEditorMode.options.rich"),
			},
			{
				value: "preview",
				label: () => i18n.t("settings.general:editor.defaultEditorMode.options.preview"),
			},
			{
				value: "plain",
				label: () => i18n.t("settings.general:editor.defaultEditorMode.options.plain"),
			},
		],
	},
	{
		...bindApplicationSetting(DURABLE_SETTINGS.editorRawMarkdownVimMode),
		control: "toggle",
	},
	{
		...bindApplicationSetting(DURABLE_SETTINGS.editorShowFormatBar),
		control: "toggle",
	},
	{
		...bindApplicationSetting(DURABLE_SETTINGS.editorZenMode),
		control: "toggle",
	},
	{
		...bindApplicationSetting(DURABLE_SETTINGS.editorFocusMode),
		control: "choice",
		options: [
			{
				value: "off",
				label: () => i18n.t("settings.general:editor.focusMode.options.off"),
			},
			{
				value: "paragraph",
				label: () => i18n.t("settings.general:editor.focusMode.options.paragraph"),
			},
			{
				value: "sentence",
				label: () => i18n.t("settings.general:editor.focusMode.options.sentence"),
			},
		],
	},
	{
		...bindApplicationSetting(DURABLE_SETTINGS.folioMode),
		control: "toggle",
	},
	{
		...bindApplicationSetting(DURABLE_SETTINGS.folioSortMode),
		control: "choice",
		options: fileTreeSortOptions,
	},
	{
		...bindApplicationSetting(DURABLE_SETTINGS.showTaskProgressRings),
		control: "toggle",
	},
	{
		...bindApplicationSetting(DURABLE_SETTINGS.noteSidePeek),
		control: "toggle",
	},
	{
		...bindApplicationSetting(DURABLE_SETTINGS.showFileTreeFolderCounts),
		control: "toggle",
	},
	{
		...bindApplicationSetting(DURABLE_SETTINGS.fileTreeSortMode),
		control: "choice",
		options: fileTreeSortOptions,
	},
	{
		id: searchableId(DURABLE_SETTINGS.editorEnablePeopleMentionsAsTags),
		scope: "application",
		control: "toggle",
		read: DURABLE_SETTINGS.editorEnablePeopleMentionsAsTags.read,
		write: async (value, spacePath) => {
			const result = DURABLE_SETTINGS.editorEnablePeopleMentionsAsTags.parse(value);
			if (!result.ok) invalidValue();
			const previous = (await loadSettings({ spacePath })).editor.enablePeopleMentionsAsTags;
			try {
				await invoke("index_set_people_mentions_as_tags_enabled", {
					enabled: result.value,
				});
				if (spacePath) await invoke("index_rebuild");
				await DURABLE_SETTINGS.editorEnablePeopleMentionsAsTags.write(result.value);
			} catch (cause) {
				await invoke("index_set_people_mentions_as_tags_enabled", {
					enabled: previous,
				}).catch(() => undefined);
				if (spacePath) {
					await invoke("index_rebuild").catch(() => undefined);
				}
				throw cause;
			}
		},
	},
	{
		id: "about-alpha-releases",
		scope: "application",
		control: "toggle",
		read: (settings) => settings.ui.releaseChannel === "alpha",
		write: async (value) => {
			if (typeof value !== "boolean") invalidValue();
			await DURABLE_SETTINGS.releaseChannel.write(value ? "alpha" : "stable");
		},
	},
];

const settingsTabById = new Map(SETTINGS_SEARCH_ENTRIES.map(({ id, tab }) => [id, tab]));

export const PALETTE_SETTINGS_REGISTRY: readonly PaletteSettingDefinition[] =
	editableDefinitions.map((definition) => {
		const tab = settingsTabById.get(definition.id);
		if (!tab) throw new Error(`Missing settings search entry: ${definition.id}`);
		return { ...definition, tab };
	});

export const PALETTE_SETTING_BY_ID = new Map(
	PALETTE_SETTINGS_REGISTRY.map((definition) => [definition.id, definition]),
);
