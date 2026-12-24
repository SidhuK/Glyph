import { AnimatePresence } from "motion/react";
import {
	type OnboardingFlow,
	type OnboardingScene,
	isPreviewStep,
	movesForward,
} from "./onboardingFlow";
import { ColorsStep } from "./steps/ColorsStep";
import { FolderStep } from "./steps/FolderStep";
import { LayoutStep } from "./steps/LayoutStep";
import { type PaneEntrance, StepPane } from "./steps/StepPane";
import { WritingStep } from "./steps/WritingStep";
import type { OnboardingFolder } from "./useOnboardingFolder";

const ENTRANCE_DELAY = 0.06;
const ENTRANCE_DELAY_AFTER_TUCK = 0.42;

interface OnboardingStepsProps {
	scene: OnboardingScene;
	flow: OnboardingFlow;
	folder: OnboardingFolder;
	onLook: (closeUp: boolean) => void;
}

export function OnboardingSteps({ scene, flow, folder, onLook }: OnboardingStepsProps) {
	const entrance: PaneEntrance = {
		forward: movesForward(flow),
		delay:
			scene === "welcome" && isPreviewStep(flow.from) ? ENTRANCE_DELAY_AFTER_TUCK : ENTRANCE_DELAY,
	};

	return (
		<AnimatePresence>
			{scene === "welcome" ? (
				<StepPane key="welcome" step="welcome" entrance={entrance} />
			) : null}
			{scene === "colors" ? <ColorsStep key="colors" entrance={entrance} /> : null}
			{scene === "layout" ? (
				<LayoutStep key="layout" entrance={entrance} onLook={onLook} />
			) : null}
			{scene === "writing" ? <WritingStep key="writing" entrance={entrance} /> : null}
			{scene === "folder" ? (
				<FolderStep key="folder" entrance={entrance} folder={folder} />
			) : null}
		</AnimatePresence>
	);
}
