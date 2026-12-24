import {
	type OnboardingScene,
	type OnboardingStep,
	type PreviewStep,
	isPreviewStep,
} from "./onboardingFlow";
import type { WindowSize } from "./useWindowSize";

const WIDE_WINDOW_MIN_WIDTH = 900;
const STAGE_LEFT = 412;
const STAGE_MARGIN = 12;
const REFERENCE = { width: 1100, height: 720, stageWidth: 676, stageHeight: 696 } as const;

const ICON = { size: 144, aboveCenter: 202 } as const;

const FOLDER_ART_SIZE = 512;
const FOLDER_ON_STAGE = 0.76;
const PREVIEW_INSET = 38;
const PREVIEW_OVERVIEW_SCALE = 0.68;
const PREVIEW_BLEED = 12;
const PREVIEW_CLIMB_SCALE = 0.34;
const PREVIEW_CLIMB_TOP = 84 / 720;
const PAGE_WIDTH = 600;
const PAGE_BLEED = 64;
const NOTE_GUTTER = 44;
const NOTE_GUTTER_MAX = 240;
const TUCKED_SCALE = 0.16;

export interface Stage {
	readonly isWide: boolean;
	readonly width: number;
	readonly height: number;
	readonly scale: number;
	readonly window: WindowSize;
}

export interface OnboardingView {
	readonly scene: OnboardingScene;
	readonly from: OnboardingStep;
	readonly closeUp: boolean;
	readonly stage: Stage;
	readonly instant: boolean;
}

interface PreviewPose {
	readonly x: number;
	readonly y: number;
	readonly scale: number;
	readonly width: number;
	readonly height: number;
	readonly noteGutter: number;
}

function clamp(value: number, min: number, max: number): number {
	return Math.min(max, Math.max(min, value));
}

export function stageFor(window: WindowSize): Stage {
	const isWide = window.width >= WIDE_WINDOW_MIN_WIDTH;
	const width = isWide ? window.width - STAGE_LEFT - STAGE_MARGIN : window.width;
	const height = isWide ? window.height - 2 * STAGE_MARGIN : window.height;
	const scale = Math.min(width / REFERENCE.stageWidth, height / REFERENCE.stageHeight);
	return { isWide, width, height, scale: clamp(scale, 0.6, 1.4), window };
}

function box(
	[leftShare, left]: readonly [number, number],
	[topShare, top]: readonly [number, number],
	[widthShare, width]: readonly [number, number],
	[heightShare, height]: readonly [number, number],
	borderRadius: number,
) {
	return {
		left: `calc(${leftShare}% + ${left}px)`,
		top: `calc(${topShare}% + ${top}px)`,
		width: `calc(${widthShare}% + ${width}px)`,
		height: `calc(${heightShare}% + ${height}px)`,
		borderRadius,
	};
}

const FULL_BOX = box([0, 0], [0, 0], [100, 0], [100, 0], 0);
const ICON_BOX = box(
	[50, -ICON.size / 2],
	[50, -ICON.aboveCenter],
	[0, ICON.size],
	[0, ICON.size],
	33,
);
const STAGE_BOX = box(
	[0, STAGE_LEFT],
	[0, STAGE_MARGIN],
	[100, -STAGE_LEFT - STAGE_MARGIN],
	[100, -2 * STAGE_MARGIN],
	14,
);

export function fieldBox({ scene, stage }: OnboardingView) {
	if (scene === "waiting" || scene === "intro" || scene === "reveal") return FULL_BOX;
	return scene === "welcome" || !stage.isWide ? ICON_BOX : STAGE_BOX;
}

export function folderSeat({ scene, stage }: OnboardingView): { y: number; scale: number } {
	const introScale = clamp(
		Math.min(stage.window.width / REFERENCE.width, stage.window.height / REFERENCE.height),
		0.6,
		1.5,
	);
	const scale = FOLDER_ON_STAGE * stage.scale;
	switch (scene) {
		case "waiting":
			return { y: 0, scale: 1.1 * introScale };
		case "intro":
			return { y: 0, scale: 1.15 * introScale };
		case "welcome":
			return { y: 0, scale: ICON.size / FOLDER_ART_SIZE };
		case "folder":
			return { y: -34 * stage.scale, scale };
		case "reveal":
			return { y: 50 * stage.scale, scale };
		case "colors":
		case "layout":
		case "writing":
			return { y: 60 * stage.scale, scale };
	}
}

