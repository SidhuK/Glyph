import { m, useIsPresent } from "motion/react";
import { type ReactNode, useId } from "react";
import { useTranslation } from "react-i18next";
import type { SetupStep } from "../onboardingFlow";
import { EASE_OUT } from "../onboardingMotion";

const RISE_DISTANCE = 8;
const RISE_STAGGER = 0.04;

export interface PaneEntrance {
	readonly forward: boolean;
	readonly delay: number;
}

interface StepPaneProps {
	step: "welcome" | SetupStep;
	entrance: PaneEntrance;
	children?: ReactNode;
	footer?: ReactNode;
}

function focusHeading(heading: HTMLHeadingElement | null) {
	heading?.focus({ preventScroll: true });
}

function riseIn({ forward, delay }: PaneEntrance, order: number) {
	return {
		initial: { opacity: 0, y: forward ? RISE_DISTANCE : -RISE_DISTANCE },
		animate: { opacity: 1, y: 0 },
		transition: { duration: 0.34, ease: EASE_OUT, delay: delay + order * RISE_STAGGER },
	};
}

export function StepPane({ step, entrance, children, footer }: StepPaneProps) {
	const { t } = useTranslation("onboarding");
	const isPresent = useIsPresent();
	const headingId = useId();

	return (
		<m.section
			className="onboardingPane"
			data-step={step}
			aria-labelledby={headingId}
			inert={!isPresent}
			initial={{ opacity: 1 }}
			animate={{ opacity: 1 }}
			exit={{ opacity: 0 }}
			transition={{ duration: 0.11, ease: "easeOut" }}
		>
			<m.div className="onboardingPaneHead" {...riseIn(entrance, 0)}>
				<h1
					id={headingId}
					ref={isPresent ? focusHeading : null}
					tabIndex={-1}
					className="onboardingTitle"
				>
					{t(`${step}.title`)}
				</h1>
				<p className="onboardingSubtitle">{t(`${step}.body`)}</p>
			</m.div>
			{children ? (
				<m.div className="onboardingPanel" {...riseIn(entrance, 1)}>
					{children}
				</m.div>
			) : null}
			{footer ? <m.div {...riseIn(entrance, 2)}>{footer}</m.div> : null}
		</m.section>
	);
}
