import { m } from "motion/react";
import { useTranslation } from "react-i18next";
import painting from "../../assets/onboarding-painting.jpg";
import { GLIDE, HOUSE, delayed } from "./onboardingMotion";
import type { OnboardingView } from "./onboardingStage";
import type { FolderPose } from "./useOnboardingFolder";

interface PaperSpot {
	readonly x: number;
	readonly y: number;
	readonly rotate: number;
}

const TUCKED_PAPER = { x: 0, y: 30, rotate: 0, opacity: 0 };
const PAPERS = ["lines", "photo", "page", "day"] as const;
const PAPER_LINES = [0, 1, 2, 3] as const;

type Paper = (typeof PAPERS)[number];

const PAPER_SPOTS: Record<FolderPose, Partial<Record<Paper, PaperSpot>>> = {
	closed: {},
	daily: { day: { x: 62, y: -112, rotate: 4 } },
	full: {
		lines: { x: -70, y: -92, rotate: -8 },
		photo: { x: 2, y: -146, rotate: 1.5 },
		page: { x: 74, y: -118, rotate: 7 },
	},
	fullDaily: {
		photo: { x: 40, y: -150, rotate: 3 },
		page: { x: 84, y: -112, rotate: 9 },
		day: { x: -40, y: -98, rotate: -5 },
	},
};

function PaperFace({ paper }: { paper: Paper }) {
	const { t, i18n } = useTranslation("onboarding");
	if (paper === "photo") {
		return (
			<>
				<span className="onboardingPaperTitle">{t("preview.notes.walk.title")}</span>
				<img src={painting} alt="" />
			</>
		);
	}
	const lines = paper === "day" ? PAPER_LINES.slice(1) : PAPER_LINES;
	return (
		<>
			{paper === "day" ? (
				<span className="onboardingPaperTitle">
					{new Date().toLocaleDateString(i18n.language, {
						weekday: "long",
						day: "numeric",
						month: "long",
					})}
				</span>
			) : null}
			{lines.map((line) => (
				<span key={line} className="onboardingPaperLine" />
			))}
		</>
	);
}

export function FolderPapers({ view, pose }: { view: OnboardingView; pose: FolderPose }) {
	const spots: Partial<Record<Paper, PaperSpot>> =
		view.scene === "folder" ? PAPER_SPOTS[pose] : {};
	return PAPERS.map((paper, order) => {
		const spot = spots[paper];
		const delay = order * 0.04;
		return (
			<m.div
				key={paper}
				className="onboardingPaper"
				data-paper={paper}
				initial={false}
				animate={spot ? { ...spot, opacity: 1 } : TUCKED_PAPER}
				transition={
					spot
						? { ...delayed(GLIDE, delay), opacity: { duration: 0.12, delay } }
						: { ...HOUSE, opacity: { duration: 0.16 } }
				}
			>
				<PaperFace paper={paper} />
			</m.div>
		);
	});
}
