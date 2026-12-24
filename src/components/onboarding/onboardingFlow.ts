export const SETUP_STEPS = ["colors", "layout", "writing", "folder"] as const;

export type SetupStep = (typeof SETUP_STEPS)[number];
export type OnboardingStep = "intro" | "welcome" | SetupStep;
export type OnboardingScene = "waiting" | OnboardingStep | "reveal";
export type PreviewStep = Exclude<SetupStep, "folder">;

export interface OnboardingFlow {
	readonly step: OnboardingStep;
	readonly from: OnboardingStep;
	readonly closeUp: boolean;
}

export const FIRST_FLOW: OnboardingFlow = { step: "intro", from: "intro", closeUp: false };

const STEP_AFTER = {
	intro: "welcome",
	welcome: "colors",
	colors: "layout",
	layout: "writing",
	writing: "folder",
	folder: "folder",
} as const satisfies Record<OnboardingStep, OnboardingStep>;

const STEP_BEFORE = {
	intro: "intro",
	welcome: "welcome",
	colors: "welcome",
	layout: "colors",
	writing: "layout",
	folder: "writing",
} as const satisfies Record<OnboardingStep, OnboardingStep>;

const STEP_ORDER = {
	intro: 0,
	welcome: 1,
	colors: 2,
	layout: 3,
	writing: 4,
	folder: 5,
} as const satisfies Record<OnboardingStep, number>;

function moveTo(flow: OnboardingFlow, step: OnboardingStep): OnboardingFlow {
	return step === flow.step ? flow : { step, from: flow.step, closeUp: false };
}

export function lookClosely(flow: OnboardingFlow, closeUp: boolean): OnboardingFlow {
	return flow.step === "layout" && flow.closeUp !== closeUp ? { ...flow, closeUp } : flow;
}

export function afterIntro(flow: OnboardingFlow): OnboardingFlow {
	return flow.step === "intro" ? moveTo(flow, "welcome") : flow;
}

export function nextStep(flow: OnboardingFlow): OnboardingFlow {
	return moveTo(flow, STEP_AFTER[flow.step]);
}

export function previousStep(flow: OnboardingFlow): OnboardingFlow {
	return moveTo(flow, STEP_BEFORE[flow.step]);
}

export function skipToFolder(flow: OnboardingFlow): OnboardingFlow {
	return moveTo(flow, "folder");
}

export function isSetupStep(step: OnboardingStep): step is SetupStep {
	return step !== "intro" && step !== "welcome";
}

export function isPreviewStep(step: OnboardingScene): step is PreviewStep {
	return step === "colors" || step === "layout" || step === "writing";
}

export function movesForward(flow: OnboardingFlow): boolean {
	return STEP_ORDER[flow.step] >= STEP_ORDER[flow.from];
}
