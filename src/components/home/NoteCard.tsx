import { type Variants, m } from "motion/react";
import { memo } from "react";
import { prefetchNote } from "../../lib/navigationPrefetch";
import type { FileTreeAppearance, NoteTaskSummary } from "../../lib/tauri";
import { AppearanceIcon } from "../AppearanceIcon";
import { TaskProgressIndicator } from "../checklists/TaskProgressIndicator";
import type { EditorTextColor } from "../editor/textColors";
import { FolioNoteStatusIcon } from "../folio/FolioNoteStatusIcon";
import type { FolioItem } from "../folio/useFolioNotes";
import { HomeLines } from "./HomeLines";
import { MiniFolder } from "./MiniFolder";
import type { CardSpot, Spot } from "./homeLayout";
import { isInside } from "./homeModel";
import { SPRING } from "./motion";

const SETTLE_STEP = 0.014;
const LAST_STEP = 12;

export interface CardExit {
	flying: boolean;
	door: Spot | null;
	leftPlace: string | null;
}

interface NoteCardProps {
	note: FolioItem;
	title: string;
	age: string | null;
	preview: string | null;
	index: number;
	spot: CardSpot;
	width: number;
	flying: boolean;
	mouth: Spot | null;
	folderName: string | null;
	folderColor: EditorTextColor | null;
	appearance: FileTreeAppearance | undefined;
	tasks: NoteTaskSummary | undefined;
	showStatus: boolean;
	statusColors: Record<string, EditorTextColor>;
	onOpen: (path: string) => void;
}

export const NoteCard = memo(function NoteCard({
	note,
	title,
	age,
	preview,
	index,
	spot,
	width,
	flying,
	mouth,
	folderName,
	folderColor,
	appearance,
	tasks,
	showStatus,
	statusColors,
	onOpen,
}: NoteCardProps) {
	const tuckedInto = (door: Spot | null) =>
		door
			? { x: door.x - width / 2, y: door.y - spot.height / 2, scale: 0.3, opacity: 0 }
			: { x: spot.x, y: spot.y + 14, scale: 0.97, opacity: 0 };
	const tilt = mouth ? (index % 2 ? 7 : -7) : 0;
	const delay = flying ? Math.min(index, LAST_STEP) * SETTLE_STEP : 0;
	const variants: Variants = {
		leave: ({ flying: leaves, door, leftPlace }: CardExit) => {
			if (!leaves) return { opacity: 0, transition: { duration: 0 } };
			const returns = door && isInside(note.note_path, leftPlace);
			return {
				...(returns ? tuckedInto(door) : { opacity: 0 }),
				pointerEvents: "none",
				transition: { ...SPRING, opacity: { duration: 0.12, delay: returns ? 0.1 : 0 } },
			};
		},
	};
	const prefetch = () => {
		if (note.is_markdown) prefetchNote(note.note_path);
	};
	return (
		<m.button
			type="button"
			className="noteCard"
			style={{ width, height: spot.height }}
			variants={variants}
			initial={flying ? { ...tuckedInto(mouth), rotate: tilt } : false}
			animate={{ x: spot.x, y: spot.y, scale: 1, opacity: 1, rotate: 0 }}
			exit="leave"
			transition={{ ...SPRING, delay, opacity: { duration: 0.1, delay } }}
			onPointerEnter={prefetch}
			onFocus={prefetch}
			onClick={() => onOpen(note.note_path)}
		>
			<span className="noteCardTitle" data-tint={appearance?.color ?? undefined}>
				{appearance?.icon ? <AppearanceIcon iconName={appearance.icon} size="16px" /> : null}
				<span className="noteCardName">{title}</span>
				{showStatus ? <FolioNoteStatusIcon status={note.status} colors={statusColors} /> : null}
			</span>
			{preview === null ? null : <HomeLines preview={preview} cut={spot.cut} />}
			{spot.hasFoot ? (
				<span className="noteCardFoot">
					{age === null ? null : <span className="noteCardAge">{age}</span>}
					{folderName ? (
						<span className="noteCardPlace">
							<MiniFolder color={folderColor} />
							{folderName}
						</span>
					) : null}
					{tasks ? <TaskProgressIndicator summary={tasks} className="noteCardTasks" /> : null}
				</span>
			) : null}
		</m.button>
	);
});
