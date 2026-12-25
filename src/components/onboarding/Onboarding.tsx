import { MotionConfig, m } from "motion/react";
import { type KeyboardEvent, useState, useSyncExternalStore } from "react";
import { useTranslation } from "react-i18next";
import { isImeComposing } from "../../lib/imeComposition";
import { isWindowRevealed, subscribeToWindowReveal } from "../../lib/startupReveal";
import { onWindowDragMouseDown } from "../../utils/window";
import { OnboardingField } from "./OnboardingField";
import { OnboardingNav } from "./OnboardingNav";
import { OnboardingSettingsProvider } from "./OnboardingSettings";
import { OnboardingSteps } from "./OnboardingSteps";
import { ProgressStar } from "./ProgressStar";
import {
	FIRST_FLOW,
	type OnboardingFlow,
	type OnboardingScene,
	afterIntro,
	nextStep,
	previousStep,
	skipToFolder,
} from "./onboardingFlow";
import { ENDING } from "./onboardingMotion";
import { useOnboardingFolder } from "./useOnboardingFolder";
import { useOnboardingView } from "./useOnboardingView";
import { useOnboardingWorkspace } from "./useOnboardingWorkspace";

const LAYER_VARIANTS = {
	stay: { opacity: 1, transition: { duration: 0.2 } },
	leave: { opacity: 0, transition: { duration: 0.28, delay: ENDING.layerFade } },
};

function focusLayer(layer: HTMLDivElement | null) {
	layer?.focus({ preventScroll: true });
}

function isInsideButton(target: EventTarget): boolean {
	return target instanceof Element && target.closest("button") !== null;
}

function sceneFor(step: OnboardingFlow["step"], canPlayIntro: boolean, canLeave: boolean) {
	if (step === "intro") return canPlayIntro ? "intro" : "waiting";
	return step === "folder" && canLeave ? "reveal" : step;
}

interface OnboardingProps {
	onExited: () => void;
}

export function Onboarding({ onExited }: OnboardingProps) {
	return (
		<OnboardingSettingsProvider>
			<OnboardingScreen onExited={onExited} />
		</OnboardingSettingsProvider>
	);
}

function OnboardingScreen({ onExited }: OnboardingProps) {
	const { t } = useTranslation("onboarding");
	const [flow, setFlow] = useState(FIRST_FLOW);
	const canPlayIntro = useSyncExternalStore(subscribeToWindowReveal, isWindowRevealed);
	const workspace = useOnboardingWorkspace(onExited);
	const folder = useOnboardingFolder(workspace);
	const scene: OnboardingScene = sceneFor(
		flow.step,
		canPlayIntro,
		folder.isOpened && workspace.workspaceReady,
	);
	const view = useOnboardingView(scene, flow);
	const isLeaving = scene === "reveal";

	const goNext = (isRepeat: boolean) => {
		if (flow.step !== "folder") setFlow(nextStep);
		else if (!isRepeat) folder.submit();
	};
	const goBack = () => {
		if (!folder.isOpening) setFlow(previousStep);
	};
	const skipIntro = () => {
		if (scene === "intro") setFlow(afterIntro);
	};
	const handleKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
		if (event.key !== "Enter" || isImeComposing(event) || isInsideButton(event.target)) return;
		event.preventDefault();
		if (event.repeat || scene === "waiting" || isLeaving) return;
		if (scene === "intro") skipIntro();
		else goNext(false);
	};
	const nextLabel = () => {
		if (flow.step !== "folder") return t("nav.continue");
		if (folder.isOpening) return t("nav.opening");
		return folder.choice ? t("nav.open") : t("nav.chooseFolder");
	};

	return (
		<MotionConfig reducedMotion="user">
			<m.div
				ref={focusLayer}
				className="onboardingLayer"
				tabIndex={-1}
				initial={canPlayIntro ? { opacity: 0 } : false}
				variants={LAYER_VARIANTS}
				animate={isLeaving ? "leave" : "stay"}
				onAnimationComplete={(definition) => {
					if (definition === "leave") onExited();
				}}
				onPointerDown={skipIntro}
				onKeyDown={handleKeyDown}
			>
				<OnboardingField view={view} folder={folder} onIntroEnd={() => setFlow(afterIntro)} />
				<ProgressStar flow={flow} isLeaving={isLeaving} />
				<OnboardingSteps
					scene={scene}
					flow={flow}
					folder={folder}
					onLook={(closeUp) => setFlow((current) => ({ ...current, closeUp }))}
				/>
				<div
					aria-hidden="true"
					className="onboardingDragStrip"
					data-tauri-drag-region
					onMouseDown={onWindowDragMouseDown}
				/>
				<OnboardingNav
					view={view}
					label={nextLabel()}
					isBusy={folder.isOpening || folder.isPicking}
					onNext={goNext}
					onBack={goBack}
					onSkip={() => setFlow(skipToFolder)}
				/>
			</m.div>
		</MotionConfig>
	);
}
