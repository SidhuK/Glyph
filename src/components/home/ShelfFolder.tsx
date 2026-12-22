import { m } from "motion/react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { type FolderSheet, GlyphFolder } from "./GlyphFolder";
import { FOLDER, type Spot } from "./homeLayout";
import type { HomeFolder } from "./homeModel";
import { SPRING } from "./motion";

interface ShelfFolderProps {
	folder: HomeFolder;
	sheets: FolderSheet[];
	count: number;
	spot: Spot;
	scale: number;
	open: boolean;
	onToggle: () => void;
	onGlance: (on: boolean) => void;
}

export function ShelfFolder({
	folder,
	sheets,
	count,
	spot,
	scale,
	open,
	onToggle,
	onGlance,
}: ShelfFolderProps) {
	const { t } = useTranslation("shell");
	const [lifted, setLifted] = useState(false);
	const lift = (on: boolean) => {
		setLifted(on);
		onGlance(on);
	};
	return (
		<m.button
			type="button"
			className="shelfFolder"
			data-faded={count === 0 ? "true" : undefined}
			style={{ width: FOLDER.width * scale }}
			initial={false}
			animate={{ x: spot.x, y: spot.y }}
			transition={SPRING}
			aria-pressed={open}
			aria-label={t("home.folderLabel", { name: folder.name, count })}
			onClick={onToggle}
			onPointerEnter={() => lift(true)}
			onPointerLeave={() => lift(false)}
			onFocus={(event) => lift(event.currentTarget.matches(":focus-visible"))}
			onBlur={() => lift(false)}
		>
			<GlyphFolder
				folder={folder}
				sheets={sheets}
				scale={scale}
				pose={open ? "open" : lifted ? "lifted" : "rest"}
			/>
			<span className="shelfName">{folder.name}</span>
			<span className="shelfCount">{t("home.noteCount", { count })}</span>
		</m.button>
	);
}
