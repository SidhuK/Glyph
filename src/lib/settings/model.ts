import type { AppLanguage } from "../../i18n/locales";
import type { ConnectionsGraphOptions } from "../connectionsGraphOptions";
import type { CustomTheme } from "../customThemes";
import type { DateDisplayFormat } from "../dateDisplayFormat";
import type { EditorViewMode } from "../editorMode";
import type { HeadingPaletteId } from "../headingPalettes";
import type { Shortcut } from "../shortcuts";
import type { ShortcutActionId } from "../shortcuts/registry";
import type { AiAssistantMode } from "../tauri";
import type { UiDarkThemeId, UiLightThemeId } from "../uiThemes";
import type { AppleCalendarSettings } from "./appleCalendar";
import type { FolioVisibility } from "./folioVisibility";

export type ReleaseChannel = "stable" | "alpha";
export type FileTreeSortMode =
	| "name-asc"
	| "name-desc"
	| "modified-desc"
	| "modified-asc"
	| "created-desc"
	| "created-asc";
export type ThemeMode = "system" | "light" | "dark";
export type AutoUpdateCheckInterval = "3h";
export type AttachmentStorageMode =
	| "space-root"
	| "specific-folder"
	| "note-folder"
	| "note-subfolder";
export type UiCornerRadiusStyle = "default" | "sharp" | "round";
export type UiWindowFrame = "frame" | "frameless";
export type UiFontFamily = string;
export type UiFontSize = number;
export type EditorWidthMode = "compact" | "comfortable" | "wide";
export type FocusMode = "off" | "paragraph" | "sentence";

const SIDEBAR_VISIBILITY_KEYS = [
	"agent",
	"newNote",
	"newCanvas",
	"inbox",
	"allNotes",
	"archive",
	"databases",
	"tasks",
	"connections",
	"calendar",
	"search",
	"periodNotes",
	"quickNote",
	"templates",
	"gitSync",
] as const;

export type SidebarVisibilityKey = (typeof SIDEBAR_VISIBILITY_KEYS)[number];

export type SidebarVisibility = {
	[Key in SidebarVisibilityKey]: boolean;
};

export type SidebarOrder = readonly SidebarVisibilityKey[];

export const DEFAULT_SIDEBAR_ORDER: SidebarOrder = [
	"agent",
	"newNote",
	"newCanvas",
	"inbox",
	"allNotes",
	"databases",
	"tasks",
	"connections",
	"calendar",
	"search",
	"quickNote",
	"templates",
	"gitSync",
	"archive",
	"periodNotes",
];

export const DEFAULT_SIDEBAR_VISIBILITY = {
	agent: true,
	newNote: true,
	newCanvas: true,
	inbox: false,
	allNotes: true,
	archive: false,
	databases: true,
	tasks: true,
	connections: true,
	calendar: true,
	search: false,
	periodNotes: false,
	quickNote: false,
	templates: false,
	gitSync: false,
} satisfies SidebarVisibility;

export function isRecord(value: unknown): value is Record<string, unknown> {
	return typeof value === "object" && value !== null && !Array.isArray(value);
}

export function normalizeSidebarVisibility(value: unknown): SidebarVisibility {
	const record = isRecord(value) ? value : {};
	const read = (key: SidebarVisibilityKey): boolean => {
		const current = record[key];
		return typeof current === "boolean" ? current : DEFAULT_SIDEBAR_VISIBILITY[key];
	};
	return {
		agent: read("agent"),
		newNote: read("newNote"),
		newCanvas: read("newCanvas"),
		inbox: read("inbox"),
		allNotes: read("allNotes"),
		archive: read("archive"),
		databases: read("databases"),
		tasks: read("tasks"),
		connections: read("connections"),
		calendar: read("calendar"),
		search: read("search"),
		periodNotes: read("periodNotes"),
		quickNote: read("quickNote"),
		templates: read("templates"),
		gitSync: read("gitSync"),
	};
}

