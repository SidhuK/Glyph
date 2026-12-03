import { parseISO } from "date-fns";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { isImeComposing } from "@/lib/imeComposition";
import type { TaskPriority } from "@/lib/tauri";
import { type QuickAddToken, parseQuickAdd } from "@/lib/taskFields/quickAdd";
import { useTaskCreate } from "../data/useTaskCreate";
import { dueTone } from "../model/taskDates";
import { priorityLevel } from "../model/taskPriority";
import { useTasks } from "../TasksContext";
import { QuickAddInput } from "./QuickAddInput";
import { QuickAddToolbar } from "./QuickAddToolbar";

function withoutToken(value: string, token: QuickAddToken): string {
	return `${value.slice(0, token.start)}${value.slice(token.end)}`
		.replace(/\s{2,}/g, " ")
		.trimStart();
}

export function QuickAdd({ due }: { due: string | null }) {
	const { t } = useTranslation("shell");
	const { today, quickAddTarget, closeQuickAdd } = useTasks();
	const { createTask, isCreating } = useTaskCreate(today);
	const [value, setValue] = useState("");
	const [description, setDescription] = useState("");
	const [pickedDue, setPickedDue] = useState(due);
	const [pickedPriority, setPickedPriority] = useState<TaskPriority | null>(null);
	const parsed = parseQuickAdd(value, parseISO(today));
	const title = parsed.title.trim();
	const hasName =
		parsed.tokens
			.filter((token) => token.kind === "tag")
			.reduce((rest, token) => rest.replace(token.value, ""), title)
			.trim().length > 0;
	const taskDue = parsed.due ?? pickedDue;
	const taskPriority = parsed.priority ?? pickedPriority;
	const canAdd = hasName && quickAddTarget !== null && !isCreating;

	const withoutKind = (kind: QuickAddToken["kind"]) => {
		const token = parsed.tokens.find((candidate) => candidate.kind === kind);
		return token ? withoutToken(value, token) : value;
	};
	const chooseDue = (next: string | null) => {
		setValue(withoutKind("due"));
		setPickedDue(next);
	};
	const choosePriority = (next: TaskPriority | null) => {
		setValue(withoutKind("priority"));
		setPickedPriority(next);
	};

	const submit = async () => {
		if (!canAdd || quickAddTarget === null) return;
		const added = await createTask({
			target: quickAddTarget,
			title,
			due: taskDue,
			priority: taskPriority,
			description: description.trim() || null,
		});
		if (!added) return;
		setValue((current) => (current === value ? "" : current));
		setDescription("");
		setPickedDue(due);
		setPickedPriority(null);
	};

	return (
		<div
			className="tasksQuickAdd"
			role="group"
			aria-label={t("tasks.quickAdd.label")}
			onKeyDown={(event) => {
				if (event.key !== "Escape" || !(event.target instanceof Node)) return;
				if (!event.currentTarget.contains(event.target)) return;
				event.preventDefault();
				closeQuickAdd();
			}}
		>
			<QuickAddInput
				value={value}
				tokens={parsed.tokens}
				dueTone={parsed.due ? dueTone(parsed.due, today) : null}
				priorityLevel={priorityLevel(parsed.priority)}
				label={t("tasks.quickAdd.inputLabel")}
				placeholder={t("tasks.quickAdd.placeholder")}
				onChange={setValue}
				onSubmit={() => void submit()}
				onCancel={closeQuickAdd}
			/>
			<input
				className="tasksQuickAddDescription"
				type="text"
				aria-label={t("tasks.quickAdd.descriptionLabel")}
				placeholder={t("tasks.quickAdd.description")}
				value={description}
				autoComplete="off"
				onChange={(event) => setDescription(event.target.value)}
				onKeyDown={(event) => {
					if (isImeComposing(event)) {
						event.stopPropagation();
						return;
					}
					if (event.key !== "Enter") return;
					event.preventDefault();
					void submit();
				}}
			/>
			<QuickAddToolbar
				due={taskDue}
				priority={taskPriority}
				tags={parsed.tokens.filter((token) => token.kind === "tag")}
				canAdd={canAdd}
				onDueChange={chooseDue}
				onPriorityChange={choosePriority}
				onAddTag={(tag) => setValue(`${value.trimEnd()} #${tag} `.trimStart())}
				onRemoveTag={(token) => setValue(withoutToken(value, token))}
				onCancel={closeQuickAdd}
				onSubmit={() => void submit()}
			/>
		</div>
	);
}