export function folderDrop({ scene, stage }: OnboardingView): number {
	switch (scene) {
		case "waiting":
			return stage.window.height / 2 + 340 * Math.max(1, stage.scale);
		case "reveal":
			return stage.window.height / 2 + 350 * stage.scale;
		case "colors":
		case "layout":
		case "writing":
			return stage.height / 2 + 232 * stage.scale;
		case "intro":
		case "welcome":
		case "folder":
			return 0;
	}
}

function pagePose({ width, height }: Stage): PreviewPose {
	const scale = clamp(
		Math.min(width / REFERENCE.stageWidth, height / REFERENCE.stageHeight),
		0.7,
		1.35,
	);
	return {
		x: (width - PAGE_WIDTH * scale) / 2,
		y: PREVIEW_INSET,
		scale,
		width: PAGE_WIDTH,
		height: height / scale + PAGE_BLEED,
		noteGutter: NOTE_GUTTER,
	};
}

function closeUpPose({ width, height }: Stage): PreviewPose {
	return {
		x: PREVIEW_INSET,
		y: PREVIEW_INSET,
		scale: 1,
		width: Math.max(REFERENCE.width, width),
		height: Math.max(980, height),
		noteGutter: NOTE_GUTTER,
	};
}

function overviewPose({ width, height }: Stage): PreviewPose {
	const across = width / REFERENCE.stageWidth;
	const down = height / REFERENCE.stageHeight;
	const growth = across < 1 ? across : Math.min(across, Math.max(1, down));
	const scale = PREVIEW_OVERVIEW_SCALE * clamp(growth, 0.8, 1.4);
	const visibleWidth = (width - PREVIEW_INSET) / scale;
	const previewWidth = Math.max(REFERENCE.width, visibleWidth + PREVIEW_BLEED);
	return {
		x: PREVIEW_INSET,
		y: PREVIEW_INSET,
		scale,
		width: previewWidth,
		height: (height - PREVIEW_INSET) / scale + PREVIEW_BLEED,
		noteGutter: Math.min(NOTE_GUTTER_MAX, previewWidth - visibleWidth + NOTE_GUTTER),
	};
}

export function showsPageOnly({ scene, from }: OnboardingView): boolean {
	if (scene === "writing") return true;
	return from === "writing" && !isPreviewStep(scene) && scene !== "reveal";
}

function shownPose(step: PreviewStep, stage: Stage, closeUp: boolean): PreviewPose {
	if (step === "writing") return pagePose(stage);
	return step === "layout" && closeUp ? closeUpPose(stage) : overviewPose(stage);
}

function tuckedPose(pose: PreviewPose, stage: Stage): PreviewPose {
	return {
		...pose,
		x: stage.width / 2 - (pose.width * TUCKED_SCALE) / 2,
		y: stage.height / 2 - 18 * stage.scale,
		scale: TUCKED_SCALE,
	};
}

function climbedPose({ window: { width, height } }: Stage): PreviewPose {
	return {
		x: ((1 - PREVIEW_CLIMB_SCALE) / 2) * width,
		y: PREVIEW_CLIMB_TOP * height,
		scale: PREVIEW_CLIMB_SCALE,
		width,
		height,
		noteGutter: NOTE_GUTTER,
	};
}

export function previewPose(view: OnboardingView): PreviewPose {
	const { scene, closeUp, stage } = view;
	if (scene === "reveal") return climbedPose(stage);
	if (isPreviewStep(scene)) return shownPose(scene, stage, closeUp);
	return tuckedPose(showsPageOnly(view) ? pagePose(stage) : overviewPose(stage), stage);
}

export function previewGrowth({ scene, stage }: OnboardingView) {
	if (scene !== "reveal") return { x: 0, y: 0, scale: 1 };
	const { x, y, scale } = climbedPose(stage);
	return { x: -x / scale, y: -y / scale, scale: 1 / scale };
}