const SIDEBAR_VISIBILITY_KEY_SET = new Set<string>(SIDEBAR_VISIBILITY_KEYS);

function isSidebarVisibilityKey(value: unknown): value is SidebarVisibilityKey {
	return typeof value === "string" && SIDEBAR_VISIBILITY_KEY_SET.has(value);
}

export function normalizeSidebarOrder(value: unknown): SidebarOrder {
	const seen = new Set<SidebarVisibilityKey>();
	const order: SidebarVisibilityKey[] = [];
	const input = Array.isArray(value) ? value : [];
	for (const key of input) {
		if (!isSidebarVisibilityKey(key) || seen.has(key)) continue;
		seen.add(key);
		order.push(key);
	}
	for (const key of DEFAULT_SIDEBAR_ORDER) {
		if (seen.has(key)) continue;
		seen.add(key);
		order.push(key);
	}
	return order;
}

export type SidebarCalendarLayout = "month" | "week";
export type SidebarCalendarDayClick = "open" | "select";

export interface SidebarCalendarSettings {
	layout: SidebarCalendarLayout;
	showDaySummary: boolean;
	dayClick: SidebarCalendarDayClick;
	collapsed: boolean;
}

export const DEFAULT_SIDEBAR_CALENDAR: SidebarCalendarSettings = {
	layout: "week",
	showDaySummary: true,
	dayClick: "open",
	collapsed: false,
};

/** Invalid or missing fields fall back to their defaults one by one. */
export function normalizeSidebarCalendar(value: unknown): SidebarCalendarSettings {
	const record = isRecord(value) ? value : {};
	const { layout, showDaySummary, dayClick, collapsed } = record;
	return {
		layout: layout === "month" || layout === "week" ? layout : DEFAULT_SIDEBAR_CALENDAR.layout,
		showDaySummary:
			typeof showDaySummary === "boolean"
				? showDaySummary
				: DEFAULT_SIDEBAR_CALENDAR.showDaySummary,
		dayClick:
			dayClick === "open" || dayClick === "select" ? dayClick : DEFAULT_SIDEBAR_CALENDAR.dayClick,
		collapsed: typeof collapsed === "boolean" ? collapsed : DEFAULT_SIDEBAR_CALENDAR.collapsed,
	};
}

export interface QuickNotesSettings {
	folder: string;
}

export interface NoteCreationSettings {
	defaultFolder: string | null;
}

export interface EditorSettings {
	showCollapsibleHeadings: boolean;
	showCollapsibleLists: boolean;
	showFrontmatterInEditor: boolean;
	showHeadingPrefixes: boolean;
	colorfulHeadings: boolean;
	headingPaletteId: HeadingPaletteId;
	beautifulTags: boolean;
	editorWidthMode: EditorWidthMode;
	defaultEditorMode: EditorViewMode;
	attachmentStorageMode: AttachmentStorageMode;
	attachmentFolder: string | null;
	enablePeopleMentionsAsTags: boolean;
	rawMarkdownVimMode: boolean;
	rawMarkdownLivePreview: boolean;
	spellCheck: boolean;
	showFormatBar: boolean;
	zenMode: boolean;
	focusMode: FocusMode;
}

export interface ShortcutSettings {
	version: 1;
	bindings: Partial<Record<ShortcutActionId, Shortcut | null>>;
}

export type ShortcutBindings = ShortcutSettings["bindings"];
export type EffectiveShortcutBindings = Record<ShortcutActionId, Shortcut | null>;

export interface RecentFile {
	path: string;
	spacePath: string;
	openedAt: number;
}

