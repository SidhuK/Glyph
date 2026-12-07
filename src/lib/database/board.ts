import { priorityLabel, priorityOptionFromValue, priorityRank } from "../priorityProperties";
import { statusColorKey, statusLabel, statusOptionFromValue } from "../statusProperties";
import { resolveDatabaseColumns } from "./columns";
import { databaseCellValueFromRow } from "./config";
import type {
	DatabaseCellValue,
	DatabaseColumn,
	DatabasePropertyOption,
	DatabaseRow,
} from "./types";

export const DATABASE_BOARD_EMPTY_LANE_ID = "__empty__";

const boardCollator = new Intl.Collator(undefined, {
	numeric: true,
	sensitivity: "base",
});

export type DatabaseBoardWorkflowState = "open" | "done" | "archived";

export interface DatabaseBoardLane {
	id: string;
	label: string;
	cardCount: number;
	rows: DatabaseRow[];
	workflowState: DatabaseBoardWorkflowState;
}

export interface DatabaseRowGroup {
	id: string;
	label: string;
	rowCount: number;
	rows: DatabaseRow[];
}

export function isMultiValueBoardColumn(column: DatabaseColumn): boolean {
	return (
		column.type === "tags" ||
		column.property_kind === "tags" ||
		column.property_kind === "multi_select"
	);
}

function isBoardGroupColumn(column: DatabaseColumn): boolean {
	return (
		column.type === "tags" ||
		(column.type === "property" &&
			column.property_kind !== "relation" &&
			column.property_kind !== "url" &&
			column.property_kind !== "date")
	);
}

function isDatabaseGroupColumn(column: DatabaseColumn): boolean {
	return column.type === "tags" || column.type === "property";
}

export function getBoardGroupColumns(columns: DatabaseColumn[]): DatabaseColumn[] {
	return columns.filter(isBoardGroupColumn);
}

export function getDatabaseGroupColumns(columns: DatabaseColumn[]): DatabaseColumn[] {
	return columns.filter(isDatabaseGroupColumn);
}

export function resolveDatabaseGroupColumns(
	columns: DatabaseColumn[],
	availableProperties: DatabasePropertyOption[] = [],
): DatabaseColumn[] {
	return getDatabaseGroupColumns(resolveDatabaseColumns(columns, availableProperties));
}

export function resolveBoardGroupColumns(
	columns: DatabaseColumn[],
	availableProperties: DatabasePropertyOption[] = [],
): DatabaseColumn[] {
	return getBoardGroupColumns(resolveDatabaseColumns(columns, availableProperties));
}

export function emptyBoardLaneLabel(column: DatabaseColumn | null): string {
	if (!column) return "No value yet";
	if (column.type === "tags" || column.property_kind === "tags") {
		return "No tags yet";
	}
	if (column.property_kind === "status") return "No status yet";
	if (column.property_kind === "priority") return "No priority yet";
	if (column.property_kind === "checkbox") return "Not set yet";
	const label = column.label.trim();
	if (label) return `No ${label.toLowerCase()} yet`;
	return "No value yet";
}

export function defaultBoardGroupColumnId(columns: DatabaseColumn[]): string | null {
	return getBoardGroupColumns(columns)[0]?.id ?? null;
}

function checkboxLaneLabel(value: boolean | null): string {
	if (value == null) return "Not set yet";
	return value ? "Checked" : "Unchecked";
}

function laneWorkflowState(
	column: DatabaseColumn,
	laneId: string,
	label: string,
): DatabaseBoardWorkflowState {
	if (laneId === DATABASE_BOARD_EMPTY_LANE_ID) return "open";
	if (column.property_kind === "checkbox" && laneId === "true") return "done";
	if (column.property_kind !== "status") return "open";
	const key = statusColorKey(label);
	if (key === "archived" || key === "canceled") return "archived";
	if (key === "done") {
		return "done";
	}
	return "open";
}

