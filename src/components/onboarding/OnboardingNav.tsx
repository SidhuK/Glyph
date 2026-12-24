import { HugeiconsIcon } from "@/components/HugeiconsIcon";
import { ArrowLeft02Icon, ArrowRight02Icon } from "@hugeicons/core-free-icons";
import { m } from "motion/react";
import { type MouseEvent, useCallback, useState } from "react";
import { useTranslation } from "react-i18next";
import { isPreviewStep } from "./onboardingFlow";
import { EASE_OUT, GLIDE, HOUSE, INSTANT } from "./onboardingMotion";
import type { OnboardingView } from "./onboardingStage";

const PANE_LEFT = 36;
const PANE_WIDTH = 360;
const SKIP_PADDING = 12;
const NAV_ABOVE_BOTTOM = 68;
const WELCOME_NAV_BELOW_CENTER = 86;
const WELCOME_SKIP_BELOW_CENTER = 130;
const BACK_SLOT_WIDTH = 44;

interface OnboardingNavProps {
	view: OnboardingView;
	label: string;
	isBusy: boolean;
	onNext: (isRepeat: boolean) => void;
	onBack: () => void;
	onSkip: () => void;
}

function places({ scene, stage }: OnboardingView) {
	const { width, height } = stage.window;
	const middle = height / 2;
	if (scene === "waiting" || scene === "intro" || scene === "welcome") {
		return {
			nav: { x: width / 2, y: middle + WELCOME_NAV_BELOW_CENTER },
			navShift: "-50%",
			skip: { x: width / 2, y: middle + WELCOME_SKIP_BELOW_CENTER },
			skipShift: "-50%",
		};
	}
	const left = stage.isWide ? PANE_LEFT : (width - PANE_WIDTH) / 2;
	const y = height - NAV_ABOVE_BOTTOM;
	return {
		nav: { x: left, y },
		navShift: "0%",
		skip: { x: left + PANE_WIDTH + SKIP_PADDING, y },
		skipShift: "-100%",
	};
}

interface LabelWidths {
	readonly before: number | null;
	readonly after: number | null;
}

function useLabelWidths() {
	const [widths, setWidths] = useState<LabelWidths>({ before: null, after: null });
	const measure = useCallback((label: HTMLSpanElement | null) => {
		if (!label) return;
		const after = label.offsetWidth;
		setWidths((current) =>
			current.after === after ? current : { before: current.after, after },
		);
	}, []);
	const resize =
		widths.before === null || widths.after === null
			? undefined
			: { width: [widths.before, widths.after] };
	return { resize, measure };
}

export function OnboardingNav({
	view,
	label,
	isBusy,
	onNext,
	onBack,
	onSkip,
}: OnboardingNavProps) {
	const { t } = useTranslation("onboarding");
	const labelWidths = useLabelWidths();
	const { scene, from, instant } = view;
	const { nav, navShift, skip, skipShift } = places(view);
	const isActive = scene === "welcome" || scene === "folder" || isPreviewStep(scene);
	const hasBack = scene !== "waiting" && scene !== "intro" && scene !== "welcome";
	const hasSkip = isActive && scene !== "folder";
	const isEntering = scene === "welcome" && from === "intro";
	const move = instant ? INSTANT : GLIDE;
	const fade = (order: number) => {
		if (isEntering) return { duration: 0.34, ease: EASE_OUT, delay: 0.24 + order * 0.04 };
		return { duration: isActive ? 0.2 : 0.12 };
	};
	const goNext = (event: MouseEvent) => onNext(event.detail > 1);

	return (
		<>
			<m.div
				className="onboardingNav"
				inert={!isActive}
				initial={{ ...nav, opacity: 0 }}
				animate={{ ...nav, opacity: isActive ? 1 : 0 }}
				transition={{ ...move, opacity: fade(0) }}
			>
				<m.div
					className="onboardingNavRow"
					initial={{ x: navShift }}
					animate={{ x: navShift }}
					transition={move}
				>
					<m.span
						className="onboardingBackSlot"
						inert={!hasBack}
						initial={false}
						animate={{ width: hasBack ? BACK_SLOT_WIDTH : 0, opacity: hasBack ? 1 : 0 }}
						transition={{ ...move, opacity: { duration: 0.2 } }}
					>
						<button
							type="button"
							className="onboardingBack"
							aria-label={t("nav.back")}
							disabled={isBusy}
							onClick={onBack}
						>
							<HugeiconsIcon
								icon={ArrowLeft02Icon}
								size={18}
								strokeWidth={1.7}
								aria-hidden="true"
							/>
						</button>
					</m.span>
					<button
						type="button"
						className="onboardingGo"
						aria-disabled={isBusy}
						aria-busy={isBusy}
						onClick={goNext}
					>
						<m.span
							className="onboardingGoLabel"
							initial={false}
							animate={labelWidths.resize}
							transition={HOUSE}
						>
							<m.span
								key={label}
								ref={labelWidths.measure}
								className="onboardingGoText"
								initial={{ opacity: 0, filter: "blur(2px)" }}
								animate={{ opacity: 1, filter: "blur(0px)" }}
								transition={{ duration: 0.16, ease: "easeOut" }}
							>
								{label}
							</m.span>
						</m.span>
						<HugeiconsIcon icon={ArrowRight02Icon} size={18} strokeWidth={1.7} aria-hidden="true" />
					</button>
				</m.div>
			</m.div>
			<m.div
				className="onboardingSkipPlace"
				inert={!hasSkip}
				initial={{ ...skip, opacity: 0 }}
				animate={{ ...skip, opacity: hasSkip ? 1 : 0 }}
				transition={{ ...move, opacity: fade(1) }}
			>
				<m.div initial={{ x: skipShift }} animate={{ x: skipShift }} transition={move}>
					<button type="button" className="onboardingSkip" onClick={onSkip}>
						{t("nav.skip")}
					</button>
				</m.div>
			</m.div>
		</>
	);
}
