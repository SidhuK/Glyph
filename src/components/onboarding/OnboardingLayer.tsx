import { Suspense, lazy, useSyncExternalStore } from "react";
import {
	holdStartupReveal,
	isWindowRevealed,
	subscribeToWindowReveal,
} from "../../lib/startupReveal";
import { useOnboardingWorkspace } from "./useOnboardingWorkspace";

const Onboarding = lazy(() =>
	holdStartupReveal(
		import("./Onboarding").then((module) => ({
			default: module.Onboarding,
		})),
	),
);

export function OnboardingLayer({ onExited }: { onExited: () => void }) {
	const canPlayIntro = useSyncExternalStore(subscribeToWindowReveal, isWindowRevealed);
	const { currentFolder, openWorkspace, workspaceReady } = useOnboardingWorkspace(onExited);

	return (
		<Suspense fallback={null}>
			<Onboarding
				currentFolder={currentFolder}
				canPlayIntro={canPlayIntro}
				workspaceReady={workspaceReady}
				openWorkspace={openWorkspace}
				onExited={onExited}
			/>
		</Suspense>
	);
}
