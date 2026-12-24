import type { BlockItem } from "./blockItems";

type ItemRun = readonly BlockItem[];

interface Range {
	runFrom: number;
	runTo: number;
	itemFrom: number;
	itemTo: number;
}

interface Anchor {
	run: number;
	item: number;
}

function isSameRunAt(run: ItemRun, items: ItemRun, at: number, limit: number): boolean {
	if (at + run.length > limit) return false;
	return run.every((expected, offset) => {
		const actual = items[at + offset];
		if (actual.key !== expected.key) return false;
		return offset === 0 || actual.blanksBefore === expected.blanksBefore;
	});
}

function uniquePositions(keys: Iterable<[string, number]>): Map<string, number> {
	const positions = new Map<string, number>();
	const repeated = new Set<string>();
	for (const [key, position] of keys) {
		if (positions.has(key)) repeated.add(key);
		positions.set(key, position);
	}
	for (const key of repeated) positions.delete(key);
	return positions;
}

function longestIncreasing(anchors: readonly Anchor[]): Anchor[] {
	const tails: number[] = [];
	const previous: number[] = [];
	anchors.forEach((anchor, index) => {
		let low = 0;
		let high = tails.length;
		while (low < high) {
			const middle = (low + high) >> 1;
			if (anchors[tails[middle]].item < anchor.item) low = middle + 1;
			else high = middle;
		}
		previous[index] = low > 0 ? tails[low - 1] : -1;
		tails[low] = index;
	});
	const chain: Anchor[] = [];
	let cursor = tails.length > 0 ? tails[tails.length - 1] : -1;
	while (cursor >= 0) {
		chain.push(anchors[cursor]);
		cursor = previous[cursor];
	}
	return chain.reverse();
}

function uniqueAnchors(runs: readonly ItemRun[], items: ItemRun, range: Range): Anchor[] {
	const runKeys = runs
		.slice(range.runFrom, range.runTo)
		.map((run, index): [string, number] => [run[0].key, range.runFrom + index]);
	const itemKeys = items
		.slice(range.itemFrom, range.itemTo)
		.map((item, index): [string, number] => [item.key, range.itemFrom + index]);
	const itemPositions = uniquePositions(itemKeys);
	const anchors: Anchor[] = [];
	for (const [key, run] of uniquePositions(runKeys)) {
		const item = itemPositions.get(key);
		if (item === undefined || !isSameRunAt(runs[run], items, item, range.itemTo)) continue;
		anchors.push({ run, item });
	}
	return longestIncreasing(anchors.sort((a, b) => a.run - b.run));
}

export function matchRuns(runs: readonly ItemRun[], items: ItemRun): Map<number, number> {
	const runAtItem = new Map<number, number>();
	const pending: Range[] = [{ runFrom: 0, runTo: runs.length, itemFrom: 0, itemTo: items.length }];
	for (let range = pending.pop(); range; range = pending.pop()) {
		let { runFrom, runTo, itemFrom, itemTo } = range;
		while (runFrom < runTo && isSameRunAt(runs[runFrom], items, itemFrom, itemTo)) {
			runAtItem.set(itemFrom, runFrom);
			itemFrom += runs[runFrom].length;
			runFrom += 1;
		}
		while (runFrom < runTo) {
			const run = runs[runTo - 1];
			const at = itemTo - run.length;
			if (at < itemFrom || !isSameRunAt(run, items, at, itemTo)) break;
			runAtItem.set(at, runTo - 1);
			itemTo = at;
			runTo -= 1;
		}
		const anchors = uniqueAnchors(runs, items, { runFrom, runTo, itemFrom, itemTo });
		for (const anchor of anchors) {
			if (anchor.item < itemFrom) continue;
			runAtItem.set(anchor.item, anchor.run);
			pending.push({ runFrom, runTo: anchor.run, itemFrom, itemTo: anchor.item });
			runFrom = anchor.run + 1;
			itemFrom = anchor.item + runs[anchor.run].length;
		}
		if (anchors.length > 0) pending.push({ runFrom, runTo, itemFrom, itemTo });
	}
	return runAtItem;
}
