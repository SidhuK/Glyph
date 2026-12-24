import { HugeiconsIcon } from "@/components/HugeiconsIcon";
import { ArrowLeft02Icon, SidebarLeftIcon } from "@hugeicons/core-free-icons";
import { m } from "motion/react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { useOnboardingSettings } from "../OnboardingSettings";
import { isPreviewStep } from "../onboardingFlow";
import { ENDING, GLIDE, GROW, HOUSE, INSTANT, delayed, timingFor } from "../onboardingMotion";
import {
	type OnboardingView,
	previewGrowth,
	previewPose,
	showsPageOnly,
} from "../onboardingStage";
import { PreviewList } from "./PreviewList";
import { PreviewNote } from "./PreviewNote";
import { PreviewSidebar } from "./PreviewSidebar";

const SIDEBAR_WIDTH = 232;
const LIST_WIDTH = 290;
const CRUMB_GUTTER = 16;
const CRUMB_GUTTER_BESIDE_LIGHTS = 92;

function motionFor({ scene, from, instant }: OnboardingView) {
	const { climbs, climb, tuck } = timingFor(scene, from);
	const emerges = climbs || scene === "reveal";
	const delay = scene === "reveal" ? ENDING.climb : climb;
	const panes = emerges ? INSTANT : GLIDE;
	const base = tuck > 0 ? HOUSE : GLIDE;
	const fade = scene === "folder" ? { duration: 0.1, delay: 0.2 } : { duration: 0.08, delay: tuck };
	return {
		panes,
		size: instant ? INSTANT : panes,
		move: instant ? INSTANT : emerges ? delayed(GROW, delay) : base,
		fade: emerges ? { duration: 0.09, delay } : fade,
	};
}

function FadingContent({ isGone, children }: { isGone: boolean; children: ReactNode }) {
	return (
		<m.div
			className="onboardingPreviewFade"
			initial={false}
			animate={{ opacity: isGone ? 0 : 1 }}
			transition={{ duration: 0.18, delay: isGone ? ENDING.contentFade : 0 }}
		>
			{children}
		</m.div>
	);
}

export function PreviewWindow({ view }: { view: OnboardingView }) {
	const { t } = useTranslation("onboarding");
	const { hasNoteList } = useOnboardingSettings();
	const { noteGutter, ...pose } = previewPose(view);
	const { move, size, panes, fade } = motionFor(view);
	const isGrowing = view.scene === "reveal";
	const isPageOnly = showsPageOnly(view);
	const isVisible = isPreviewStep(view.scene) || isGrowing;

	return (
		<m.div
			className="onboardingPreviewGrowth"
			inert
			initial={false}
			animate={previewGrowth(view)}
			transition={view.instant ? INSTANT : delayed(GROW, isGrowing ? ENDING.grow : 0)}
		>
			<m.div
				className="onboardingPreview"
				initial={false}
				animate={{ ...pose, opacity: isVisible ? 1 : 0 }}
				transition={{ ...move, width: size, height: size, opacity: fade }}
			>
				<div className="onboardingLights">
					<i />
					<i />
					<i />
				</div>
				<m.div
					className="onboardingPreviewSidebar"
					initial={false}
					animate={{ width: isPageOnly ? 0 : SIDEBAR_WIDTH }}
					transition={panes}
				>
					<FadingContent isGone={isGrowing}>
						<PreviewSidebar />
					</FadingContent>
				</m.div>
				<div className="onboardingPreviewContent">
					<m.div
						className="onboardingPreviewList"
						initial={false}
						animate={{ width: hasNoteList && !isPageOnly ? LIST_WIDTH : 0 }}
						transition={panes}
					>
						<FadingContent isGone={isGrowing}>
							<PreviewList />
						</FadingContent>
					</m.div>
					<div className="onboardingPreviewEditor">
						<FadingContent isGone={isGrowing}>
							<m.div
								className="onboardingPreviewCrumbs"
								initial={false}
								animate={{ paddingLeft: isPageOnly ? CRUMB_GUTTER_BESIDE_LIGHTS : CRUMB_GUTTER }}
								transition={panes}
							>
								<HugeiconsIcon icon={ArrowLeft02Icon} size={16} />
								<b>{t("preview.notes.walk.title")}</b>
								<HugeiconsIcon icon={SidebarLeftIcon} size={16} />
							</m.div>
							<m.div
								className="onboardingPreviewNote"
								initial={false}
								animate={{ paddingRight: noteGutter }}
								transition={size}
							>
								<PreviewNote />
							</m.div>
						</FadingContent>
					</div>
				</div>
			</m.div>
		</m.div>
	);
}