export interface AppSettings {
	currentSpacePath: string | null;
	recentSpaces: string[];
	recentFiles: RecentFile[];
	ui: {
		aiEnabled: boolean;
		language: AppLanguage;
		theme: ThemeMode;
		autoUpdateCheckInterval: AutoUpdateCheckInterval;
		releaseChannel: ReleaseChannel;
		lightThemeId: UiLightThemeId;
		darkThemeId: UiDarkThemeId;
		customThemes: CustomTheme[];
		fontFamily: UiFontFamily;
		editorFontFamily: UiFontFamily;
		headingFontEnabled: boolean;
		headingFontFamily: UiFontFamily;
		monoFontFamily: UiFontFamily;
		fontSize: UiFontSize;
		editorFontSize: UiFontSize;
		appIcon: "default" | "blue-star" | "blue-glyph" | "confetti-star" | "blueprint";
		translucentApp: boolean;
		cornerRadiusStyle: UiCornerRadiusStyle;
		windowFrame: UiWindowFrame;
		showToc: boolean;
		showFileTreeFolderCounts: boolean;
		showNonMarkdownFiles: boolean;
		fileTreeSortMode: FileTreeSortMode;
		sidebarFolderTabs: string[];
		folioMode: boolean;
		folioSortMode: FileTreeSortMode;
		folioVisibility: FolioVisibility;
		showTaskProgressRings: boolean;
		folioNotesWidth: number;
		noteSidePeek: boolean;
		developerMode: boolean;
		diagnosticLogging: boolean;
		resumeLastSession: boolean;
		communityInvite: boolean;
		aiAssistantMode: AiAssistantMode;
		dateDisplayFormat: DateDisplayFormat;
		sidebarVisibility: SidebarVisibility;
		sidebarOrder: SidebarOrder;
		sidebarCalendar: SidebarCalendarSettings;
	};
	dailyNotes: {
		folder: string | null;
		weeklyNotes: boolean;
		monthlyNotes: boolean;
		quarterlyNotes: boolean;
	};
	quickNotes: QuickNotesSettings;
	archive: { enabled: boolean };
	noteCreation: NoteCreationSettings;
	tasks: { excludedFolders: string[] };
	appleCalendar: AppleCalendarSettings;
	templates: {
		folder: string | null;
		dailyNoteTemplate: string | null;
		weeklyNoteTemplate: string | null;
		monthlyNoteTemplate: string | null;
		quarterlyNoteTemplate: string | null;
	};
	shortcuts: ShortcutSettings;
	editor: EditorSettings;
	connectionsGraph: ConnectionsGraphOptions;
}

export interface SpaceScopedSettings {
	dailyNotesFolder?: string | null;
	dailyNotesWeeklyNotes?: boolean;
	dailyNotesMonthlyNotes?: boolean;
	dailyNotesQuarterlyNotes?: boolean;
	quickNotesFolder?: string;
	archiveEnabled?: boolean;
	showNonMarkdownFiles?: boolean;
	noteCreationDefaultFolder?: string | null;
	tasksExcludedFolders?: string[];
	appleCalendar?: AppleCalendarSettings;
	templatesFolder?: string | null;
	templatesDailyNoteTemplate?: string | null;
	templatesWeeklyNoteTemplate?: string | null;
	templatesMonthlyNoteTemplate?: string | null;
	templatesQuarterlyNoteTemplate?: string | null;
	attachmentStorageMode?: AttachmentStorageMode;
	attachmentFolder?: string | null;
	sidebarFolderTabs?: string[];
	connectionsGraph?: ConnectionsGraphOptions;
}

export type SpaceScopedSettingsMap = Record<string, SpaceScopedSettings>;

interface SettingsChangeSections {
	ui: AppSettings["ui"];
	dailyNotes: AppSettings["dailyNotes"];
	quickNotes: AppSettings["quickNotes"];
	archive: AppSettings["archive"];
	noteCreation: AppSettings["noteCreation"];
	tasks: AppSettings["tasks"];
	appleCalendar: AppSettings["appleCalendar"];
	templates: AppSettings["templates"];
	editor: AppSettings["editor"];
	connectionsGraph: AppSettings["connectionsGraph"];
	shortcuts: Pick<ShortcutSettings, "bindings">;
}

type SettingsChanges = {
	[Section in keyof SettingsChangeSections]?: Partial<SettingsChangeSections[Section]>;
};

export type SettingsUpdatedPayload = SettingsChanges & {
	spacePath?: string;
};
