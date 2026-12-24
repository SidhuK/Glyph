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

const STEPS = ["intro", "welcome", ...SETUP_STEPS] as const satisfies readonly OnboardingStep[];

function moveTo(flow: OnboardingFlow, step: OnboardingStep): OnboardingFlow {
	return { step, from: flow.step, closeUp: false };
}

export function nextStep(flow: OnboardingFlow): OnboardingFlow {
	return moveTo(flow, STEPS[STEPS.indexOf(flow.step) + 1]);
}

export function previousStep(flow: OnboardingFlow): OnboardingFlow {
	return moveTo(flow, STEPS[STEPS.indexOf(flow.step) - 1]);
}

export function afterIntro(flow: OnboardingFlow): OnboardingFlow {
	return flow.step === "intro" ? nextStep(flow) : flow;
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
	return STEPS.indexOf(flow.step) >= STEPS.indexOf(flow.from);
}
