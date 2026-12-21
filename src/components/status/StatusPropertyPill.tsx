import { AnimatePresence, m, useReducedMotion } from "motion/react";
import { useTranslation } from "react-i18next";
import { statusTextStyle } from "../../lib/statusProperties";
import type { EditorTextColor } from "../editor/textColors";
import { StatusIcon } from "./StatusIcon";
import { statusDisplayLabel } from "./propertyOptionLabels";

const LABEL_ROLL_IN = { duration: 0.18, ease: [0.22, 1, 0.36, 1] } as const;
const LABEL_ROLL_OUT = { duration: 0.12, ease: "easeIn" } as const;

interface StatusPropertyPillProps {
	value: string | null | undefined;
	colors?: Record<string, EditorTextColor>;
	className?: string;
}

export function StatusPropertyPill({ value, colors = {}, className }: StatusPropertyPillProps) {
	const { t } = useTranslation("shell");
	const reduceMotion = useReducedMotion() ?? false;
	const label = statusDisplayLabel(value, t);
	if (!label) return null;
	return (
		<span
			className={["propertyValueText", className].filter(Boolean).join(" ")}
			data-property-kind="status"
			style={statusTextStyle(value, colors)}
			title={label}
		>
			<StatusIcon value={value} className="propertyValueTextIcon" />
			<span className="propertyValueRoll">
				<AnimatePresence initial={false} mode="popLayout">
					<m.span
						key={label}
						initial={reduceMotion ? false : { y: 8, opacity: 0 }}
						animate={{ y: 0, opacity: 1, filter: "blur(0px)", transition: LABEL_ROLL_IN }}
						exit={
							reduceMotion
								? { opacity: 0, transition: { duration: 0 } }
								: { y: -8, opacity: 0, filter: "blur(2px)", transition: LABEL_ROLL_OUT }
						}
					>
						{label}
					</m.span>
				</AnimatePresence>
			</span>
		</span>
	);
}
