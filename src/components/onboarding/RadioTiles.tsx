import { m } from "motion/react";
import { type ReactNode, type Ref, useId } from "react";
import { HOUSE } from "./onboardingMotion";

export interface TileOption<T extends string> {
	readonly value: T;
	readonly label: string;
	readonly picture: ReactNode;
}

type TileSize = "mode" | "workspace" | "window" | "theme" | "font" | "palette";

const TILE_GRIDS = {
	mode: { columns: 3, rowPitch: 0 },
	workspace: { columns: 2, rowPitch: 0 },
	window: { columns: 2, rowPitch: 0 },
	theme: { columns: 3, rowPitch: 102 },
	font: { columns: 3, rowPitch: 91 },
	palette: { columns: 5, rowPitch: 0 },
} as const satisfies Record<TileSize, { columns: number; rowPitch: number }>;

interface RadioTilesProps<T extends string> {
	size: TileSize;
	label: string;
	options: readonly TileOption<T>[];
	value: string;
	onSelect: (value: T, input: HTMLInputElement) => void;
	frameRef?: Ref<HTMLDivElement>;
}

export function RadioTiles<T extends string>({
	size,
	label,
	options,
	value,
	onSelect,
	frameRef,
}: RadioTilesProps<T>) {
	const id = useId();
	const { columns, rowPitch } = TILE_GRIDS[size];
	const chosen = options.findIndex((option) => option.value === value);

	return (
		<div role="radiogroup" className="onboardingTileGroup" data-size={size} aria-labelledby={id}>
			<div id={id} className="onboardingGroupLabel">
				{label}
			</div>
			<div ref={frameRef} className="onboardingTileFrame">
				<div className="onboardingTiles">
					{options.map((option) => (
						<label key={option.value} className="onboardingTile" title={option.label}>
							<input
								type="radio"
								className="onboardingHiddenInput"
								name={id}
								value={option.value}
								checked={option.value === value}
								onChange={(event) => onSelect(option.value, event.currentTarget)}
							/>
							{option.picture}
							<span className="onboardingTileName">{option.label}</span>
						</label>
					))}
					{chosen === -1 ? null : (
						<m.span
							className="onboardingRing"
							aria-hidden="true"
							initial={false}
							animate={{
								x: `${(chosen % columns) * 100}%`,
								y: Math.floor(chosen / columns) * rowPitch,
							}}
							transition={HOUSE}
						/>
					)}
				</div>
			</div>
		</div>
	);
}
