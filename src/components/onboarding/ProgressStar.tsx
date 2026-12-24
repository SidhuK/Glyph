import { m } from "motion/react";
import { useTranslation } from "react-i18next";
import { type OnboardingFlow, SETUP_STEPS, isSetupStep } from "./onboardingFlow";

const ARMS = [0, 1, 2, 3, 4, 5, 6, 7] as const;
const ARMS_PER_STEP = ARMS.length / SETUP_STEPS.length;

export function ProgressStar({ flow, isLeaving }: { flow: OnboardingFlow; isLeaving: boolean }) {
	const { t } = useTranslation("onboarding");
	const step = isSetupStep(flow.step) ? SETUP_STEPS.indexOf(flow.step) + 1 : 0;
	const isShown = step > 0 && !isLeaving;

	return (
		<m.div
			className="onboardingProgress"
			role="img"
			aria-label={t("nav.progress", { step, total: SETUP_STEPS.length })}
			aria-hidden={!isShown}
			initial={{ opacity: 0 }}
			animate={{ opacity: isShown ? 1 : 0 }}
			transition={
				isShown
					? { duration: 0.25, delay: isSetupStep(flow.from) ? 0 : 0.12 }
					: { duration: 0.1 }
			}
		>
			<svg viewBox="0 0 200 200" aria-hidden="true">
				{ARMS.map((arm) => (
					<rect
						key={arm}
						className="onboardingProgressArm"
						data-on={arm < step * ARMS_PER_STEP}
						x="87.5"
						y="2"
						width="25"
						height="98"
						rx="5"
						transform={`rotate(${arm * 45} 100 100)`}
					/>
				))}
			</svg>
		</m.div>
	);
}
