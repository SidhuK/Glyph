export const FOLDER_PATH =
	"M196 400H398C440 400 468 386 494 354L540 298C570 262 598 240 648 240H826C914 240 958 284 958 372V772C958 900 892 966 764 966H261C133 966 67 900 67 772V529C67 444 110 400 196 400Z";

const PAPER_GRADIENT_ID = "onboardingFolderPaper";
const LIP_GRADIENT_ID = "onboardingFolderLip";
const CLIP_ID = "onboardingFolderClip";
const MARK_ANGLES = [0, 45, 90, 135] as const;

export function FolderBack() {
	return (
		<svg className="onboardingFolderBack" viewBox="0 0 1024 1024">
			<path d={FOLDER_PATH} transform="translate(0 -34)" />
		</svg>
	);
}

export function FolderFront() {
	return (
		<svg className="onboardingFolderFront" viewBox="0 0 1024 1024">
			<defs>
				<linearGradient id={PAPER_GRADIENT_ID} x1="0" y1="0" x2="0" y2="1">
					<stop offset="0" stopColor="#fffaf3" />
					<stop offset=".55" stopColor="#fdf1e0" />
					<stop offset="1" stopColor="#f5e3ca" />
				</linearGradient>
				<linearGradient id={LIP_GRADIENT_ID} x1="0" y1="0" x2="0" y2="1">
					<stop offset="0" stopColor="#fff" />
					<stop offset=".35" stopColor="#fff" stopOpacity="0" />
					<stop offset=".93" stopColor="#b98d58" stopOpacity="0" />
					<stop offset="1" stopColor="#b98d58" stopOpacity=".35" />
				</linearGradient>
				<clipPath id={CLIP_ID}>
					<path d={FOLDER_PATH} />
				</clipPath>
			</defs>
			<path d={FOLDER_PATH} fill={`url(#${PAPER_GRADIENT_ID})`} />
			<g clipPath={`url(#${CLIP_ID})`}>
				<path d={FOLDER_PATH} fill="none" stroke={`url(#${LIP_GRADIENT_ID})`} strokeWidth="9" />
			</g>
		</svg>
	);
}

export function StarMark() {
	return (
		<svg viewBox="0 0 200 200">
			{MARK_ANGLES.map((angle) => (
				<rect
					key={angle}
					x="87.5"
					y="2"
					width="25"
					height="196"
					rx="5"
					transform={`rotate(${angle} 100 100)`}
				/>
			))}
		</svg>
	);
}
