import type { ExcalidrawElementSkeleton } from "@excalidraw/excalidraw/data/transform";
import type { ExcalidrawElement } from "@excalidraw/excalidraw/element/types";
import { displayName, parentDir, safeNotePath } from "./notePath";
import { isRecord } from "./values";

const WIDTH = 280;
const HEIGHT = 112;

interface Card {
	id?: string;
	label: string;
	notePath: string | null;
	x: number;
	y: number;
}

export function cardSkeleton({ id, label, notePath, x, y }: Card): ExcalidrawElementSkeleton {
	const glyph = { kind: "glyph-note", path: notePath, version: 1 };
	return {
		type: "rectangle",
		...(id === undefined ? { roughness: 1 } : { id }),
		x,
		y,
		width: WIDTH,
		height: HEIGHT,
		backgroundColor: notePath ? "#dbeafe" : "#fef3c7",
		fillStyle: "solid",
		strokeColor: notePath ? "#2563eb" : "#d97706",
		roundness: { type: 3 },
		link: notePath ? `/${encodeURI(notePath)}` : null,
		customData: notePath ? { glyph } : undefined,
		label: { text: label, fontSize: 18, textAlign: "center", verticalAlign: "middle" },
	};
}

export function droppedNote(path: string, x: number, y: number): ExcalidrawElementSkeleton {
	const folder = parentDir(path);
	const label = folder ? `${displayName(path)}\n${folder}` : displayName(path);
	return cardSkeleton({ label, notePath: path, x: x - WIDTH / 2, y: y - HEIGHT / 2 });
}

export function linkedNote(element: ExcalidrawElement): string | null {
	const customData: unknown = element.customData;
	if (!isRecord(customData) || !isRecord(customData.glyph)) return null;
	const { kind, path } = customData.glyph;
	return kind === "glyph-note" && typeof path === "string" ? safeNotePath(path) : null;
}
