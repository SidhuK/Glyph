import { DragDropProvider, type DragEndEvent } from "@dnd-kit/react";
import { useTranslation } from "react-i18next";
import { TaskBoardLane } from "../board/TaskBoardLane";
import { NO_TASK_FILTERS } from "../data/taskQueries";
import { useTaskRecords } from "../data/useTaskRecords";
import { taskKey } from "../model/taskIdentity";
import { createTaskMatrixLanes, isTaskMatrixQuadrant, matrixDropFields } from "../model/taskMatrix";
import { useTasks } from "../TasksContext";
import { TasksQueryState } from "./TasksQueryState";

export function MatrixView({ paneElement }: { paneElement: HTMLElement | null }) {
	const { t } = useTranslation("shell");
	const { today, setFields } = useTasks();
	const { query, records } = useTaskRecords({ view: "all", filters: NO_TASK_FILTERS });
	if (!query.data) return <TasksQueryState query={query} />;
	const lanes = createTaskMatrixLanes(records, today);

	const handleDragEnd = (event: DragEndEvent) => {
		if (event.canceled) return;
		const { source, target } = event.operation;
		const key = source?.data.taskKey;
		const quadrant = target?.data.laneId;
		if (typeof key !== "string" || !isTaskMatrixQuadrant(quadrant)) return;
		const record = records.find((candidate) => taskKey(candidate) === key);
		if (!record) return;
		const fields = matrixDropFields(record, quadrant, today);
		if (fields) setFields(record, fields);
	};

	return (
		<DragDropProvider onDragEnd={handleDragEnd}>
			<div className="tasksMatrix">
				{lanes.map((lane) => (
					<TaskBoardLane
						key={lane.id}
						id={lane.id}
						title={t(`tasks.matrix.${lane.id}`)}
						icon={<span className="tasksMatrixDot" aria-hidden="true" />}
						records={lane.records}
						paneElement={paneElement}
					/>
				))}
			</div>
		</DragDropProvider>
	);
}