function boardLaneLabel(column: DatabaseColumn, laneId: string): string {
	if (laneId === DATABASE_BOARD_EMPTY_LANE_ID) return emptyBoardLaneLabel(column);
	if (column.property_kind === "checkbox") {
		return checkboxLaneLabel(laneId === "true");
	}
	if (column.property_kind === "status") return statusLabel(laneId);
	if (column.property_kind === "priority") return priorityLabel(laneId);
	return laneId;
}

function createEmptyLane(column: DatabaseColumn, laneId: string): DatabaseBoardLane {
	const label = boardLaneLabel(column, laneId);
	return {
		id: laneId,
		label,
		cardCount: 0,
		rows: [],
		workflowState: laneWorkflowState(column, laneId, label),
	};
}

function compareBoardRows(left: DatabaseRow, right: DatabaseRow): number {
	const leftUpdated = Date.parse(left.updated);
	const rightUpdated = Date.parse(right.updated);
	if (!Number.isNaN(leftUpdated) && !Number.isNaN(rightUpdated)) {
		if (leftUpdated !== rightUpdated) return rightUpdated - leftUpdated;
	} else if (!Number.isNaN(leftUpdated)) {
		return -1;
	} else if (!Number.isNaN(rightUpdated)) {
		return 1;
	}
	return boardCollator.compare(left.note_path, right.note_path);
}

function sortLaneRows(rows: DatabaseRow[]): DatabaseRow[] {
	return [...rows].sort(compareBoardRows);
}

function uniqueLaneValues(values: string[]): string[] {
	return [...new Set(values.map((value) => value.trim()).filter(Boolean))];
}

