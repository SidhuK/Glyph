import { getCurrentWindow } from "@tauri-apps/api/window";
import {
	type Dispatch,
	type ReactNode,
	type SetStateAction,
	createContext,
	useCallback,
	useContext,
	useEffect,
	useMemo,
	useReducer,
	useRef,
} from "react";
import { DEFAULT_FOLIO_SCOPE, type FolioScope } from "../components/folio/folioScopes";
import type { SettingsTab } from "../components/settings/settingsConfig";
import {
	DEFAULT_DATE_DISPLAY_FORMAT,
	type DateDisplayFormat,
	isDateDisplayFormat,
} from "../lib/dateDisplayFormat";
import {
	DEFAULT_PERIOD_NOTES_ENABLED,
	EMPTY_PERIOD_NOTE_TEMPLATES,
	type OptionalPeriodKind,
	type PeriodKind,
	type PeriodNoteTemplatePaths,
	type PeriodNotesEnabled,
	periodNoteTemplatesFromSettings,
	periodNotesEnabledFromSettings,
} from "../lib/periodNotes";
import {
	type AiAssistantMode,
	type AppSettings,
	loadSettings,
	reloadFromDisk,
	reloadFromDiskIfStale,
} from "../lib/settings";
import {
	DEFAULT_FOLIO_NOTES_WIDTH,
	DEFAULT_FILE_TREE_SORT_MODE,
	DURABLE_SETTINGS,
	normalizeFolioNotesWidth,
} from "../lib/settings/definitions";
import {
	DEFAULT_SIDEBAR_CALENDAR,
	DEFAULT_SIDEBAR_ORDER,
	DEFAULT_SIDEBAR_VISIBILITY,
	type FileTreeSortMode,
	type SidebarCalendarSettings,
	type SidebarOrder,
	type SidebarVisibility,
	normalizeSidebarCalendar,
	normalizeSidebarOrder,
	normalizeSidebarVisibility,
} from "../lib/settings/model";
import { useTauriEvent } from "../lib/tauriEvents";
import { useSpace } from "./SpaceContext";

interface UILayoutContextValue {
	sidebarCollapsed: boolean;
	setSidebarCollapsed: (collapsed: boolean) => void;
	sidebarWidth: number;
	setSidebarWidth: (width: number) => void;
	paletteOpen: boolean;
	setPaletteOpen: (open: boolean) => void;
	openMarkdownTabs: string[];
	setOpenMarkdownTabs: Dispatch<SetStateAction<string[]>>;
	activeMarkdownTabPath: string | null;
	setActiveMarkdownTabPath: (path: string | null) => void;
	dailyNotesFolder: string | null;
	defaultNewNoteFolder: string | null;
	archiveEnabled: boolean;
	templateFolder: string | null;
	periodNoteTemplates: PeriodNoteTemplatePaths;
	periodNotesEnabled: PeriodNotesEnabled;
	sidebarVisibility: SidebarVisibility;
	sidebarOrder: SidebarOrder;
	sidebarCalendar: SidebarCalendarSettings;
	/** Merges `patch` into the current value and persists it; rejects when the write fails. */
	setSidebarCalendar: (patch: Partial<SidebarCalendarSettings>) => Promise<void>;
	/**
	 * The space whose folder and template settings
	 * period note templates currently describe. Hydration is async, so after a
	 * space switch those values lag until this matches the new space path.
	 */
	settingsSpacePath: string | null;
	showToc: boolean;
	setShowToc: (show: boolean) => void;
	zenMode: boolean;
	folioMode: boolean;
	setFolioMode: (enabled: boolean) => void;
	folioScope: FolioScope;
	setFolioScope: (scope: FolioScope) => void;
	folioSortMode: FileTreeSortMode;
	setFolioSortMode: (sortMode: FileTreeSortMode) => void;
	folioNotesWidth: number;
	setFolioNotesWidth: (width: number) => void;
	commitFolioNotesWidth: (width: number) => void;
	settingsOpen: boolean;
	settingsTab: SettingsTab;
	openSettings: (tab?: SettingsTab) => void;
	closeSettings: () => void;
	setSettingsTab: (tab: SettingsTab) => void;
}

interface AISidebarContextValue {
	aiEnabled: boolean;
	aiPanelOpen: boolean;
	setAiPanelOpen: Dispatch<SetStateAction<boolean>>;
	aiAssistantMode: AiAssistantMode;
	setAiAssistantMode: (mode: AiAssistantMode) => void;
}

const UILayoutContext = createContext<UILayoutContextValue | null>(null);
const AISidebarContext = createContext<AISidebarContextValue | null>(null);
const DateDisplayFormatContext = createContext<DateDisplayFormat>(DEFAULT_DATE_DISPLAY_FORMAT);

