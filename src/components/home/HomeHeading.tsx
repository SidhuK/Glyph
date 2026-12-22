import type { RefCallback } from "react";
import { useTranslation } from "react-i18next";
import { basename } from "../../utils/path";
import { MiniFolder } from "./MiniFolder";
import { HEADING_HEIGHT } from "./homeLayout";
import type { HomeFolder } from "./homeModel";

interface HomeHeadingProps {
	sizeRef: RefCallback<HTMLElement>;
	above: string[];
	title: string;
	countLabel: string | null;
	innerFolders: HomeFolder[];
	onPlace: (path: string) => void;
	onClose: (() => void) | null;
}

export function HomeHeading({
	sizeRef,
	above,
	title,
	countLabel,
	innerFolders,
	onPlace,
	onClose,
}: HomeHeadingProps) {
	const { t } = useTranslation("shell");
	return (
		<div ref={sizeRef} className="homeHeading" style={{ minHeight: HEADING_HEIGHT }}>
			{above.map((path) => (
				<button key={path} type="button" className="homeAbove" onClick={() => onPlace(path)}>
					{basename(path)}
				</button>
			))}
			<h2>{title}</h2>
			{countLabel ? <span className="homeHeadingCount">{countLabel}</span> : null}
			<span className="homeInnerFolders">
				{innerFolders.map((folder) => (
					<button
						key={folder.path}
						type="button"
						className="homeInside"
						onClick={() => onPlace(folder.path)}
					>
						<MiniFolder color={folder.color} />
						{folder.name}
					</button>
				))}
			</span>
			{onClose ? (
				<button type="button" onClick={onClose}>
					{t("home.close")}
				</button>
			) : null}
		</div>
	);
}
