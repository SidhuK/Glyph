import { m } from "motion/react";
import type { ReactNode } from "react";
import { FolderPapers } from "./FolderPapers";
import { FolderBack, FolderFront, StarMark } from "./FolderShape";
import { isPreviewStep } from "./onboardingFlow";
import {
	ENDING,
	GLIDE,
	GROW,
	HOUSE,
	INSTANT,
	INTRO,
	delayed,
	timingFor,
} from "./onboardingMotion";
import { type OnboardingView, folderDrop, folderSeat } from "./onboardingStage";
import type { FolderPose } from "./useOnboardingFolder";

const FOLDER_TILT = { closed: 0, daily: -9, full: -15, fullDaily: -15 } as const satisfies Record<
	FolderPose,
	number
>;

function tiltFor({ scene }: OnboardingView, pose: FolderPose): number {
	if (scene === "folder") return FOLDER_TILT[pose];
	if (scene === "reveal") return -38;
	return isPreviewStep(scene) ? -34 : 0;
}

interface FolderLayerProps {
	view: OnboardingView;
	onIntroEnd?: () => void;
	children: ReactNode;
}

function FolderLayer({ view, onIntroEnd, children }: FolderLayerProps) {
	const { scene, from, instant } = view;
	const timing = timingFor(scene, from);
	const seat = folderSeat(view);
	const drop = folderDrop(view);
	const beforeIntro: OnboardingView = { ...view, scene: "waiting" };
	const dropSpring = () => {
		if (instant) return INSTANT;
		if (scene === "intro") return INTRO.rise;
		if (scene === "reveal") return delayed(GROW, ENDING.grow);
		return delayed(scene === "welcome" ? HOUSE : GLIDE, timing.drop);
	};
	const seatSpring = () => {
		if (instant) return INSTANT;
		return scene === "intro" ? INTRO.punch : delayed(GLIDE, timing.tuck);
	};

	return (
		<m.div
			className="onboardingFolderLayer"
			aria-hidden="true"
			initial={{ y: folderDrop(beforeIntro) }}
			animate={{ y: drop }}
			transition={dropSpring()}
		>
			<m.div
				className="onboardingFolderSeat"
				initial={folderSeat(beforeIntro)}
				variants={{ [scene]: seat }}
				animate={scene}
				transition={seatSpring()}
				onAnimationComplete={(definition) => {
					if (definition === "intro") onIntroEnd?.();
				}}
			>
				{children}
			</m.div>
		</m.div>
	);
}

interface FolderArtProps {
	view: OnboardingView;
	pose: FolderPose;
	onIntroEnd: () => void;
	children: ReactNode;
}

export function FolderArt({ view, pose, onIntroEnd, children }: FolderArtProps) {
	const { scene, from } = view;
	const { tuck } = timingFor(scene, from);
	const isStarOut =
		scene === "intro" ||
		scene === "welcome" ||
		(scene === "folder" && (pose === "closed" || pose === "daily"));
	const isIntro = scene === "intro";

	return (
		<>
			<FolderLayer view={view}>
				<FolderBack />
				<FolderPapers view={view} pose={pose} />
			</FolderLayer>
			{children}
			<FolderLayer view={view} onIntroEnd={onIntroEnd}>
				<m.div
					className="onboardingFolderTilt"
					style={{ transformPerspective: 1500 }}
					initial={false}
					animate={{ rotateX: tiltFor(view, pose) }}
					transition={delayed(GLIDE, tuck)}
				>
					<FolderFront />
				</m.div>
			</FolderLayer>
			<FolderLayer view={view}>
				<m.div
					className="onboardingFolderStar"
					initial={{ opacity: 0, scale: 0.6, rotate: -70 }}
					animate={
						scene === "waiting"
							? { opacity: 0, scale: 0.6, rotate: -70 }
							: { opacity: isStarOut ? 1 : 0, scale: 1, rotate: 0 }
					}
					transition={{
						...(isIntro ? INTRO.star : delayed(HOUSE, tuck)),
						opacity: isIntro ? INTRO.starFade : { duration: 0.12, delay: tuck },
					}}
				>
					<StarMark />
				</m.div>
			</FolderLayer>
		</>
	);
}