type UIState = {
	sidebarCollapsed: boolean;
	sidebarWidth: number;
	paletteOpen: boolean;
	openMarkdownTabs: string[];
	activeMarkdownTabPath: string | null;
	dailyNotesFolder: string | null;
	defaultNewNoteFolder: string | null;
	archiveEnabled: boolean;
	templateFolder: string | null;
	periodNoteTemplates: PeriodNoteTemplatePaths;
	periodNotesEnabled: PeriodNotesEnabled;
	sidebarVisibility: SidebarVisibility;
	sidebarOrder: SidebarOrder;
	sidebarCalendar: SidebarCalendarSettings;
	settingsSpacePath: string | null;
	showToc: boolean;
	zenMode: boolean;
	folioMode: boolean;
	folioScope: FolioScope;
	folioSortMode: FileTreeSortMode;
	folioNotesWidth: number;
	settingsOpen: boolean;
	settingsTab: SettingsTab;
	aiEnabled: boolean;
	aiPanelOpen: boolean;
	aiAssistantMode: AiAssistantMode;
	dateDisplayFormat: DateDisplayFormat;
};

type UIAction =
	| { type: "setSidebarCollapsed"; value: boolean }
	| { type: "setSidebarWidth"; value: number }
	| { type: "setPaletteOpen"; value: boolean }
	| { type: "setOpenMarkdownTabs"; value: SetStateAction<string[]> }
	| { type: "setActiveMarkdownTabPath"; value: string | null }
	| { type: "setDailyNotesFolder"; value: string | null }
	| { type: "setArchiveEnabled"; value: boolean }
	| { type: "setDefaultNewNoteFolder"; value: string | null }
	| { type: "setTemplateFolder"; value: string | null }
	| {
			type: "setPeriodNoteEnabled";
			kind: OptionalPeriodKind;
			value: boolean;
	  }
	| {
			type: "setPeriodNoteTemplate";
			kind: PeriodKind;
			value: string | null;
	  }
	| { type: "setShowToc"; value: boolean }
	| { type: "setZenMode"; value: boolean }
	| { type: "setFolioMode"; value: boolean }
	| { type: "setFolioScope"; value: FolioScope }
	| { type: "setFolioSortMode"; value: FileTreeSortMode }
	| { type: "setFolioNotesWidth"; value: number }
	| { type: "setAiEnabled"; value: boolean }
	| { type: "setAiPanelOpen"; value: SetStateAction<boolean> }
	| { type: "setAiAssistantMode"; value: AiAssistantMode }
	| { type: "setDateDisplayFormat"; value: DateDisplayFormat }
	| { type: "setSidebarVisibility"; value: SidebarVisibility }
	| { type: "setSidebarOrder"; value: SidebarOrder }
	| { type: "setSidebarCalendar"; value: SidebarCalendarSettings }
	| { type: "openSettings"; tab?: SettingsTab }
	| { type: "closeSettings" }
	| { type: "setSettingsTab"; value: SettingsTab }
	| { type: "onSpacePathChanged"; hasSpace: boolean }
	| {
			type: "hydrateSettings";
			spacePath: string | null;
			aiEnabled: boolean;
			aiAssistantMode: AiAssistantMode;
			dailyNotesFolder: string | null;
			defaultNewNoteFolder: string | null;
			archiveEnabled: boolean;
			templateFolder: string | null;
			periodNoteTemplates: PeriodNoteTemplatePaths;
			periodNotesEnabled: PeriodNotesEnabled;
			sidebarVisibility: SidebarVisibility;
			sidebarOrder: SidebarOrder;
			sidebarCalendar: SidebarCalendarSettings;
			showToc: boolean;
			zenMode: boolean;
			folioMode: boolean;
			folioSortMode: FileTreeSortMode;
			folioNotesWidth: number;
			dateDisplayFormat: DateDisplayFormat;
	  }
	| {
			type: "hydrateSpaceSettings";
			spacePath: string;
			dailyNotesFolder: string | null;
			defaultNewNoteFolder: string | null;
			archiveEnabled: boolean;
			templateFolder: string | null;
			periodNoteTemplates: PeriodNoteTemplatePaths;
			periodNotesEnabled: PeriodNotesEnabled;
	  };

