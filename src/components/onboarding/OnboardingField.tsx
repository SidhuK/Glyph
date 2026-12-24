import { m } from "motion/react";
import { useTranslation } from "react-i18next";
import { FolderArt } from "./FolderArt";
import { ENDING, GLIDE, GROW, delayed, timingFor } from "./onboardingMotion";
import { type OnboardingView, fieldBox } from "./onboardingStage";
import { PreviewWindow } from "./preview/PreviewWindow";
import type { OnboardingFolder } from "./useOnboardingFolder";

interface OnboardingFieldProps {
	view: OnboardingView;
	folder: OnboardingFolder;
	onIntroEnd: () => void;
}

const LABEL_BELOW_CENTER = 184;

export function OnboardingField({ view, folder, onIntroEnd }: OnboardingFieldProps) {
	const { t } = useTranslation("onboarding");
	const { scene, from, stage } = view;
	const { tuck } = timingFor(scene, from);
	const isBlue = scene === "waiting" || scene === "intro" || scene === "welcome";
	const isEnding = scene === "reveal";
	const isShown = isBlue || isEnding || stage.isWide;
	const hasLabel = scene === "folder";
	const place = folder.draft.keepDailyNote
		? t("folder.withDaily", { location: folder.location })
		: folder.location;

	return (
		<>
			<m.div
				className="onboardingIconShadow"
				aria-hidden="true"
				initial={false}
				animate={{ opacity: scene === "welcome" ? 1 : 0 }}
				transition={
					scene === "welcome" ? { duration: 0.4, delay: 0.3 + tuck } : { duration: 0.08 }
				}
			/>
			<m.div
				className="onboardingField"
				data-staged={!isBlue}
				initial={false}
				animate={{ ...fieldBox(view), opacity: isShown ? 1 : 0 }}
				transition={{
					...(isEnding ? delayed(GROW, ENDING.climb) : delayed(GLIDE, tuck)),
					opacity: { duration: 0.18 },
				}}
			>
				<div className="onboardingStage" />
				<m.div
					className="onboardingBlue"
					initial={false}
					animate={{ opacity: isBlue ? 1 : 0 }}
					transition={{ duration: 0.36, ease: "easeOut", delay: tuck }}
				/>
				<div className="onboardingGrain" />
				<FolderArt view={view} pose={folder.pose} onIntroEnd={onIntroEnd}>
					<PreviewWindow view={view} />
				</FolderArt>
				<m.div
					className="onboardingFolderLabel"
					style={{ top: `calc(50% + ${LABEL_BELOW_CENTER * stage.scale}px)` }}
					inert={!hasLabel}
					initial={false}
					animate={{ opacity: hasLabel ? 1 : 0 }}
					transition={hasLabel ? { duration: 0.25, delay: 0.12 } : { duration: 0.1 }}
				>
					<b>{folder.choice ? folder.title : t("folder.chooseToBegin")}</b>
					<span>{folder.choice ? place : null}</span>
				</m.div>
				<div className="onboardingHair" />
			</m.div>
		</>
	);
}
