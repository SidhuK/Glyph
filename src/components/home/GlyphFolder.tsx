import { m } from "motion/react";
import { useId } from "react";
import { AppearanceIcon } from "../AppearanceIcon";
import { GlyphStar } from "./GlyphStar";
import { FOLDER } from "./homeLayout";
import type { HomeFolder } from "./homeModel";
import { SPRING } from "./motion";

const { width: W, height: H, peek: PEEK } = FOLDER;
const SHAPE = `M0,31 C0,20 4,16 14,16 L40,16 C51,16 55,13 61,7.5 C66,2.6 70,0 79,0 L${W - 14},0 C${W - 4},0 ${W},4 ${W},14 L${W},${H - 14} C${W},${H - 4} ${W - 4},${H} ${W - 14},${H} L14,${H} C4,${H} 0,${H - 4} 0,${H - 14} Z`;

const SHEET_PLACES = {
	rest: [
		{ x: 33, y: 5, rotate: 3, opacity: 1 },
		{ x: 8, y: 12, rotate: -5, opacity: 1 },
	],
	lifted: [
		{ x: 38, y: -8, rotate: 6, opacity: 1 },
		{ x: 4, y: -2, rotate: -8, opacity: 1 },
	],
	open: [
		{ x: 32, y: 40, rotate: 0, opacity: 0 },
		{ x: 12, y: 40, rotate: 0, opacity: 0 },
	],
};
const FRONT_TILT = { rest: 0, lifted: -20, open: -38 };

type FolderPose = keyof typeof FRONT_TILT;

export interface FolderSheet {
	path: string;
	title: string;
	text: string;
}

interface GlyphFolderProps {
	folder: HomeFolder;
	sheets: FolderSheet[];
	pose: FolderPose;
	scale: number;
}

export function GlyphFolder({ folder, sheets, pose, scale }: GlyphFolderProps) {
	const id = useId();
	return (
		<span
			className="glyphFolder"
			data-color={folder.color ?? "none"}
			style={{ width: W, height: H + PEEK, zoom: scale }}
			aria-hidden="true"
		>
			<svg className="glyphFolderBack" width={W} height={H} style={{ top: PEEK - 8 }}>
				<path d={SHAPE} />
			</svg>
			{sheets.map((sheet, index) => (
				<m.span
					key={sheet.path}
					className="glyphFolderSheet"
					initial={false}
					animate={{
						...SHEET_PLACES[pose][sheets.length === 1 ? 0 : index],
						zIndex: sheets.length - index,
					}}
					transition={SPRING}
				>
					<strong>{sheet.title}</strong>
					<span>{sheet.text}</span>
				</m.span>
			))}
			<m.span
				className="glyphFolderFront"
				style={{ top: PEEK, width: W, height: H }}
				initial={false}
				animate={{ rotateX: FRONT_TILT[pose] }}
				transition={SPRING}
			>
				<svg width={W} height={H}>
					<defs>
						<linearGradient id={`${id}f`} x1="0" y1="0" x2="0.25" y2="1">
							<stop offset="0" className="glyphFolderLight" />
							<stop offset="0.55" className="glyphFolderBody" />
							<stop offset="1" className="glyphFolderShade" />
						</linearGradient>
						<linearGradient id={`${id}r`} x1="0" y1="0" x2="0" y2="1">
							<stop offset="0" stopColor="white" stopOpacity="0.85" />
							<stop offset="0.5" stopColor="white" stopOpacity="0.25" />
							<stop offset="1" stopColor="white" stopOpacity="0.35" />
						</linearGradient>
						<clipPath id={`${id}c`}>
							<path d={SHAPE} />
						</clipPath>
					</defs>
					<path d={SHAPE} fill={`url(#${id}f)`} />
					<path
						d={SHAPE}
						fill="none"
						stroke={`url(#${id}r)`}
						strokeWidth="3"
						clipPath={`url(#${id}c)`}
					/>
				</svg>
				<span className="glyphFolderMark" data-chosen={folder.icon ? "true" : undefined}>
					{folder.icon ? <AppearanceIcon iconName={folder.icon} size="24px" /> : <GlyphStar />}
				</span>
			</m.span>
		</span>
	);
}
