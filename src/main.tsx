import "@fontsource/geist/400.css";
import "@fontsource/geist/500.css";
import "@fontsource/geist/600.css";
import "@fontsource/geist/700.css";
import "@fontsource/jetbrains-mono/400.css";
import "@fontsource/jetbrains-mono/500.css";
import "./App.css";
import { QueryClientProvider } from "@tanstack/react-query";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { ThemeProvider } from "next-themes";
import { useTheme } from "next-themes";
import React from "react";
import { flushSync } from "react-dom";
import ReactDOM from "react-dom/client";
import { I18nextProvider } from "react-i18next";
import { Toaster } from "./components/ui/notifications";
import { TooltipProvider } from "./components/ui/Tooltip";
import { changeAppLanguage, i18n, initI18n } from "./i18n";
import { isAppLanguage } from "./i18n/locales";
import { syncNativeMenuLabels } from "./i18n/nativeMenu";
import {
	applyEditorWidthMode,
	applyUiCornerRadius,
	applyUiSurfacePreferences,
	applyUiThemeSelection,
	applyUiTypography,
	applyUiWindowFrame,
} from "./lib/appearance";
import { applyCustomThemes } from "./lib/customThemeCss";
import { type CustomTheme, normalizeCustomThemes } from "./lib/customThemes";
import { installDiagnosticsForwarding } from "./lib/diagnostics";
import { isEditorViewMode, setCachedDefaultEditorViewMode } from "./lib/editorMode";
import { applyEditorHeadingPalette, isHeadingPaletteId } from "./lib/headingPalettes";
import { queryClient } from "./lib/queryClient";
import type { UiCornerRadiusStyle, UiDarkThemeId, UiLightThemeId } from "./lib/settings";
import {
	isUiCornerRadiusStyle,
	isUiWindowFrame,
	loadSettings,
	reloadFromDisk,
} from "./lib/settings";
import { invoke } from "./lib/tauri";
import { useTauriEvent } from "./lib/tauriEvents";
import { isUiDarkThemeId, isUiLightThemeId } from "./lib/uiThemes";
import {
	EXTERNAL_MARKDOWN_WINDOW_PREFIX,
	MAIN_WINDOW_LABEL,
	QUICK_NOTE_WINDOW_LABEL,
	QUICK_SEARCH_WINDOW_LABEL,
} from "./lib/windowLabels";

function LanguageBridge() {
	useTauriEvent("settings:updated", (payload) => {
		const nextLanguage = payload.ui?.language;
		if (!isAppLanguage(nextLanguage)) return;
		void changeAppLanguage(nextLanguage)
			.then(() => syncNativeMenuLabels())
			.catch(() => {});
	});
	return null;
}

