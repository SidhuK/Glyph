import { m } from "motion/react";
import { useId } from "react";
import { useTranslation } from "react-i18next";
import type { UiCornerRadiusStyle } from "../../../lib/settings";
import { HOUSE } from "../onboardingMotion";

const CORNERS = [
	{ value: "sharp", label: "layout.square", radius: 0 },
	{ value: "default", label: "layout.default", radius: 5 },
	{ value: "round", label: "layout.soft", radius: 10 },
] as const satisfies readonly { value: UiCornerRadiusStyle; label: string; radius: number }[];

interface CornersPickerProps {
	value: UiCornerRadiusStyle;
	onSelect: (corners: UiCornerRadiusStyle) => void;
}

export function CornersPicker({ value, onSelect }: CornersPickerProps) {
	const { t } = useTranslation("onboarding");
	const id = useId();
	const chosen = CORNERS.findIndex((corner) => corner.value === value);

	return (
		<div className="onboardingInline">
			<span id={id} className="onboardingInlineLabel">
				{t("layout.corners")}
			</span>
			<div className="onboardingSegments" role="radiogroup" aria-labelledby={id}>
				<m.span
					className="onboardingSegmentThumb"
					aria-hidden="true"
					initial={false}
					animate={{ x: `${chosen * 100}%` }}
					transition={HOUSE}
				/>
				{CORNERS.map((corner) => (
					<label key={corner.value} className="onboardingSegment">
						<input
							type="radio"
							className="onboardingHiddenInput"
							name={id}
							value={corner.value}
							checked={corner.value === value}
							onChange={() => onSelect(corner.value)}
						/>
						<span
							className="onboardingCorner"
							style={{ borderTopLeftRadius: corner.radius }}
							aria-hidden="true"
						/>
						{t(corner.label)}
					</label>
				))}
			</div>
		</div>
	);
}