const initialUIState: UIState = {
	sidebarCollapsed: true,
	sidebarWidth: 260,
	paletteOpen: false,
	openMarkdownTabs: [],
	activeMarkdownTabPath: null,
	dailyNotesFolder: null,
	defaultNewNoteFolder: null,
	archiveEnabled: false,
	templateFolder: null,
	periodNoteTemplates: EMPTY_PERIOD_NOTE_TEMPLATES,
	periodNotesEnabled: DEFAULT_PERIOD_NOTES_ENABLED,
	sidebarVisibility: DEFAULT_SIDEBAR_VISIBILITY,
	sidebarOrder: DEFAULT_SIDEBAR_ORDER,
	sidebarCalendar: DEFAULT_SIDEBAR_CALENDAR,
	settingsSpacePath: null,
	showToc: true,
	zenMode: false,
	folioMode: DURABLE_SETTINGS.folioMode.defaultValue,
	folioScope: DEFAULT_FOLIO_SCOPE,
	folioSortMode: DEFAULT_FILE_TREE_SORT_MODE,
	folioNotesWidth: DEFAULT_FOLIO_NOTES_WIDTH,
	settingsOpen: false,
	settingsTab: "general" as SettingsTab,
	aiEnabled: true,
	aiPanelOpen: false,
	aiAssistantMode: "create",
	dateDisplayFormat: DEFAULT_DATE_DISPLAY_FORMAT,
};

function uiReducer(state: UIState, action: UIAction): UIState {
	switch (action.type) {
		case "setSidebarCollapsed":
			return { ...state, sidebarCollapsed: action.value };
		case "setSidebarWidth":
			return { ...state, sidebarWidth: action.value };
		case "setPaletteOpen":
			return { ...state, paletteOpen: action.value };
		case "setOpenMarkdownTabs":
			return {
				...state,
				openMarkdownTabs:
					typeof action.value === "function" ? action.value(state.openMarkdownTabs) : action.value,
			};
		case "setActiveMarkdownTabPath":
			return { ...state, activeMarkdownTabPath: action.value };
		case "setDailyNotesFolder":
			return { ...state, dailyNotesFolder: action.value };
		case "setArchiveEnabled":
			return { ...state, archiveEnabled: action.value };
		case "setDefaultNewNoteFolder":
			return { ...state, defaultNewNoteFolder: action.value };
		case "setTemplateFolder":
			return { ...state, templateFolder: action.value };
		case "setPeriodNoteTemplate":
			return {
				...state,
				periodNoteTemplates: {
					...state.periodNoteTemplates,
					[action.kind]: action.value,
				},
			};
		case "setPeriodNoteEnabled":
			return {
				...state,
				periodNotesEnabled: {
					...state.periodNotesEnabled,
					[action.kind]: action.value,
				},
			};
		case "setShowToc":
			return { ...state, showToc: action.value };
		case "setZenMode":
			return { ...state, zenMode: action.value };
		case "setFolioMode":
			return {
				...state,
				folioMode: action.value,
				folioScope: action.value ? DEFAULT_FOLIO_SCOPE : state.folioScope,
			};
		case "setFolioScope":
			return { ...state, folioScope: action.value };
		case "setFolioSortMode":
			return { ...state, folioSortMode: action.value };
		case "setFolioNotesWidth":
			return { ...state, folioNotesWidth: normalizeFolioNotesWidth(action.value) };
		case "setAiEnabled":
			return {
				...state,
				aiEnabled: action.value,
				aiPanelOpen: action.value ? state.aiPanelOpen : false,
			};
		case "setAiPanelOpen":
			if (!state.aiEnabled) return { ...state, aiPanelOpen: false };
			return {
				...state,
				aiPanelOpen:
					typeof action.value === "function" ? action.value(state.aiPanelOpen) : action.value,
			};
		case "setAiAssistantMode":
			return { ...state, aiAssistantMode: action.value };
		case "setDateDisplayFormat":
			return { ...state, dateDisplayFormat: action.value };
		case "setSidebarVisibility":
			return { ...state, sidebarVisibility: action.value };
		case "setSidebarOrder":
			return { ...state, sidebarOrder: action.value };
		case "setSidebarCalendar":
			return { ...state, sidebarCalendar: action.value };
		case "openSettings":
			return {
				...state,
				settingsOpen: true,
				settingsTab: action.tab ?? state.settingsTab,
			};
		case "closeSettings":
			return { ...state, settingsOpen: false };
		case "setSettingsTab":
			return { ...state, settingsTab: action.value };
		case "onSpacePathChanged":
			if (action.hasSpace) {
				return state.sidebarCollapsed ? { ...state, sidebarCollapsed: false } : state;
			}
			return state.openMarkdownTabs.length > 0 || state.activeMarkdownTabPath !== null
				? { ...state, openMarkdownTabs: [], activeMarkdownTabPath: null }
				: state;
		case "hydrateSpaceSettings":
			return {
				...state,
				settingsSpacePath: action.spacePath,
				dailyNotesFolder: action.dailyNotesFolder,
				defaultNewNoteFolder: action.defaultNewNoteFolder,
				archiveEnabled: action.archiveEnabled,
				templateFolder: action.templateFolder,
				periodNoteTemplates: action.periodNoteTemplates,
				periodNotesEnabled: action.periodNotesEnabled,
			};
		case "hydrateSettings":
			return {
				...state,
				settingsSpacePath: action.spacePath,
				aiEnabled: action.aiEnabled,
				aiPanelOpen: action.aiEnabled ? state.aiPanelOpen : false,
				aiAssistantMode: action.aiAssistantMode,
				dailyNotesFolder: action.dailyNotesFolder,
				defaultNewNoteFolder: action.defaultNewNoteFolder,
				archiveEnabled: action.archiveEnabled,
				templateFolder: action.templateFolder,
				periodNoteTemplates: action.periodNoteTemplates,
				periodNotesEnabled: action.periodNotesEnabled,
				sidebarVisibility: action.sidebarVisibility,
				sidebarOrder: action.sidebarOrder,
				sidebarCalendar: action.sidebarCalendar,
				showToc: action.showToc,
				zenMode: action.zenMode,
				folioMode: action.folioMode,
				folioSortMode: action.folioSortMode,
				folioNotesWidth: action.folioNotesWidth,
				dateDisplayFormat: action.dateDisplayFormat,
			};
		default:
			return state;
	}
}