function ThemeAndTypographyBridge() {
	const { setTheme, resolvedTheme, theme } = useTheme();
	const [lightThemeId, setLightThemeId] = React.useState<UiLightThemeId | null>(null);
	const [darkThemeId, setDarkThemeId] = React.useState<UiDarkThemeId | null>(null);
	const [fontFamily, setFontFamily] = React.useState<string | null>(null);
	const [editorFontFamily, setEditorFontFamily] = React.useState<string | null>(null);
	const [headingFontEnabled, setHeadingFontEnabled] = React.useState<boolean | null>(null);
	const [headingFontFamily, setHeadingFontFamily] = React.useState<string | null>(null);
	const [monoFontFamily, setMonoFontFamily] = React.useState<string | null>(null);
	const [uiFontSize, setUiFontSize] = React.useState<number | null>(null);
	const [editorFontSize, setEditorFontSize] = React.useState<number | null>(null);
	const [translucentApp, setTranslucentApp] = React.useState<boolean | null>(null);
	const [cornerRadiusStyle, setCornerRadiusStyle] = React.useState<UiCornerRadiusStyle | null>(
		null,
	);
	const [customThemes, setCustomThemes] = React.useState<CustomTheme[] | null>(null);

	React.useEffect(() => {
		let cancelled = false;

		const applyFromSettings = async (withReload: boolean) => {
			try {
				if (withReload) {
					await reloadFromDisk();
				}
				const settings = await loadSettings();
				if (cancelled) return;
				setTheme(settings.ui.theme);
				setCustomThemes(settings.ui.customThemes);
				setLightThemeId(settings.ui.lightThemeId);
				setDarkThemeId(settings.ui.darkThemeId);
				setFontFamily(settings.ui.fontFamily);
				setEditorFontFamily(settings.ui.editorFontFamily);
				setHeadingFontEnabled(settings.ui.headingFontEnabled);
				setHeadingFontFamily(settings.ui.headingFontFamily);
				setMonoFontFamily(settings.ui.monoFontFamily);
				setUiFontSize(settings.ui.fontSize);
				setEditorFontSize(settings.ui.editorFontSize);
				setTranslucentApp(settings.ui.translucentApp);
				setCornerRadiusStyle(settings.ui.cornerRadiusStyle);
				applyEditorHeadingPalette(settings.editor.headingPaletteId);
				applyEditorWidthMode(settings.editor.editorWidthMode);
				applyUiWindowFrame(settings.ui.windowFrame);
				void invoke("index_set_people_mentions_as_tags_enabled", {
					enabled: settings.editor.enablePeopleMentionsAsTags,
				}).catch(() => {});
			} catch {
				// best-effort hydration
			}
		};

		void applyFromSettings(false);

		let cleanup: (() => void) | null = null;
		try {
			const win = getCurrentWindow();
			void win
				.onFocusChanged(({ payload: focused }) => {
					if (!focused || cancelled) return;
					void applyFromSettings(true);
				})
				.then((unlisten) => {
					cleanup = unlisten;
				});
		} catch {
			// not running inside tauri window context
		}

		return () => {
			cancelled = true;
			cleanup?.();
		};
	}, [setTheme]);

	useTauriEvent("settings:updated", (payload) => {
		const nextTheme = payload.ui?.theme;
		if (nextTheme === "light" || nextTheme === "dark" || nextTheme === "system") {
			setTheme(nextTheme);
		}
		if (payload.ui?.customThemes) {
			setCustomThemes(normalizeCustomThemes(payload.ui.customThemes));
		}
		if (isUiLightThemeId(payload.ui?.lightThemeId)) {
			setLightThemeId(payload.ui.lightThemeId);
		}
		if (isUiDarkThemeId(payload.ui?.darkThemeId)) {
			setDarkThemeId(payload.ui.darkThemeId);
		}
		if (typeof payload.ui?.fontFamily === "string") {
			setFontFamily(payload.ui.fontFamily);
		}
		if (typeof payload.ui?.editorFontFamily === "string") {
			setEditorFontFamily(payload.ui.editorFontFamily);
		}
		if (typeof payload.ui?.headingFontEnabled === "boolean") {
			setHeadingFontEnabled(payload.ui.headingFontEnabled);
		}
		if (typeof payload.ui?.headingFontFamily === "string") {
			setHeadingFontFamily(payload.ui.headingFontFamily);
		}
		if (typeof payload.ui?.monoFontFamily === "string") {
			setMonoFontFamily(payload.ui.monoFontFamily);
		}
		if (typeof payload.ui?.fontSize === "number" && Number.isFinite(payload.ui.fontSize)) {
			setUiFontSize(payload.ui.fontSize);
		}
		if (
			typeof payload.ui?.editorFontSize === "number" &&
			Number.isFinite(payload.ui.editorFontSize)
		) {
			setEditorFontSize(payload.ui.editorFontSize);
		}
		if (typeof payload.ui?.translucentApp === "boolean") {
			setTranslucentApp(payload.ui.translucentApp);
		}
		if (isUiCornerRadiusStyle(payload.ui?.cornerRadiusStyle)) {
			setCornerRadiusStyle(payload.ui.cornerRadiusStyle);
		}
		if (isUiWindowFrame(payload.ui?.windowFrame)) {
			applyUiWindowFrame(payload.ui.windowFrame);
		}
		if (
			payload.editor?.editorWidthMode === "compact" ||
			payload.editor?.editorWidthMode === "comfortable" ||
			payload.editor?.editorWidthMode === "wide"
		) {
			applyEditorWidthMode(payload.editor.editorWidthMode);
		}
		if (typeof payload.editor?.enablePeopleMentionsAsTags === "boolean") {
			void invoke("index_set_people_mentions_as_tags_enabled", {
				enabled: payload.editor.enablePeopleMentionsAsTags,
			}).catch(() => {});
		}
		if (isHeadingPaletteId(payload.editor?.headingPaletteId)) {
			applyEditorHeadingPalette(payload.editor.headingPaletteId);
		}
		if (isEditorViewMode(payload.editor?.defaultEditorMode)) {
			setCachedDefaultEditorViewMode(payload.editor.defaultEditorMode);
		}
	});

	React.useEffect(() => {
		if (
			!fontFamily ||
			!editorFontFamily ||
			typeof headingFontEnabled !== "boolean" ||
			!headingFontFamily ||
			!monoFontFamily ||
			typeof uiFontSize !== "number" ||
			typeof editorFontSize !== "number"
		) {
			return;
		}
		const applyTypography = () => {
			applyUiTypography({
				fontFamily,
				editorFontFamily,
				headingFontEnabled,
				headingFontFamily,
				monoFontFamily,
				uiFontSize,
				editorFontSize,
			});
		};
		applyTypography();
		window.addEventListener("resize", applyTypography);
		return () => {
			window.removeEventListener("resize", applyTypography);
		};
	}, [
		editorFontFamily,
		editorFontSize,
		fontFamily,
		headingFontEnabled,
		headingFontFamily,
		monoFontFamily,
		uiFontSize,
	]);

	React.useEffect(() => {
		if (!customThemes) return;
		applyCustomThemes(customThemes);
	}, [customThemes]);

	React.useEffect(() => {
		if (!lightThemeId || !darkThemeId) return;
		applyUiThemeSelection(lightThemeId, darkThemeId);
	}, [darkThemeId, lightThemeId]);

	React.useEffect(() => {
		if (typeof translucentApp !== "boolean") return;
		applyUiSurfacePreferences({ translucentApp });
	}, [translucentApp]);

	React.useEffect(() => {
		if (cornerRadiusStyle === null) return;
		applyUiCornerRadius(cornerRadiusStyle);
	}, [cornerRadiusStyle]);

	React.useEffect(() => {
		if (typeof translucentApp !== "boolean") return;
		if (!translucentApp) {
			void invoke("set_window_vibrancy_theme", { theme: "none" }).catch(() => {});
			return;
		}
		if (resolvedTheme !== "dark" && resolvedTheme !== "light") return;
		const vibrancyTheme =
			theme === "system"
				? resolvedTheme === "dark"
					? "system-dark"
					: "system-light"
				: resolvedTheme;
		void invoke("set_window_vibrancy_theme", { theme: vibrancyTheme }).catch(() => {});
	}, [resolvedTheme, theme, translucentApp]);

	return null;
}

