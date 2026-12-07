import type { Dispatch, SetStateAction } from "react";
import { useMutation, useQuery } from "@tanstack/react-query";
import { parseISO } from "date-fns";
import { useTranslation } from "react-i18next";
import { HugeiconsIcon } from "@/components/HugeiconsIcon";
import { CheckmarkCircle02Icon, CheckmarkSquare02Icon } from "@hugeicons/core-free-icons";
import { getTodayDateString } from "../../lib/dailyNotes";
import { extractErrorMessage } from "../../lib/errorUtils";
import { isImeComposing } from "../../lib/imeComposition";
import { KEY_GLYPHS } from "../../lib/shortcuts/platform";
import { fetchAllTags } from "../../contexts/FileTreeContext";
import {
	type QuickAddToken,
	parseQuickAdd,
	quickAddHasName,
	withoutToken,
} from "../../lib/taskFields/quickAdd";
import { invoke, type TaskPriority } from "../../lib/tauri";
import { toast } from "../../lib/toast";
import { QuickAddDateChip } from "../tasks/quickAdd/QuickAddDateChip";
import { QuickAddInput } from "../tasks/quickAdd/QuickAddInput";
import { QuickAddPriorityChip } from "../tasks/quickAdd/QuickAddPriorityChip";
import { QuickAddTagChips } from "../tasks/quickAdd/QuickAddTagChips";
import { dueTone } from "../tasks/model/taskDates";
import { priorityLevel } from "../tasks/model/taskPriority";

interface NewTask {
	title: string;
	due: string | null;
	priority: TaskPriority | null;
	description: string | null;
}

export interface QuickNoteTaskDraft {
	value: string;
	description: string;
	due: string | null;
	priority: TaskPriority | null;
}

export const EMPTY_TASK_DRAFT: QuickNoteTaskDraft = {
	value: "",
	description: "",
	due: null,
	priority: null,
};

const SPACE_TAGS_KEY = "quick-note-space-tags";

interface QuickNoteTaskFormProps {
	areaRef: (element: HTMLDivElement | null) => void;
	contentRef: (element: HTMLDivElement | null) => void;
	notePath: string;
	resolveNotePath: () => string;
	draft: QuickNoteTaskDraft;
	onDraftChange: Dispatch<SetStateAction<QuickNoteTaskDraft>>;
	confirmation: string;
	onAdded: (notePath: string) => void;
	onCancel: () => void;
	cancelError: unknown;
}

