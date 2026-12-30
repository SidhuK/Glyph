import {
	type EditorWidthMode,
	MAX_EDITOR_FONT_SIZE,
	MIN_EDITOR_FONT_SIZE,
	type UiCornerRadiusStyle,
	type UiFontFamily,
	type UiFontSize,
	type UiWindowFrame,
} from "./settings";
import { asUiDarkThemeId, asUiLightThemeId } from "./uiThemes";

const BASE_SPACE_SIZES = {
	1: 4,
	2: 8,
	3: 12,
	4: 16,
	5: 20,
	6: 24,
	8: 32,
} as const;

const BASE_LAYOUT_SIZES = {
	headerHeight: 48,
	buttonHeight: 32,
	buttonHeightSm: 28,
	buttonHeightXs: 24,
	inputHeight: 32,
} as const;

const BASE_EDITOR_FONT_SIZE = 16;
const DERIVED_EDITOR_FONT_SIZE_PROPERTIES = [
	"--editor-inline-font-size",
	"--editor-raw-font-size",
	"--editor-h1-font-size",
	"--editor-h2-font-size",
	"--editor-h3-font-size",
	"--editor-h4-font-size",
	"--editor-h5-font-size",
	"--editor-h6-font-size",
] as const;
const DERIVED_UI_FONT_SIZE_PROPERTIES = [
	"--text-xs",
	"--text-sm",
	"--text-base",
	"--text-md",
] as const;

function scaledPx(px: number, scale: number): string {
	return `${Math.round(px * scale)}px`;
}

export function getCompactDisplayBoost(): number {
	if (typeof window === "undefined" || !window.screen) return 1;
	const availableWidth = Number(window.screen.availWidth);
	if (!Number.isFinite(availableWidth) || availableWidth <= 0) return 1;
	// 1366 and 1512 are practical breakpoints for common laptop and compact
	// desktop display widths where slightly larger UI text improves readability.
	if (availableWidth <= 1366) return 1.12;
	if (availableWidth <= 1512) return 1.08;
	return 1;
}

export interface UiTypographyPreferences {
	fontFamily: UiFontFamily;
	editorFontFamily: UiFontFamily;
	headingFontEnabled: boolean;
	headingFontFamily: UiFontFamily;
	monoFontFamily: UiFontFamily;
	uiFontSize: UiFontSize;
	editorFontSize: UiFontSize;
}

