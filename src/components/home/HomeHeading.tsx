import { useTranslation } from "react-i18next";
import { basename } from "../../utils/path";
import type { EditorTextColor } from "../editor/textColors";
import { MiniFolder } from "./MiniFolder";
import { HEADING_HEIGHT } from "./homeLayout";

interface HomeHeadingProps {
	top: number;
	above: string[] | null;
	title: string;
	countLabel: string | null;
	folder: { color: EditorTextColor | null } | null;
	onAbove: (path: string | null) => void;
	onClose: (() => void) | null;
}

export function HomeHeading({
	top,
	above,
	title,
	countLabel,
	folder,
	onAbove,
	onClose,
}: HomeHeadingProps) {
	const { t } = useTranslation("shell");
	return (
		<div className="homeHeading" style={{ height: HEADING_HEIGHT, marginTop: top }}>
			{above ? (
				<nav className="homeAbove" aria-label={t("sidebar.allNotes")}>
					<button type="button" onClick={() => onAbove(null)}>
						{t("sidebar.allNotes")}
					</button>
					{above.map((path) => (
						<button key={path} type="button" onClick={() => onAbove(path)}>
							{basename(path)}
						</button>
					))}
				</nav>
			) : null}
			{folder ? <MiniFolder color={folder.color} /> : null}
			<h2>{title}</h2>
			{countLabel ? <span className="homeHeadingCount">{countLabel}</span> : null}
			{onClose ? (
				<button type="button" className="homeClose" onClick={onClose}>
					{t("home.close")}
				</button>
			) : null}
		</div>
	);
}
