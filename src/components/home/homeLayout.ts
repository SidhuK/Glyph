import { homePreviewLines } from "./homePreview";

export interface Spot {
	x: number;
	y: number;
}

export interface CardSpot extends Spot {
	height: number;
	cut: boolean;
}

export const FOLDER = { width: 118, height: 87, peek: 34, label: 50 };
export const HEADING_HEIGHT = 46;
export const MAX_LINES = 8;
const LEAST_COLUMNS = 5;
const WIDE_SHELF = { columns: 10, room: 860 };
const FOLDER_GAP = { least: 18, most: 34, row: 20 };
const CARD = { gap: 16, least: 206, most: 5 };
const CARD_CHROME = 80;
const LINE = 19;
const LETTER = 6.15;
const CARD_PADDING = 34;
const WIDE_LETTERS = /[\u1100-\u11ff\u2e80-\u9fff\uac00-\ud7af\uf900-\ufaff\uff00-\uff60]/g;

export function layoutShelf(count: number, width: number) {
	const fit = Math.floor((width + FOLDER_GAP.least) / (FOLDER.width + FOLDER_GAP.least));
	const least = width >= WIDE_SHELF.room ? WIDE_SHELF.columns : LEAST_COLUMNS;
	const rows = Math.max(1, Math.ceil(count / Math.max(least, fit)));
	const columns = Math.max(1, Math.ceil(count / rows));
	const room = (width - FOLDER_GAP.least * (columns - 1)) / columns;
	const scale = Math.min(1, room / FOLDER.width);
	const folderWidth = FOLDER.width * scale;
	const spread = columns > 1 ? (width - columns * folderWidth) / (columns - 1) : 0;
	const gap = Math.min(FOLDER_GAP.most, spread);
	const rowHeight = (FOLDER.peek + FOLDER.height) * scale + FOLDER.label + FOLDER_GAP.row;
	const spots = Array.from({ length: count }, (_, index): Spot => ({
		x: (index % columns) * (folderWidth + gap),
		y: Math.floor(index / columns) * rowHeight,
	}));
	return { spots, scale, height: count ? rows * rowHeight : 0 };
}

export type ShelfLayout = ReturnType<typeof layoutShelf>;

export function folderMouth(shelf: ShelfLayout, headingHeight: number, index: number): Spot {
	const spot = shelf.spots[index];
	return {
		x: spot.x + (FOLDER.width / 2) * shelf.scale,
		y:
			spot.y -
			shelf.height -
			headingHeight +
			(FOLDER.peek + FOLDER.height / 2) * shelf.scale,
	};
}

export function measurePreview(preview: string): number[] {
	return homePreviewLines(preview, MAX_LINES + 1).map(
		({ text }) => text.length + (text.match(WIDE_LETTERS)?.length ?? 0),
	);
}

export function layoutCards(lineLengths: number[][], width: number) {
	const columns = Math.max(
		1,
		Math.min(CARD.most, Math.floor((width + CARD.gap) / (CARD.least + CARD.gap))),
	);
	const cardWidth = (width - CARD.gap * (columns - 1)) / columns;
	const letters = Math.max(1, Math.floor((cardWidth - CARD_PADDING) / LETTER));
	const bottoms = Array.from({ length: columns }, () => 0);
	const spots = lineLengths.map((lengths): CardSpot => {
		const column = bottoms.indexOf(Math.min(...bottoms));
		const needed = lengths.reduce(
			(total, length) => total + Math.max(1, Math.ceil(length / letters)),
			0,
		);
		const height = CARD_CHROME + Math.max(2, Math.min(MAX_LINES, needed)) * LINE;
		const spot = {
			x: column * (cardWidth + CARD.gap),
			y: bottoms[column],
			height,
			cut: needed > MAX_LINES,
		};
		bottoms[column] += height + CARD.gap;
		return spot;
	});
	return { spots, cardWidth, height: Math.max(0, ...bottoms) };
}