type HydrateSettingsAction = Extract<UIAction, { type: "hydrateSettings" }>;

function settingsHydration(spacePath: string | null, s: AppSettings): HydrateSettingsAction {
	return {
		type: "hydrateSettings",
		spacePath,
		aiEnabled: s.ui.aiEnabled,
		aiAssistantMode: s.ui.aiAssistantMode,
		dailyNotesFolder: s.dailyNotes?.folder ?? null,
		defaultNewNoteFolder: s.noteCreation.defaultFolder,
		archiveEnabled: s.archive.enabled,
		templateFolder: s.templates?.folder ?? null,
		periodNoteTemplates: periodNoteTemplatesFromSettings(s.templates),
		periodNotesEnabled: periodNotesEnabledFromSettings(s.dailyNotes),
		sidebarVisibility: s.ui.sidebarVisibility,
		sidebarOrder: s.ui.sidebarOrder,
		sidebarCalendar: s.ui.sidebarCalendar,
		showToc: s.ui.showToc,
		zenMode: s.editor.zenMode,
		folioMode: s.ui.folioMode,
		folioSortMode: s.ui.folioSortMode,
		folioNotesWidth: s.ui.folioNotesWidth,
		dateDisplayFormat: s.ui.dateDisplayFormat,
	};
}

function uiStateAtMount(spacePath: string | null, settings: AppSettings | null): UIState {
	const state = { ...initialUIState, sidebarCollapsed: !spacePath };
	return settings ? uiReducer(state, settingsHydration(spacePath, settings)) : state;
}

