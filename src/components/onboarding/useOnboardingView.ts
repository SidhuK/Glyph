import { useState } from "react";
import type { OnboardingFlow, OnboardingScene } from "./onboardingFlow";
import { type OnboardingView, stageFor } from "./onboardingStage";
import { type WindowSize, useWindowSize } from "./useWindowSize";

interface Framing {
	readonly size: WindowSize;
	readonly scene: OnboardingScene;
	readonly closeUp: boolean;
	readonly instant: boolean;
}

export function useOnboardingView(
	scene: OnboardingScene,
	{ from, closeUp }: OnboardingFlow,
): OnboardingView {
	const size = useWindowSize();
	const [framing, setFraming] = useState<Framing>({ size, scene, closeUp, instant: false });
	const hasMoved = framing.scene !== scene || framing.closeUp !== closeUp;
	const hasResized =
		framing.size.width !== size.width || framing.size.height !== size.height;
	const instant = hasMoved ? false : hasResized || framing.instant;
	if (hasMoved || hasResized) setFraming({ size, scene, closeUp, instant });

	return { scene, from, closeUp, stage: stageFor(size), instant };
}