export function QuickNoteTaskForm({
	areaRef,
	contentRef,
	notePath,
	resolveNotePath,
	draft,
	onDraftChange,
	confirmation,
	onAdded,
	onCancel,
	cancelError,
}: QuickNoteTaskFormProps) {
	const { t } = useTranslation("shell");
	const { value, description } = draft;
	const today = getTodayDateString();
	const parsed = parseQuickAdd(value, parseISO(today));
	const due = parsed.due ?? draft.due;
	const priority = parsed.priority ?? draft.priority;
	const spaceTags = useQuery({ queryKey: [SPACE_TAGS_KEY], queryFn: fetchAllTags });
	const update = (changes: Partial<QuickNoteTaskDraft>) => onDraftChange({ ...draft, ...changes });
	const withoutKind = (kind: QuickAddToken["kind"]) => {
		const token = parsed.tokens.find((candidate) => candidate.kind === kind);
		return token ? withoutToken(value, token) : value;
	};

	const addTask = useMutation({
		mutationFn: async ({ task }: { task: NewTask; draft: QuickNoteTaskDraft }) => {
			const spacePath = await invoke("space_get_current");
			if (!spacePath) throw new Error(t("quickNoteWindow.noSpace"));
			const result = await invoke("tasks_create", {
				request: { space_path: spacePath, note_path: resolveNotePath(), ...task },
			});
			if (result.outcome.kind === "conflict") throw new Error(t("tasks.conflictChanged"));
			if (result.outcome.kind === "failed") throw new Error(result.outcome.message);
			if (result.outcome.kind === "index_failed")
				toast.warning(t("tasks.indexFailed"), { description: t("tasks.indexFailedDetail") });
			return result.note_path;
		},
		onSuccess: (addedPath, { draft: submitted }) => {
			onDraftChange((current) => (current === submitted ? EMPTY_TASK_DRAFT : current));
			onAdded(addedPath);
		},
	});
	const canAdd = quickAddHasName(parsed) && !addTask.isPending;

	const submit = () => {
		if (!canAdd) return;
		addTask.mutate({
			task: {
				title: parsed.title.trim(),
				due,
				priority,
				description: description.trim() || null,
			},
			draft,
		});
	};

	return (
		<>
			<div className="quickNoteTaskForm" ref={areaRef}>
				<div className="quickNoteTaskFields" ref={contentRef}>
					<QuickAddInput
						value={value}
						tokens={parsed.tokens}
						dueTone={parsed.due ? dueTone(parsed.due, today) : null}
						priorityLevel={priorityLevel(parsed.priority)}
						label={t("tasks.quickAdd.inputLabel")}
						placeholder={t("tasks.quickAdd.placeholder")}
						onChange={(next) => {
							update({ value: next });
							if (addTask.isError) addTask.reset();
						}}
						onSubmit={submit}
						onCancel={onCancel}
					/>
					<input
						className="tasksQuickAddDescription"
						type="text"
						aria-label={t("tasks.quickAdd.descriptionLabel")}
						placeholder={t("tasks.quickAdd.description")}
						value={description}
						autoComplete="off"
						onChange={(event) => update({ description: event.target.value })}
						onKeyDown={(event) => {
							if (isImeComposing(event)) return;
							if (event.key === "Enter") {
								event.preventDefault();
								submit();
							}
							if (event.key === "Escape") {
								event.preventDefault();
								onCancel();
							}
						}}
					/>
					<div className="tasksQuickAddToolbar">
						<QuickAddDateChip
							today={today}
							due={due}
							onChange={(next) => update({ value: withoutKind("due"), due: next })}
						/>
						<QuickAddPriorityChip
							priority={priority}
							onChange={(next) => update({ value: withoutKind("priority"), priority: next })}
						/>
						<QuickAddTagChips
							spaceTags={spaceTags.data ?? []}
							tags={parsed.tokens.filter((token) => token.kind === "tag")}
							onAdd={(tag) => update({ value: `${value.trimEnd()} #${tag} `.trimStart() })}
							onRemove={(token) => update({ value: withoutToken(value, token) })}
						/>
					</div>
				</div>
			</div>
			<footer className="quickNoteFooter">
				<div className="quickNoteFooterStatus" aria-live="polite">
					{addTask.error || cancelError ? (
						<span className="quickNoteFooterError">
							{extractErrorMessage(addTask.error ?? cancelError)}
						</span>
					) : (
						<span className="quickNoteFooterHint" title={notePath}>
							{t("quickNoteWindow.addsTaskTo", { path: notePath })}
						</span>
					)}
				</div>
				<button type="button" className="quickNoteCancelButton" onClick={onCancel}>
					{t("quickNoteWindow.cancel")}
				</button>
				<button
					type="button"
					className="quickNoteSaveButton"
					data-state={confirmation ? "saved" : undefined}
					disabled={!canAdd && !confirmation}
					onClick={submit}
				>
					{confirmation ? (
						<>
							<HugeiconsIcon
								icon={CheckmarkCircle02Icon}
								size="var(--icon-lg)"
								aria-hidden="true"
							/>
							<span className="quickNoteSaveLabel">
								{t("tasks.quickAdd.added", { note: confirmation })}
							</span>
						</>
					) : (
						<>
							<HugeiconsIcon
								icon={CheckmarkSquare02Icon}
								size="var(--icon-lg)"
								aria-hidden="true"
							/>
							<span className="quickNoteSaveLabel">{t("quickNoteWindow.addTask")}</span>
							<kbd className="quickNoteSaveShortcut" aria-hidden="true">
								{KEY_GLYPHS.Enter}
							</kbd>
						</>
					)}
				</button>
			</footer>
		</>
	);
}
