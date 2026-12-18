import { HugeiconsIcon } from "@/components/HugeiconsIcon";
import { Tick02Icon } from "@hugeicons/core-free-icons";
import {
	AnimatePresence,
	type HTMLMotionProps,
	m,
	useIsPresent,
	useReducedMotion,
} from "motion/react";
import type { CSSProperties, ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { UNDO_NOTICE_MS } from "./data/useUndoNotice";
import { useTasks } from "./TasksContext";

const VISIBLE_STACK_DEPTH = 3;
const STACK_OFFSET_PX = 6;
const STACK_SCALE_STEP = 0.05;
const BAR_RISE = { type: "spring", bounce: 0.12, visualDuration: 0.32 } as const;
const BAR_FADE = { duration: 0.16, ease: "easeOut" } as const;
const INSTANT = { duration: 0 } as const;
const STACK_STYLE: CSSProperties & { "--tasks-undo-ms": string } = {
	"--tasks-undo-ms": `${UNDO_NOTICE_MS}ms`,
};

function UndoBarItem(props: HTMLMotionProps<"div"> & { children: ReactNode }) {
	const isPresent = useIsPresent();
	return <m.div {...props} inert={!isPresent || undefined} />;
}

export function TaskUndoBar() {
	const { t } = useTranslation("shell");
	const { undoNotices, dismissUndo, pauseUndo, resumeUndo } = useTasks();
	const reduceMotion = useReducedMotion() ?? false;
	const transition = reduceMotion ? INSTANT : { ...BAR_RISE, opacity: BAR_FADE };
	return (
		<div
			className="tasksUndoStack"
			style={STACK_STYLE}
			onPointerEnter={pauseUndo}
			onPointerLeave={resumeUndo}
		>
			<AnimatePresence initial={false}>
				{undoNotices.map((notice, index) => {
					const depth = Math.min(index, VISIBLE_STACK_DEPTH - 1);
					return (
						<UndoBarItem
							key={notice.id}
							className="tasksUndoBar"
							role="status"
							data-back={index > 0 ? "true" : undefined}
							style={{ zIndex: undoNotices.length - index, x: "-50%" }}
							initial={reduceMotion ? false : { y: 12, opacity: 0 }}
							animate={{
								y: -depth * STACK_OFFSET_PX,
								scale: 1 - depth * STACK_SCALE_STEP,
								opacity: index < VISIBLE_STACK_DEPTH ? 1 : 0,
							}}
							exit={{ y: reduceMotion ? 0 : 8, opacity: 0 }}
							transition={transition}
						>
							<HugeiconsIcon
								icon={Tick02Icon}
								size="var(--icon-sm)"
								className="tasksUndoBarIcon"
								aria-hidden="true"
							/>
							<span className="tasksUndoBarLabel">
								{t(
									notice.kind === "completed" ? "tasks.completedToast" : "tasks.statusChangedToast",
								)}
							</span>
							<button
								type="button"
								className="tasksUndoBarAction"
								tabIndex={index > 0 ? -1 : undefined}
								onClick={() => {
									dismissUndo(notice.id);
									notice.undo();
								}}
							>
								{t("tasks.undo")}
							</button>
							<span className="tasksUndoBarHairline" aria-hidden="true" />
						</UndoBarItem>
					);
				})}
			</AnimatePresence>
		</div>
	);
}