installDiagnosticsForwarding();

if (import.meta.env.PROD) {
	document.addEventListener("contextmenu", (e) => {
		const target = e.target;
		if (
			target instanceof Element &&
			target.closest(
				'input, textarea, select, [contenteditable="true"], [contenteditable="plaintext-only"]',
			)
		) {
			return;
		}
		e.preventDefault();
	});
	document.addEventListener("keydown", (e) => {
		const key = e.key.toLowerCase();
		if (key === "f5" || ((e.ctrlKey || e.metaKey) && key === "r")) {
			e.preventDefault();
		}
	});
}

const rootEl = document.getElementById("root");
if (!rootEl) throw new Error("Missing #root element");

function currentWindowLabel(): string {
	try {
		return getCurrentWindow().label;
	} catch {
		return MAIN_WINDOW_LABEL;
	}
}

const windowLabel = currentWindowLabel();
const isQuickNoteWindow = windowLabel === QUICK_NOTE_WINDOW_LABEL;
const isQuickSearchWindow = windowLabel === QUICK_SEARCH_WINDOW_LABEL;
const isExternalMarkdownWindow = windowLabel.startsWith(EXTERNAL_MARKDOWN_WINDOW_PREFIX);

// The main window starts hidden; reveal it once the first commit and its fonts
// are ready so the native chrome and the content appear together. Hidden
// WKWebViews pause requestAnimationFrame, so this must not wait on a frame.
function showMainWindowWhenReady() {
	if (windowLabel !== MAIN_WINDOW_LABEL) return;
	void document.fonts.ready.then(() => invoke("show_main_window")).catch(() => {});
}

// Each window imports only its own root so floating windows skip the main app shell and editor.
async function loadWindowRoot(): Promise<React.ReactNode> {
	if (isQuickNoteWindow) {
		const { QuickNoteWindow } = await import("./components/quick-note/QuickNoteWindow");
		return (
			<QueryClientProvider client={queryClient}>
				<QuickNoteWindow />
			</QueryClientProvider>
		);
	}
	if (isQuickSearchWindow) {
		const { QuickSearchWindow } = await import("./components/quick-search/QuickSearchWindow");
		return (
			<QueryClientProvider client={queryClient}>
				<QuickSearchWindow />
			</QueryClientProvider>
		);
	}
	if (isExternalMarkdownWindow) {
		const { ExternalMarkdownWindow } =
			await import("./components/external-markdown/ExternalMarkdownWindow");
		return (
			<QueryClientProvider client={queryClient}>
				<ExternalMarkdownWindow />
			</QueryClientProvider>
		);
	}
	const { default: App } = await import("./App");
	return <App />;
}

void Promise.all([initI18n().catch(() => undefined), loadWindowRoot()]).then(([, windowRoot]) => {
	void syncNativeMenuLabels().catch(() => {});
	const root = ReactDOM.createRoot(rootEl);
	flushSync(() =>
		root.render(
			<React.StrictMode>
				<I18nextProvider i18n={i18n}>
					<ThemeProvider attribute="class" defaultTheme="system" enableSystem>
						<LanguageBridge />
						<ThemeAndTypographyBridge />
						<TooltipProvider>{windowRoot}</TooltipProvider>
						<Toaster />
					</ThemeProvider>
				</I18nextProvider>
			</React.StrictMode>,
		),
	);
	showMainWindowWhenReady();
});
