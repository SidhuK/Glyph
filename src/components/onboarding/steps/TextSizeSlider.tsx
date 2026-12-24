const MIN_TEXT_SIZE = 13;
const MAX_TEXT_SIZE = 22;
const THUMB_SIZE = 20;

interface TextSizeSliderProps {
	id: string;
	value: number;
	onChange: (size: number) => void;
}

export function TextSizeSlider({ id, value, onChange }: TextSizeSliderProps) {
	const shown = Math.min(MAX_TEXT_SIZE, Math.max(MIN_TEXT_SIZE, value));
	const share = (shown - MIN_TEXT_SIZE) / (MAX_TEXT_SIZE - MIN_TEXT_SIZE);
	const filled = `calc(${share * 100}% + ${THUMB_SIZE * (0.5 - share)}px)`;

	return (
		<div className="onboardingSlider">
			<div className="onboardingSliderTrack">
				<span className="onboardingSliderRail" aria-hidden="true">
					<span style={{ width: filled }} />
				</span>
				<input
					id={id}
					type="range"
					className="onboardingRange"
					min={MIN_TEXT_SIZE}
					max={MAX_TEXT_SIZE}
					value={shown}
					onChange={(event) => onChange(event.currentTarget.valueAsNumber)}
				/>
			</div>
			<output htmlFor={id}>{value}</output>
		</div>
	);
}
