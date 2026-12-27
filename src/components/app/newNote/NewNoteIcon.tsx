import { useId } from "react";
import type { HopFrame } from "./hopFrame";

const SPARKS = [
	{ color: "var(--glyph-inline-color-blue)", degrees: 215 },
	{ color: "var(--glyph-inline-color-orange)", degrees: 305 },
	{ color: "var(--glyph-inline-color-red)", degrees: 50 },
] as const;

export function NewNoteIcon({ frame }: { frame: HopFrame }) {
	const sheenId = useId();
	return (
		<span className="newNoteIcon" aria-hidden="true">
			<span
				className="newNoteIconShadow"
				style={{
					opacity: 0.26 * frame.airborne,
					transform: `scaleX(${1 - 0.25 * frame.airborne})`,
				}}
			/>
			<svg
				viewBox="-12 -12 24 24"
				fill="none"
				style={{ transform: frame.transform, filter: frame.filter }}
			>
				<defs>
					<linearGradient id={sheenId} x1="0" y1="0" x2="0" y2="1">
						<stop offset="0" stopColor="white" stopOpacity="0.2" />
						<stop offset="0.7" stopColor="white" stopOpacity="0" />
					</linearGradient>
				</defs>
				{SPARKS.map(({ color, degrees }) => (
					<circle
						key={color}
						cx={frame.sparkDistance}
						r="1.5"
						fill={color}
						opacity={frame.sparkOpacity}
						transform={`rotate(${degrees})`}
					/>
				))}
				<g opacity={frame.sheetOpacity}>
					<path d={frame.sheetPath} style={{ fill: frame.color }} />
					<path d={frame.sheetPath} fill={`url(#${sheenId})`} />
					<path
						d="M3.2 -10.9V-7.2Q3.2 -5.3 5.1 -5.3H8.8Z"
						fill="white"
						opacity={0.5 * frame.pageFoldOpacity}
					/>
					<path
						d="M10 4.2H6.2Q4.2 4.2 4.2 6.2V10Z"
						fill="var(--new-note-sticky-ink)"
						opacity={0.26 * frame.stickyPeelOpacity}
					/>
				</g>
				<path
					d={frame.inkPath}
					strokeLinecap="round"
					strokeLinejoin="round"
					style={{ stroke: frame.inkColor, strokeWidth: frame.inkWidth }}
				/>
			</svg>
		</span>
	);
}
