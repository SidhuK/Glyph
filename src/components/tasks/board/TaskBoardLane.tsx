import { useDroppable } from "@dnd-kit/react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { type ReactNode, useState } from "react";
import { useTranslation } from "react-i18next";
import type { TaskRecord } from "@/lib/tauri";
import { taskKey } from "../model/taskIdentity";
import { TASK_BOARD_CARD_TYPE, TaskBoardCard } from "./TaskBoardCard";

const CARD_ESTIMATE = 68;
const CARD_OVERSCAN = 6;

interface TaskBoardLaneProps {
	id: string;
	title: string;
	icon: ReactNode;
	records: readonly TaskRecord[];
	paneElement: HTMLElement | null;
}

export function TaskBoardLane({ id, title, icon, records, paneElement }: TaskBoardLaneProps) {
	const { t } = useTranslation("shell");
	const [cardsElement, setCardsElement] = useState<HTMLDivElement | null>(null);
	const { ref, isDropTarget } = useDroppable({
		id: `lane:${id}`,
		accept: TASK_BOARD_CARD_TYPE,
		data: { laneId: id },
	});
	const virtualizer = useVirtualizer<HTMLElement, HTMLDivElement>({
		count: records.length,
		estimateSize: () => CARD_ESTIMATE,
		getItemKey: (index) => {
			const record = records[index];
			return record ? taskKey(record) : index;
		},
		getScrollElement: () => paneElement,
		scrollMargin: cardsElement?.offsetTop ?? 0,
		overscan: CARD_OVERSCAN,
	});
	return (
		<section
			ref={ref}
			className="tasksBoardLane"
			data-lane={id}
			data-drop-target={isDropTarget ? "true" : undefined}
			aria-label={t("tasks.board.laneLabel", { lane: title, count: records.length })}
		>
			<header className="tasksBoardLaneHeader">
				{icon}
				<h2 className="tasksBoardLaneTitle">{title}</h2>
				<span className="tasksBoardLaneCount">{records.length}</span>
			</header>
			<div
				ref={setCardsElement}
				className="tasksBoardCards"
				style={{ height: `${virtualizer.getTotalSize()}px` }}
			>
				{virtualizer.getVirtualItems().map((item) => {
					const record = records[item.index];
					if (!record) return null;
					return (
						<div
							key={item.key}
							data-index={item.index}
							ref={virtualizer.measureElement}
							className="tasksBoardCardRow"
							style={{
								transform: `translateY(${item.start - virtualizer.options.scrollMargin}px)`,
							}}
						>
							<TaskBoardCard record={record} />
						</div>
					);
				})}
			</div>
			{records.length === 0 ? <p className="tasksBoardEmpty">{t("tasks.board.empty")}</p> : null}
		</section>
	);
}
