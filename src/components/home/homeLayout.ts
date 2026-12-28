import { previewLines } from "../app/allDocsPreviewLines";
import type { HomeFolder } from "./homeModel";

export interface Spot {
	x: number;
	y: number;
}

export interface CardSpot extends Spot {
	height: number;
	cut: boolean;
	hasFoot: boolean;
}

export interface CardContent {
	lineLengths: number[] | null;
	hasFoot: boolean;
}

export const FOLDER = { width: 118, height: 87, peek: 34 };
const FOLDER_LABEL = { gaps: 14, text: 36 };
const HEADING = { gaps: 24, text: 22 };
export const MAX_LINES = 8;
const LEAST_COLUMNS = 5;
const WIDE_SHELF = { columns: 10, room: 860 };
const FOLDER_GAP = { least: 18, most: 34, row: 20 };
const CARD = { gap: 16, least: 206, most: 5 };
const CARD_CHROME = { gaps: 27, text: 20 };
const CARD_LINES_GAP = 6;
const CARD_FOOT = { gaps: 10, text: 17 };
const LINE = 19;
const LETTER = 6.4;
const CARD_PADDING = 34;
const WIDE_LETTERS = /[\u1100-\u11ff\u2e80-\u9fff\uac00-\ud7af\uf900-\ufaff\uff00-\uff60]/g;

const scaled = ({ gaps, text }: { gaps: number; text: number }, textScale: number) =>
	gaps + text * textScale;

export function headingHeight(textScale: number) {
	return scaled(HEADING, textScale);
}

export function layoutShelf(count: number, width: number, textScale: number) {
	const filling = Math.ceil((width + FOLDER_GAP.most) / (FOLDER.width + FOLDER_GAP.most));
	const least = width >= WIDE_SHELF.room ? WIDE_SHELF.columns : LEAST_COLUMNS;
	const rows = Math.max(1, Math.ceil(count / Math.max(least, filling)));
	const columns = Math.max(1, Math.ceil(count / rows), Math.min(count, filling));
	const room = (width - FOLDER_GAP.least * (columns - 1)) / columns;
	const scale = Math.min(1, room / FOLDER.width);
	const folderWidth = FOLDER.width * scale;
	const spread = columns > 1 ? (width - columns * folderWidth) / (columns - 1) : 0;
	const gap = Math.min(FOLDER_GAP.most, spread);
	const rowHeight =
		(FOLDER.peek + FOLDER.height) * scale + scaled(FOLDER_LABEL, textScale) + FOLDER_GAP.row;
	const spots = Array.from({ length: count }, (_, index): Spot => ({
		x: (index % columns) * (folderWidth + gap),
		y: Math.floor(index / columns) * rowHeight,
	}));
	return { spots, scale, height: count ? rows * rowHeight : 0 };
}

export type ShelfLayout = ReturnType<typeof layoutShelf>;

export function folderMouths(folders: HomeFolder[], shelf: ShelfLayout, shelfTop: number) {
	return new Map(
		folders.map(({ path }, index): [string, Spot] => [
			path,
			{
				x: shelf.spots[index].x + (FOLDER.width / 2) * shelf.scale,
				y: shelfTop + shelf.spots[index].y + (FOLDER.peek + FOLDER.height / 2) * shelf.scale,
			},
		]),
	);
}

export function measurePreview(preview: string): number[] {
	return previewLines(preview)
		.slice(0, MAX_LINES + 1)
		.map(({ text }) => text.length + (text.match(WIDE_LETTERS)?.length ?? 0));
}

export function layoutCards(
	contents: CardContent[],
	width: number,
	top: number,
	textScale: number,
) {
	const least = CARD.least * textScale;
	const columns = Math.max(
		1,
		Math.min(CARD.most, Math.floor((width + CARD.gap) / (least + CARD.gap))),
	);
	const cardWidth = (width - CARD.gap * (columns - 1)) / columns;
	const letters = Math.max(1, Math.floor((cardWidth - CARD_PADDING) / (LETTER * textScale)));
	const bottoms = Array.from({ length: columns }, () => top);
	const spots = contents.map(({ lineLengths, hasFoot }): CardSpot => {
		const column = bottoms.indexOf(Math.min(...bottoms));
		const needed =
			lineLengths?.reduce((total, length) => total + Math.max(1, Math.ceil(length / letters)), 0) ??
			0;
		const linesHeight = lineLengths
			? CARD_LINES_GAP + Math.max(2, Math.min(MAX_LINES, needed)) * LINE * textScale
			: 0;
		const height =
			scaled(CARD_CHROME, textScale) + linesHeight + (hasFoot ? scaled(CARD_FOOT, textScale) : 0);
		const spot = {
			x: column * (cardWidth + CARD.gap),
			y: bottoms[column],
			height,
			cut: needed > MAX_LINES,
			hasFoot,
		};
		bottoms[column] += height + CARD.gap;
		return spot;
	});
	return { spots, cardWidth, height: Math.max(...bottoms) };
}