export function applyUiTypography({
	fontFamily,
	editorFontFamily,
	headingFontEnabled,
	headingFontFamily,
	monoFontFamily,
	uiFontSize,
	editorFontSize,
}: UiTypographyPreferences): void {
	const root = document.documentElement;
	const safeFamily = fontFamily.trim() || "Geist";
	const safeEditorFamily = editorFontFamily.trim() || safeFamily;
	const safeHeadingFamily = headingFontFamily.trim() || safeEditorFamily;
	const safeMonoFamily = monoFontFamily.trim() || "JetBrains Mono";
	const uiScale = Math.max(0.5, Math.min(3, uiFontSize / 14));
	const compactDisplayBoost = getCompactDisplayBoost();
	const effectiveUiScale = Math.max(0.5, Math.min(3, uiScale * compactDisplayBoost));
	const safeEditorFontSize = Math.max(
		MIN_EDITOR_FONT_SIZE,
		Math.min(
			MAX_EDITOR_FONT_SIZE,
			Math.round(Number.isFinite(editorFontSize) ? editorFontSize : BASE_EDITOR_FONT_SIZE),
		),
	);
	const rootRemPx = 16 * effectiveUiScale;

	// Scale rem-based typography globally so Tailwind/shadcn text sizes follow too.
	root.style.fontSize = `${Math.round(rootRemPx * 100) / 100}px`;
	root.style.setProperty(
		"--font-sans",
		`"${safeFamily}", -apple-system, BlinkMacSystemFont, sans-serif`,
	);
	const editorFontStack = `"${safeEditorFamily}", "${safeFamily}", -apple-system, BlinkMacSystemFont, sans-serif`;
	root.style.setProperty("--font-editor", editorFontStack);
	root.style.setProperty(
		"--font-heading",
		headingFontEnabled ? `"${safeHeadingFamily}", ${editorFontStack}` : editorFontStack,
	);
	root.style.setProperty(
		"--font-mono",
		`"${safeMonoFamily}", ui-monospace, SFMono-Regular, Menlo, monospace`,
	);
	for (const property of DERIVED_UI_FONT_SIZE_PROPERTIES) {
		root.style.removeProperty(property);
	}
	root.style.setProperty("--space-1", scaledPx(BASE_SPACE_SIZES[1], effectiveUiScale));
	root.style.setProperty("--space-2", scaledPx(BASE_SPACE_SIZES[2], effectiveUiScale));
	root.style.setProperty("--space-3", scaledPx(BASE_SPACE_SIZES[3], effectiveUiScale));
	root.style.setProperty("--space-4", scaledPx(BASE_SPACE_SIZES[4], effectiveUiScale));
	root.style.setProperty("--space-5", scaledPx(BASE_SPACE_SIZES[5], effectiveUiScale));
	root.style.setProperty("--space-6", scaledPx(BASE_SPACE_SIZES[6], effectiveUiScale));
	root.style.setProperty("--space-8", scaledPx(BASE_SPACE_SIZES[8], effectiveUiScale));
	root.style.setProperty(
		"--header-height",
		scaledPx(BASE_LAYOUT_SIZES.headerHeight, effectiveUiScale),
	);
	root.style.setProperty(
		"--button-height",
		scaledPx(BASE_LAYOUT_SIZES.buttonHeight, effectiveUiScale),
	);
	root.style.setProperty(
		"--button-height-sm",
		scaledPx(BASE_LAYOUT_SIZES.buttonHeightSm, effectiveUiScale),
	);
	root.style.setProperty(
		"--button-height-xs",
		scaledPx(BASE_LAYOUT_SIZES.buttonHeightXs, effectiveUiScale),
	);
	root.style.setProperty(
		"--input-height",
		scaledPx(BASE_LAYOUT_SIZES.inputHeight, effectiveUiScale),
	);
	root.style.setProperty("--editor-font-size", `${safeEditorFontSize}px`);
	for (const property of DERIVED_EDITOR_FONT_SIZE_PROPERTIES) {
		root.style.removeProperty(property);
	}
}

export function applyUiCornerRadius(style: UiCornerRadiusStyle): void {
	const root = document.documentElement;
	if (style === "default") {
		delete root.dataset.cornerRadiusStyle;
		return;
	}
	root.dataset.cornerRadiusStyle = style;
}

export function applyUiThemeSelection(
	lightThemeId: string | null | undefined,
	darkThemeId: string | null | undefined,
): void {
	const root = document.documentElement;
	root.dataset.lightTheme = asUiLightThemeId(lightThemeId);
	root.dataset.darkTheme = asUiDarkThemeId(darkThemeId);
}

export function applyUiSurfacePreferences(options: { translucentApp: boolean }): void {
	const root = document.documentElement;
	root.dataset.translucentSidebar = String(options.translucentApp);
	root.dataset.translucentAppFrame = String(options.translucentApp);
	root.dataset.translucentAiPanel = String(options.translucentApp);
}

export function applyUiWindowFrame(frame: UiWindowFrame): void {
	document.documentElement.dataset.windowFrame = frame;
}

export function applyEditorWidthMode(mode: EditorWidthMode): void {
	const root = document.documentElement;
	root.dataset.editorWidthMode = mode;

	if (mode === "wide") {
		root.style.setProperty("--editor-readable-content-max-width", "100%");
		root.style.setProperty("--editor-readable-content-gutter", "12px");
		root.style.setProperty("--editor-readable-content-gutter-compact", "12px");
		return;
	}

	if (mode === "comfortable") {
		root.style.setProperty("--editor-readable-content-max-width", "860px");
		root.style.setProperty("--editor-readable-content-gutter", "clamp(14px, 3vw, 36px)");
		root.style.setProperty("--editor-readable-content-gutter-compact", "clamp(10px, 2.4vw, 22px)");
		return;
	}

	root.style.removeProperty("--editor-readable-content-max-width");
	root.style.removeProperty("--editor-readable-content-gutter");
	root.style.removeProperty("--editor-readable-content-gutter-compact");
}