function normalizeBoardTagValue(value: string): string | null {
	const normalized = value
		.trim()
		.replace(/^#+/, "")
		.toLowerCase()
		.replace(/\s+/g, "-")
		.replace(/[^a-z0-9_/-]/g, "");
	return normalized || null;
}

export function canManageBoardLanes(column: DatabaseColumn | null): boolean {
	return (
		column?.type === "property" &&
		(column.property_kind === "status" || column.property_kind === "multi_select")
	);
}

export function boardLaneIdFromLabel(column: DatabaseColumn, label: string): string | null {
	const trimmed = label.trim();
	if (!trimmed) return null;
	if (column.property_kind === "status") return statusLabel(trimmed);
	if (column.property_kind === "priority") return priorityLabel(trimmed);
	return trimmed;
}

export function boardLaneIdForValue(column: DatabaseColumn, rawValue: string): string | null {
	const value = rawValue.trim();
	if (!value) return null;
	if (column.type === "tags" || column.property_kind === "tags") {
		return normalizeBoardTagValue(value) ?? value;
	}
	if (column.property_kind === "status") return statusOptionFromValue(value)?.label ?? value;
	if (column.property_kind === "priority") return priorityOptionFromValue(value)?.label ?? value;
	return value;
}

function rawLaneValues(row: DatabaseRow, column: DatabaseColumn): string[] {
	const cell = databaseCellValueFromRow(row, column);
	if (isMultiValueBoardColumn(column)) {
		return uniqueLaneValues(
			cell.value_list.map((value) => boardLaneIdForValue(column, value) ?? ""),
		);
	}
	if (cell.kind === "checkbox") {
		if (typeof cell.value_bool !== "boolean") return [];
		return [cell.value_bool ? "true" : "false"];
	}
	const laneId = boardLaneIdForValue(column, cell.value_text ?? "");
	return laneId ? [laneId] : [];
}

export function boardLaneIdsForRow(row: DatabaseRow, column: DatabaseColumn): string[] {
	const laneValues = rawLaneValues(row, column);
	return laneValues.length > 0 ? laneValues : [DATABASE_BOARD_EMPTY_LANE_ID];
}

export function boardRowHasLane(row: DatabaseRow, column: DatabaseColumn, laneId: string): boolean {
	return boardLaneIdsForRow(row, column).includes(laneId);
}

export function boardLaneIdForRow(row: DatabaseRow, column: DatabaseColumn): string {
	return boardLaneIdsForRow(row, column)[0] ?? DATABASE_BOARD_EMPTY_LANE_ID;
}

export function createBoardLanes(
	rows: DatabaseRow[],
	column: DatabaseColumn | null,
	configuredLaneIds: string[] = [],
): DatabaseBoardLane[] {
	if (!column) return [];

	if (column.property_kind === "checkbox") {
		const buckets = new Map<string, DatabaseRow[]>([
			["false", []],
			["true", []],
			[DATABASE_BOARD_EMPTY_LANE_ID, []],
		]);
		for (const row of rows) {
			const laneId = boardLaneIdForRow(row, column);
			buckets.get(laneId)?.push(row);
		}
		return [
			{
				id: "false",
				label: checkboxLaneLabel(false),
				cardCount: buckets.get("false")?.length ?? 0,
				rows: sortLaneRows(buckets.get("false") ?? []),
				workflowState: laneWorkflowState(column, "false", checkboxLaneLabel(false)),
			},
			{
				id: "true",
				label: checkboxLaneLabel(true),
				cardCount: buckets.get("true")?.length ?? 0,
				rows: sortLaneRows(buckets.get("true") ?? []),
				workflowState: laneWorkflowState(column, "true", checkboxLaneLabel(true)),
			},
			{
				id: DATABASE_BOARD_EMPTY_LANE_ID,
				label: checkboxLaneLabel(null),
				cardCount: buckets.get(DATABASE_BOARD_EMPTY_LANE_ID)?.length ?? 0,
				rows: sortLaneRows(buckets.get(DATABASE_BOARD_EMPTY_LANE_ID) ?? []),
				workflowState: laneWorkflowState(
					column,
					DATABASE_BOARD_EMPTY_LANE_ID,
					checkboxLaneLabel(null),
				),
			},
		];
	}

	const lanes = new Map<string, DatabaseBoardLane>();
	if (canManageBoardLanes(column)) {
		for (const laneId of configuredLaneIds) {
			if (laneId === DATABASE_BOARD_EMPTY_LANE_ID || lanes.has(laneId)) continue;
			lanes.set(laneId, createEmptyLane(column, laneId));
		}
	}
	for (const row of rows) {
		for (const laneId of boardLaneIdsForRow(row, column)) {
			const label = boardLaneLabel(column, laneId);
			const existing = lanes.get(laneId);
			if (existing) {
				existing.rows.push(row);
				existing.cardCount += 1;
				continue;
			}
			lanes.set(laneId, {
				id: laneId,
				label,
				cardCount: 1,
				rows: [row],
				workflowState: laneWorkflowState(column, laneId, label),
			});
		}
	}

	if (!lanes.has(DATABASE_BOARD_EMPTY_LANE_ID)) {
		lanes.set(DATABASE_BOARD_EMPTY_LANE_ID, createEmptyLane(column, DATABASE_BOARD_EMPTY_LANE_ID));
	}

	const orderedLanes = [...lanes.values()].map((lane) => ({
		...lane,
		rows: sortLaneRows(lane.rows),
	}));
	return [
		...orderedLanes.filter((lane) => lane.id !== DATABASE_BOARD_EMPTY_LANE_ID),
		...orderedLanes.filter((lane) => lane.id === DATABASE_BOARD_EMPTY_LANE_ID),
	];
}

function groupLabel(column: DatabaseColumn, laneId: string): string {
	return boardLaneLabel(column, laneId);
}

export function createDatabaseRowGroups(
	rows: DatabaseRow[],
	column: DatabaseColumn | null,
	ascending = true,
): DatabaseRowGroup[] {
	if (!column) return [];

	const groups = new Map<string, DatabaseRowGroup>();
	for (const row of rows) {
		const laneId = boardLaneIdForRow(row, column);
		const existing = groups.get(laneId);
		if (existing) {
			existing.rows.push(row);
			existing.rowCount += 1;
			continue;
		}
		groups.set(laneId, {
			id: laneId,
			label: groupLabel(column, laneId),
			rowCount: 1,
			rows: [row],
		});
	}

	const filledGroups = [...groups.values()].filter(
		(group) => group.id !== DATABASE_BOARD_EMPTY_LANE_ID,
	);
	const emptyGroup = groups.get(DATABASE_BOARD_EMPTY_LANE_ID);
	filledGroups.sort((left, right) =>
		column.property_kind === "priority"
			? priorityRank(right.id) - priorityRank(left.id) ||
				boardCollator.compare(left.label, right.label)
			: boardCollator.compare(left.label, right.label),
	);
	if (!ascending) filledGroups.reverse();
	return emptyGroup ? [...filledGroups, emptyGroup] : filledGroups;
}

export function orderBoardLanes(
	lanes: DatabaseBoardLane[],
	previousLaneIds: string[],
): DatabaseBoardLane[] {
	if (lanes.length === 0) return [];
	const laneMap = new Map(lanes.map((lane) => [lane.id, lane]));
	const previousLaneIdSet = new Set(previousLaneIds);
	const nextLaneIds = [
		...previousLaneIds.filter(
			(laneId) => laneId !== DATABASE_BOARD_EMPTY_LANE_ID && laneMap.has(laneId),
		),
		...lanes
			.map((lane) => lane.id)
			.filter(
				(laneId) => laneId !== DATABASE_BOARD_EMPTY_LANE_ID && !previousLaneIdSet.has(laneId),
			),
	];
	if (laneMap.has(DATABASE_BOARD_EMPTY_LANE_ID)) {
		nextLaneIds.push(DATABASE_BOARD_EMPTY_LANE_ID);
	}
	return nextLaneIds
		.map((laneId) => laneMap.get(laneId))
		.filter((lane): lane is DatabaseBoardLane => lane != null);
}

export function orderBoardLaneRows(
	lanes: DatabaseBoardLane[],
	cardOrderByLane: Record<string, string[]>,
): DatabaseBoardLane[] {
	return lanes.map((lane) => {
		const rowByPath = new Map(lane.rows.map((row) => [row.note_path, row]));
		const orderedRows = (cardOrderByLane[lane.id] ?? [])
			.map((notePath) => rowByPath.get(notePath))
			.filter((row): row is DatabaseRow => row != null);
		const orderedPathSet = new Set(orderedRows.map((row) => row.note_path));
		return {
			...lane,
			rows: [...orderedRows, ...lane.rows.filter((row) => !orderedPathSet.has(row.note_path))],
		};
	});
}

/**
 * Saved IDs that are not loaded (unfetched page, hidden by a filter) keep their
 * position; only loaded rows prove which lane a card belongs to.
 */
export function moveBoardCardToLane(
	cardOrderByLane: Record<string, string[]>,
	laneRowsById: Record<string, string[]>,
	notePath: string,
	targetLaneId: string,
	targetNotePath?: string | null,
	sourceLaneId?: string | string[] | null,
): Record<string, string[]> {
	const nextOrder: Record<string, string[]> = {};
	const laneIds = new Set([
		...Object.keys(laneRowsById),
		...Object.keys(cardOrderByLane),
		targetLaneId,
	]);
	const sourceLaneIds = new Set(
		Array.isArray(sourceLaneId)
			? sourceLaneId
			: sourceLaneId
				? [sourceLaneId]
				: Object.entries(laneRowsById)
						.filter(([, rows]) => rows.includes(notePath))
						.map(([laneId]) => laneId),
	);

	const loadedPaths = new Set(Object.values(laneRowsById).flat());
	for (const laneId of laneIds) {
		const knownRows = laneRowsById[laneId] ?? [];
		const knownRowSet = new Set(knownRows);
		const previousOrder = cardOrderByLane[laneId] ?? [];
		const previousOrderSet = new Set(previousOrder);
		const shouldRemoveFromLane = sourceLaneIds.has(laneId);
		nextOrder[laneId] = [
			...previousOrder.filter(
				(path) =>
					(!shouldRemoveFromLane || path !== notePath) &&
					(knownRowSet.has(path) || !loadedPaths.has(path)),
			),
			...knownRows.filter(
				(path) => (!shouldRemoveFromLane || path !== notePath) && !previousOrderSet.has(path),
			),
		];
	}

	const targetRows = (nextOrder[targetLaneId] ?? []).filter((path) => path !== notePath);
	const targetIndex =
		targetNotePath && targetNotePath !== notePath ? targetRows.indexOf(targetNotePath) : -1;
	const boundedTargetIndex = targetIndex >= 0 ? targetIndex : targetRows.length;
	targetRows.splice(boundedTargetIndex, 0, notePath);
	nextOrder[targetLaneId] = targetRows;

	return Object.fromEntries(Object.entries(nextOrder).filter(([, order]) => order.length > 0));
}

export function moveBoardLaneToIndex(
	laneIds: string[],
	sourceLaneId: string,
	targetIndex: number,
	savedLaneIds: string[] = [],
): string[] {
	const shownLaneIds = laneIds.filter((laneId) => laneId !== DATABASE_BOARD_EMPTY_LANE_ID);
	const shownLaneIdSet = new Set(shownLaneIds);
	const allLaneIds = [...new Set([...savedLaneIds, ...shownLaneIds])].filter(
		(laneId) => laneId !== DATABASE_BOARD_EMPTY_LANE_ID,
	);
	const sourceIndex = shownLaneIds.indexOf(sourceLaneId);
	if (sourceIndex === -1) return allLaneIds;
	const boundedTargetIndex = Math.max(0, Math.min(targetIndex, shownLaneIds.length - 1));
	const movedShownLaneIds = shownLaneIds.filter((laneId) => laneId !== sourceLaneId);
	movedShownLaneIds.splice(boundedTargetIndex, 0, sourceLaneId);
	let nextShownIndex = 0;
	return allLaneIds.map((laneId) =>
		shownLaneIdSet.has(laneId) ? (movedShownLaneIds[nextShownIndex++] ?? laneId) : laneId,
	);
}

export function boardLaneValue(column: DatabaseColumn, laneId: string): DatabaseCellValue {
	if (column.property_kind === "checkbox") {
		return {
			kind: "checkbox",
			value_bool: laneId === DATABASE_BOARD_EMPTY_LANE_ID ? null : laneId === "true",
			value_list: [],
		};
	}

	return {
		kind: column.property_kind ?? "text",
		value_text:
			laneId === DATABASE_BOARD_EMPTY_LANE_ID
				? ""
				: column.property_kind === "status"
					? statusLabel(laneId)
					: column.property_kind === "priority"
						? priorityLabel(laneId)
						: laneId,
		value_bool: null,
		value_list: [],
	};
}

export function boardCreateValue(column: DatabaseColumn, laneId: string): DatabaseCellValue | null {
	if (laneId === DATABASE_BOARD_EMPTY_LANE_ID) return null;
	if (column.type === "tags" || column.property_kind === "tags") {
		return {
			kind: column.property_kind ?? "tags",
			value_list: [normalizeBoardTagValue(laneId) ?? laneId],
		};
	}
	if (column.property_kind === "multi_select") {
		return {
			kind: "multi_select",
			value_list: [laneId],
		};
	}
	return boardLaneValue(column, laneId);
}

export function boardDropValue(
	row: DatabaseRow,
	column: DatabaseColumn,
	laneId: string,
	_sourceLaneId?: string | null,
): DatabaseCellValue {
	if (isMultiValueBoardColumn(column)) {
		const cell = databaseCellValueFromRow(row, column);
		if (laneId === DATABASE_BOARD_EMPTY_LANE_ID) {
			return {
				kind: cell.kind,
				value_list: [],
			};
		}
		if (column.property_kind === "multi_select") {
			return {
				kind: cell.kind,
				value_list: uniqueLaneValues([
					...cell.value_list.filter((value) => value !== _sourceLaneId),
					laneId,
				]),
			};
		}
		if (column.type === "tags" || column.property_kind === "tags") {
			const normalizedLaneId = normalizeBoardTagValue(laneId) ?? laneId;
			return {
				kind: cell.kind,
				value_list: uniqueLaneValues([
					...cell.value_list.map((value) => normalizeBoardTagValue(value) ?? value.trim()),
					normalizedLaneId,
				]),
			};
		}
		return {
			kind: cell.kind,
			value_list: uniqueLaneValues([...cell.value_list, laneId]),
		};
	}

	return boardLaneValue(column, laneId);
}