export function UIProvider({
	children,
	initialSettings,
}: {
	children: ReactNode;
	initialSettings: AppSettings | null;
}) {
	const { spacePath } = useSpace();
	const [state, dispatch] = useReducer(uiReducer, null, () =>
		uiStateAtMount(spacePath, initialSettings),
	);
	const spacePathRef = useRef(spacePath);
	const spacePathHydratedAtMountRef = useRef(spacePath);
	const hydratedAtMountRef = useRef(initialSettings !== null);
	const sidebarVisibilityRef = useRef(state.sidebarVisibility);
	const sidebarVisibilityRevisionRef = useRef(0);
	const sidebarOrderRef = useRef(state.sidebarOrder);
	const sidebarOrderRevisionRef = useRef(0);
	const sidebarCalendarRef = useRef(state.sidebarCalendar);
	const sidebarCalendarRevisionRef = useRef(0);
	const archiveEnabledRef = useRef(state.archiveEnabled);
	const archiveRevisionRef = useRef(0);
	const zenModeRef = useRef(state.zenMode);
	const zenModeRevisionRef = useRef(0);
	const folioSortModeRef = useRef(state.folioSortMode);
	const folioSortModeRevisionRef = useRef(0);
	const folioNotesWidthRef = useRef(state.folioNotesWidth);
	const folioNotesWidthRevisionRef = useRef(0);
	const {
		sidebarCollapsed,
		sidebarWidth,
		paletteOpen,
		openMarkdownTabs,
		activeMarkdownTabPath,
		dailyNotesFolder,
		defaultNewNoteFolder,
		archiveEnabled,
		templateFolder,
		periodNoteTemplates,
		periodNotesEnabled,
		sidebarVisibility,
		sidebarOrder,
		sidebarCalendar,
		settingsSpacePath,
		showToc,
		zenMode,
		folioMode,
		folioScope,
		folioSortMode,
		folioNotesWidth,
		settingsOpen,
		settingsTab,
		aiEnabled,
		aiPanelOpen,
		aiAssistantMode,
		dateDisplayFormat,
	} = state;

	useEffect(() => {
		spacePathRef.current = spacePath;
		dispatch({ type: "onSpacePathChanged", hasSpace: Boolean(spacePath) });
	}, [spacePath]);

	useTauriEvent("settings:updated", (payload) => {
		if (payload.spacePath && payload.spacePath !== spacePath) return;
		const nextEnabled = payload.ui?.aiEnabled;
		if (typeof nextEnabled === "boolean") {
			dispatch({ type: "setAiEnabled", value: nextEnabled });
		}
		if (payload.ui?.sidebarVisibility) {
			const nextSidebarVisibility = normalizeSidebarVisibility(payload.ui.sidebarVisibility);
			sidebarVisibilityRevisionRef.current += 1;
			sidebarVisibilityRef.current = nextSidebarVisibility;
			dispatch({
				type: "setSidebarVisibility",
				value: nextSidebarVisibility,
			});
		}
		if (payload.ui?.sidebarOrder) {
			const nextSidebarOrder = normalizeSidebarOrder(payload.ui.sidebarOrder);
			sidebarOrderRevisionRef.current += 1;
			sidebarOrderRef.current = nextSidebarOrder;
			dispatch({
				type: "setSidebarOrder",
				value: nextSidebarOrder,
			});
		}
		if (payload.ui?.sidebarCalendar) {
			const nextSidebarCalendar = normalizeSidebarCalendar(payload.ui.sidebarCalendar);
			sidebarCalendarRevisionRef.current += 1;
			sidebarCalendarRef.current = nextSidebarCalendar;
			dispatch({ type: "setSidebarCalendar", value: nextSidebarCalendar });
		}
		const nextMode = payload.ui?.aiAssistantMode;
		if (nextMode === "chat" || nextMode === "create") {
			dispatch({ type: "setAiAssistantMode", value: nextMode });
		}
		const nextShowToc = payload.ui?.showToc;
		if (typeof nextShowToc === "boolean") {
			dispatch({ type: "setShowToc", value: nextShowToc });
		}
		const nextZenMode = payload.editor?.zenMode;
		if (typeof nextZenMode === "boolean") {
			zenModeRevisionRef.current += 1;
			zenModeRef.current = nextZenMode;
			dispatch({ type: "setZenMode", value: nextZenMode });
		}
		const nextFolioMode = payload.ui?.folioMode;
		if (typeof nextFolioMode === "boolean") {
			dispatch({ type: "setFolioMode", value: nextFolioMode });
		}
		const nextFolioSortMode = payload.ui?.folioSortMode;
		if (nextFolioSortMode) {
			folioSortModeRevisionRef.current += 1;
			folioSortModeRef.current = nextFolioSortMode;
			dispatch({ type: "setFolioSortMode", value: nextFolioSortMode });
		}
		const nextFolioNotesWidth = payload.ui?.folioNotesWidth;
		if (typeof nextFolioNotesWidth === "number") {
			folioNotesWidthRevisionRef.current += 1;
			folioNotesWidthRef.current = nextFolioNotesWidth;
			dispatch({ type: "setFolioNotesWidth", value: nextFolioNotesWidth });
		}
		if (isDateDisplayFormat(payload.ui?.dateDisplayFormat)) {
			dispatch({
				type: "setDateDisplayFormat",
				value: payload.ui.dateDisplayFormat,
			});
		}
		if (payload.dailyNotes && "folder" in payload.dailyNotes) {
			dispatch({
				type: "setDailyNotesFolder",
				value: payload.dailyNotes.folder ?? null,
			});
		}
		if (typeof payload.archive?.enabled === "boolean") {
			archiveRevisionRef.current += 1;
			archiveEnabledRef.current = payload.archive.enabled;
			dispatch({ type: "setArchiveEnabled", value: payload.archive.enabled });
		}
		if (payload.noteCreation && "defaultFolder" in payload.noteCreation) {
			dispatch({
				type: "setDefaultNewNoteFolder",
				value: payload.noteCreation.defaultFolder ?? null,
			});
		}
		if (typeof payload.dailyNotes?.weeklyNotes === "boolean") {
			dispatch({
				type: "setPeriodNoteEnabled",
				kind: "week",
				value: payload.dailyNotes.weeklyNotes,
			});
		}
		if (typeof payload.dailyNotes?.monthlyNotes === "boolean") {
			dispatch({
				type: "setPeriodNoteEnabled",
				kind: "month",
				value: payload.dailyNotes.monthlyNotes,
			});
		}
		if (typeof payload.dailyNotes?.quarterlyNotes === "boolean") {
			dispatch({
				type: "setPeriodNoteEnabled",
				kind: "quarter",
				value: payload.dailyNotes.quarterlyNotes,
			});
		}
		if (payload.templates && "folder" in payload.templates) {
			dispatch({
				type: "setTemplateFolder",
				value: payload.templates.folder ?? null,
			});
		}
		if (payload.templates && "dailyNoteTemplate" in payload.templates) {
			dispatch({
				type: "setPeriodNoteTemplate",
				kind: "day",
				value: payload.templates.dailyNoteTemplate ?? null,
			});
		}
		if (payload.templates && "weeklyNoteTemplate" in payload.templates) {
			dispatch({
				type: "setPeriodNoteTemplate",
				kind: "week",
				value: payload.templates.weeklyNoteTemplate ?? null,
			});
		}
		if (payload.templates && "monthlyNoteTemplate" in payload.templates) {
			dispatch({
				type: "setPeriodNoteTemplate",
				kind: "month",
				value: payload.templates.monthlyNoteTemplate ?? null,
			});
		}
		if (payload.templates && "quarterlyNoteTemplate" in payload.templates) {
			dispatch({
				type: "setPeriodNoteTemplate",
				kind: "quarter",
				value: payload.templates.quarterlyNoteTemplate ?? null,
			});
		}
	});

	useEffect(() => {
		let cancelled = false;
		const loadAndApplySettings = async () => {
			try {
				const requestedSpacePath = spacePathRef.current;
				const sidebarVisibilityRevision = sidebarVisibilityRevisionRef.current;
				const sidebarOrderRevision = sidebarOrderRevisionRef.current;
				const sidebarCalendarRevision = sidebarCalendarRevisionRef.current;
				const zenModeRevision = zenModeRevisionRef.current;
				const folioSortModeRevision = folioSortModeRevisionRef.current;
				const folioNotesWidthRevision = folioNotesWidthRevisionRef.current;
				const archiveRevision = archiveRevisionRef.current;
				const s = await loadSettings({ spacePath: requestedSpacePath });
				// Discard if unmounted or the active space changed mid-load so we
				// never stamp the previous space's folders/template as the new one.
				if (cancelled || requestedSpacePath !== spacePathRef.current) return;
				const nextZenMode =
					zenModeRevision === zenModeRevisionRef.current ? s.editor.zenMode : zenModeRef.current;
				zenModeRef.current = nextZenMode;
				const nextSidebarVisibility =
					sidebarVisibilityRevision === sidebarVisibilityRevisionRef.current
						? s.ui.sidebarVisibility
						: sidebarVisibilityRef.current;
				const nextSidebarOrder =
					sidebarOrderRevision === sidebarOrderRevisionRef.current
						? s.ui.sidebarOrder
						: sidebarOrderRef.current;
				const nextSidebarCalendar =
					sidebarCalendarRevision === sidebarCalendarRevisionRef.current
						? s.ui.sidebarCalendar
						: sidebarCalendarRef.current;
				const nextFolioSortMode =
					folioSortModeRevision === folioSortModeRevisionRef.current
						? s.ui.folioSortMode
						: folioSortModeRef.current;
				const nextFolioNotesWidth =
					folioNotesWidthRevision === folioNotesWidthRevisionRef.current
						? s.ui.folioNotesWidth
						: folioNotesWidthRef.current;
				sidebarVisibilityRef.current = nextSidebarVisibility;
				sidebarOrderRef.current = nextSidebarOrder;
				sidebarCalendarRef.current = nextSidebarCalendar;
				folioSortModeRef.current = nextFolioSortMode;
				folioNotesWidthRef.current = nextFolioNotesWidth;
				dispatch({
					...settingsHydration(requestedSpacePath, s),
					archiveEnabled:
						archiveRevision === archiveRevisionRef.current
							? s.archive.enabled
							: archiveEnabledRef.current,
					sidebarVisibility: nextSidebarVisibility,
					sidebarOrder: nextSidebarOrder,
					sidebarCalendar: nextSidebarCalendar,
					zenMode: nextZenMode,
					folioSortMode: nextFolioSortMode,
					folioNotesWidth: nextFolioNotesWidth,
				});
			} catch {
				// best-effort settings hydration
			}
		};

		if (!hydratedAtMountRef.current) void loadAndApplySettings();
		const win = getCurrentWindow();
		const unlisten = win.onFocusChanged(({ payload: focused }) => {
			if (!focused || cancelled) return;
			void (async () => {
				try {
					if (!(await reloadFromDiskIfStale()) || cancelled) return;
					await loadAndApplySettings();
				} catch {
					// best-effort refresh
				}
			})();
		});

		return () => {
			cancelled = true;
			unlisten.then((fn) => fn()).catch(() => {});
		};
	}, []);

	useEffect(() => {
		if (spacePath === spacePathHydratedAtMountRef.current) return;
		spacePathHydratedAtMountRef.current = null;
		if (!spacePath) return;
		let cancelled = false;
		void (async () => {
			try {
				await reloadFromDisk();
				if (cancelled) return;
				const archiveRevision = archiveRevisionRef.current;
				const s = await loadSettings({ spacePath });
				if (cancelled) return;
				dispatch({
					type: "hydrateSpaceSettings",
					spacePath,
					dailyNotesFolder: s.dailyNotes?.folder ?? null,
					defaultNewNoteFolder: s.noteCreation.defaultFolder,
					archiveEnabled:
						archiveRevision === archiveRevisionRef.current
							? s.archive.enabled
							: archiveEnabledRef.current,
					templateFolder: s.templates?.folder ?? null,
					periodNoteTemplates: periodNoteTemplatesFromSettings(s.templates),
					periodNotesEnabled: periodNotesEnabledFromSettings(s.dailyNotes),
				});
			} catch {
				// best-effort settings refresh
			}
		})();
		return () => {
			cancelled = true;
		};
	}, [spacePath]);

	const setAiAssistantMode = useCallback((mode: AiAssistantMode) => {
		dispatch({ type: "setAiAssistantMode", value: mode });
		void DURABLE_SETTINGS.aiAssistantMode.write(mode);
	}, []);

	const setShowToc = useCallback((show: boolean) => {
		dispatch({ type: "setShowToc", value: show });
		void DURABLE_SETTINGS.showToc.write(show);
	}, []);

	const setFolioMode = useCallback((enabled: boolean) => {
		dispatch({ type: "setFolioMode", value: enabled });
		void DURABLE_SETTINGS.folioMode.write(enabled);
	}, []);

	const setSidebarCalendar = useCallback(async (patch: Partial<SidebarCalendarSettings>) => {
		const previous = sidebarCalendarRef.current;
		const next = normalizeSidebarCalendar({ ...previous, ...patch });
		sidebarCalendarRevisionRef.current += 1;
		sidebarCalendarRef.current = next;
		dispatch({ type: "setSidebarCalendar", value: next });
		try {
			await DURABLE_SETTINGS.sidebarCalendar.write(next);
		} catch (error) {
			if (sidebarCalendarRef.current === next) {
				sidebarCalendarRef.current = previous;
				dispatch({ type: "setSidebarCalendar", value: previous });
			}
			throw error;
		}
	}, []);

	const setFolioScope = useCallback(
		(scope: FolioScope) => dispatch({ type: "setFolioScope", value: scope }),
		[],
	);
	const setFolioSortMode = useCallback((sortMode: FileTreeSortMode) => {
		folioSortModeRevisionRef.current += 1;
		folioSortModeRef.current = sortMode;
		dispatch({ type: "setFolioSortMode", value: sortMode });
		void DURABLE_SETTINGS.folioSortMode.write(sortMode);
	}, []);
	const setFolioNotesWidth = useCallback((width: number) => {
		const normalizedWidth = normalizeFolioNotesWidth(width);
		folioNotesWidthRevisionRef.current += 1;
		folioNotesWidthRef.current = normalizedWidth;
		dispatch({ type: "setFolioNotesWidth", value: normalizedWidth });
	}, []);
	const commitFolioNotesWidth = useCallback((width: number) => {
		const normalizedWidth = normalizeFolioNotesWidth(width);
		folioNotesWidthRevisionRef.current += 1;
		folioNotesWidthRef.current = normalizedWidth;
		dispatch({ type: "setFolioNotesWidth", value: normalizedWidth });
		void DURABLE_SETTINGS.folioNotesWidth.write(normalizedWidth);
	}, []);

	const setSidebarCollapsed = useCallback(
		(collapsed: boolean) => dispatch({ type: "setSidebarCollapsed", value: collapsed }),
		[],
	);
	const setSidebarWidth = useCallback(
		(width: number) => dispatch({ type: "setSidebarWidth", value: width }),
		[],
	);
	const setPaletteOpen = useCallback(
		(open: boolean) => dispatch({ type: "setPaletteOpen", value: open }),
		[],
	);
	const setOpenMarkdownTabs = useCallback(
		(next: SetStateAction<string[]>) =>
			dispatch({
				type: "setOpenMarkdownTabs",
				value: next,
			}),
		[],
	);
	const setActiveMarkdownTabPath = useCallback(
		(path: string | null) => dispatch({ type: "setActiveMarkdownTabPath", value: path }),
		[],
	);
	const setAiPanelOpen = useCallback(
		(next: SetStateAction<boolean>) =>
			dispatch({
				type: "setAiPanelOpen",
				value: next,
			}),
		[],
	);

	const openSettings = useCallback(
		(tab?: SettingsTab) => dispatch({ type: "openSettings", tab }),
		[],
	);
	const closeSettings = useCallback(() => dispatch({ type: "closeSettings" }), []);
	const setSettingsTab = useCallback(
		(tab: SettingsTab) => dispatch({ type: "setSettingsTab", value: tab }),
		[],
	);

	const layoutValue = useMemo<UILayoutContextValue>(
		() => ({
			sidebarCollapsed,
			setSidebarCollapsed,
			sidebarWidth,
			setSidebarWidth,
			paletteOpen,
			setPaletteOpen,
			openMarkdownTabs,
			setOpenMarkdownTabs,
			activeMarkdownTabPath,
			setActiveMarkdownTabPath,
			dailyNotesFolder,
			defaultNewNoteFolder,
			archiveEnabled,
			templateFolder,
			periodNoteTemplates,
			periodNotesEnabled,
			sidebarVisibility,
			sidebarOrder,
			sidebarCalendar,
			setSidebarCalendar,
			settingsSpacePath,
			showToc,
			setShowToc,
			zenMode,
			folioMode,
			setFolioMode,
			folioScope,
			setFolioScope,
			folioSortMode,
			setFolioSortMode,
			folioNotesWidth,
			setFolioNotesWidth,
			commitFolioNotesWidth,
			settingsOpen,
			settingsTab,
			openSettings,
			closeSettings,
			setSettingsTab,
		}),
		[
			sidebarCollapsed,
			setSidebarCollapsed,
			sidebarWidth,
			setSidebarWidth,
			paletteOpen,
			setPaletteOpen,
			openMarkdownTabs,
			setOpenMarkdownTabs,
			activeMarkdownTabPath,
			setActiveMarkdownTabPath,
			dailyNotesFolder,
			defaultNewNoteFolder,
			archiveEnabled,
			templateFolder,
			periodNoteTemplates,
			periodNotesEnabled,
			sidebarVisibility,
			sidebarOrder,
			sidebarCalendar,
			setSidebarCalendar,
			settingsSpacePath,
			showToc,
			setShowToc,
			zenMode,
			folioMode,
			setFolioMode,
			folioScope,
			setFolioScope,
			folioSortMode,
			setFolioSortMode,
			folioNotesWidth,
			setFolioNotesWidth,
			commitFolioNotesWidth,
			settingsOpen,
			settingsTab,
			openSettings,
			closeSettings,
			setSettingsTab,
		],
	);

	const aiSidebarValue = useMemo<AISidebarContextValue>(
		() => ({
			aiEnabled,
			aiPanelOpen,
			setAiPanelOpen,
			aiAssistantMode,
			setAiAssistantMode,
		}),
		[aiEnabled, aiPanelOpen, setAiPanelOpen, aiAssistantMode, setAiAssistantMode],
	);

	return (
		<UILayoutContext.Provider value={layoutValue}>
			<AISidebarContext.Provider value={aiSidebarValue}>
				<DateDisplayFormatContext.Provider value={dateDisplayFormat}>
					{children}
				</DateDisplayFormatContext.Provider>
			</AISidebarContext.Provider>
		</UILayoutContext.Provider>
	);
}

export function useUILayoutContext(): UILayoutContextValue {
	const ctx = useContext(UILayoutContext);
	if (!ctx) throw new Error("useUILayoutContext must be used within UIProvider");
	return ctx;
}

export function useAISidebarContext(): AISidebarContextValue {
	const ctx = useContext(AISidebarContext);
	if (!ctx) throw new Error("useAISidebarContext must be used within UIProvider");
	return ctx;
}

/** Current global complete-date display format (defaults to Friendly outside provider). */
export function useDateDisplayFormat(): DateDisplayFormat {
	return useContext(DateDisplayFormatContext);
}
