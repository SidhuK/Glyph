import type { TaskFieldEdits, TaskPriority, TaskRecord } from "@/lib/tauri";
import { orderTasks } from "./allRows";
import { daysFromToday } from "./taskDates";

export const TASK_MATRIX_QUADRANTS = [
	"urgentImportant",
	"importantNotUrgent",
	"urgentNotImportant",
	"notUrgentNotImportant",
] as const;

export type TaskMatrixQuadrant = (typeof TASK_MATRIX_QUADRANTS)[number];
export type TaskMatrixLaneId = TaskMatrixQuadrant | "noPriority";

export interface TaskMatrixLane {
	id: TaskMatrixLaneId;
	records: TaskRecord[];
}

const URGENT_WITHIN_DAYS = 7;
const IMPORTANT_PRIORITY: TaskPriority = 3;
const NOT_IMPORTANT_PRIORITY: TaskPriority = 2;

const QUADRANT_AXES = {
	urgentImportant: { urgent: true, important: true },
	importantNotUrgent: { urgent: false, important: true },
	urgentNotImportant: { urgent: true, important: false },
	notUrgentNotImportant: { urgent: false, important: false },
} as const satisfies Record<TaskMatrixQuadrant, { urgent: boolean; important: boolean }>;

export function isTaskMatrixLaneId(value: unknown): value is TaskMatrixLaneId {
	return value === "noPriority" || TASK_MATRIX_QUADRANTS.some((quadrant) => quadrant === value);
}

function isUrgent(record: TaskRecord, today: string): boolean {
	return record.due !== null && daysFromToday(record.due, today) < URGENT_WITHIN_DAYS;
}

function isImportant(record: TaskRecord): boolean {
	return record.priority !== null && record.priority >= IMPORTANT_PRIORITY;
}

function laneOf(record: TaskRecord, today: string): TaskMatrixLaneId {
	if (record.priority === null) return "noPriority";
	const important = isImportant(record);
	if (isUrgent(record, today)) return important ? "urgentImportant" : "urgentNotImportant";
	return important ? "importantNotUrgent" : "notUrgentNotImportant";
}

export function createTaskMatrixLanes(
	records: readonly TaskRecord[],
	today: string,
): TaskMatrixLane[] {
	const ordered = orderTasks(records, "due");
	return [...TASK_MATRIX_QUADRANTS, "noPriority" as const].map((id) => ({
		id,
		records: ordered.filter((record) => laneOf(record, today) === id),
	}));
}

export function matrixDropFields(
	record: TaskRecord,
	laneId: TaskMatrixLaneId,
	today: string,
): TaskFieldEdits | null {
	if (laneOf(record, today) === laneId) return null;
	if (laneId === "noPriority") return { priority: null };
	const target = QUADRANT_AXES[laneId];
	const keepsPriority = record.priority !== null && isImportant(record) === target.important;
	const keepsDue = isUrgent(record, today) === target.urgent;
	return {
		priority: keepsPriority
			? record.priority
			: target.important
				? IMPORTANT_PRIORITY
				: NOT_IMPORTANT_PRIORITY,
		due: keepsDue ? record.due : target.urgent ? today : null,
	};
}
