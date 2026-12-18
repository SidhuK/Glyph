import { m, useReducedMotion } from "motion/react";
import { useState } from "react";
import { cn } from "@/lib/utils";
import {
	priorityOptionFromValue,
	priorityRank,
	priorityToneStyle,
} from "../../lib/priorityProperties";

const BARS = [
	{ x: 1.5, height: 5 },
	{ x: 5.75, height: 8 },
	{ x: 10, height: 11 },
] as const;

const BAR_FILL_S = 0.09;
const BAR_STAGGER_S = 0.03;

function fillDelay(index: number, from: number, to: number): number {
	const step = to > from ? index - from : from - 1 - index;
	return Math.max(step, 0) * BAR_STAGGER_S;
}

export function DatabasePriorityBars({
	value,
	className,
}: {
	value: string | null | undefined;
	className?: string;
}) {
	const reduceMotion = useReducedMotion() ?? false;
	const isUrgent = priorityOptionFromValue(value)?.id === "urgent";
	const level = Math.max(priorityRank(value), 0);
	const [levels, setLevels] = useState({ from: level, to: level });
	if (levels.to !== level) setLevels({ from: levels.to, to: level });
	return (
		<svg
			className={cn("databasePriorityBars", className)}
			data-urgent={isUrgent ? "true" : undefined}
			style={priorityToneStyle(value)}
			viewBox="0 0 14 14"
			aria-hidden="true"
			focusable="false"
		>
			{isUrgent ? (
				<>
					<rect x="1" y="1" width="12" height="12" rx="3" />
					<path d="M7 3.9v3.7M7 10.1v.01" />
				</>
			) : (
				BARS.map((bar, index) => (
					<g key={bar.x}>
						<rect
							className="databasePriorityBar"
							x={bar.x}
							y={12.5 - bar.height}
							width={2.5}
							height={bar.height}
							rx={0.75}
						/>
						<m.rect
							className="databasePriorityBar"
							data-active="true"
							x={bar.x}
							y={12.5 - bar.height}
							width={2.5}
							height={bar.height}
							rx={0.75}
							style={{ originY: 1, transformBox: "fill-box" }}
							initial={false}
							animate={{ scaleY: index < level ? 1 : 0 }}
							transition={
								reduceMotion
									? { duration: 0 }
									: {
											duration: BAR_FILL_S,
											ease: "easeOut",
											delay: fillDelay(index, levels.from, levels.to),
										}
							}
						/>
					</g>
				))
			)}
		</svg>
	);
}
