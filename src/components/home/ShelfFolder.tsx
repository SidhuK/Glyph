import { type Variants, m } from "motion/react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { type FolderSheet, GlyphFolder } from "./GlyphFolder";
import { FOLDER, type Spot } from "./homeLayout";
import type { HomeFolder } from "./homeModel";
import { SPRING } from "./motion";

const FADED = 0.32;

interface ShelfFolderProps {
	folder: HomeFolder;
	sheets: FolderSheet[];
	count: number;
	spot: Spot;
	scale: number;
	entry: Spot | null;
	onOpen: () => void;
	onGlance: (on: boolean) => void;
}

export function ShelfFolder({
	folder,
	sheets,
	count,
	spot,
	scale,
	entry,
	onOpen,
	onGlance,
}: ShelfFolderProps) {
	const { t } = useTranslation("shell");
	const [lifted, setLifted] = useState(false);
	const lift = (on: boolean) => {
		setLifted(on);
		onGlance(on);
	};
	const tuckedInto = (door: Spot | null) =>
		door
			? {
					x: door.x - (FOLDER.width * scale) / 2,
					y: door.y - (FOLDER.peek + FOLDER.height / 2) * scale,
					scale: 0.4,
					opacity: 0,
				}
			: { scale: 0.94, opacity: 0 };
	const variants: Variants = {
		leave: (door: Spot | null) => ({
			...tuckedInto(door),
			pointerEvents: "none",
			transition: { ...SPRING, opacity: { duration: 0.14 } },
		}),
	};
	return (
		<m.button
			type="button"
			className="shelfFolder"
			style={{ width: FOLDER.width * scale }}
			variants={variants}
			initial={{ x: spot.x, y: spot.y, ...tuckedInto(entry) }}
			animate={{ x: spot.x, y: spot.y, scale: 1, opacity: count === 0 ? FADED : 1 }}
			exit="leave"
			transition={{ ...SPRING, opacity: { duration: 0.18 } }}
			aria-label={t("home.folderLabel", { name: folder.name, count })}
			onClick={onOpen}
			onPointerEnter={() => lift(true)}
			onPointerLeave={() => lift(false)}
			onFocus={(event) => lift(event.currentTarget.matches(":focus-visible"))}
			onBlur={() => lift(false)}
		>
			<GlyphFolder
				folder={folder}
				sheets={sheets}
				scale={scale}
				pose={lifted ? "lifted" : "rest"}
			/>
			<span className="shelfName">{folder.name}</span>
			<span className="shelfCount">{t("home.noteCount", { count })}</span>
		</m.button>
	);
}
