import { HugeiconsIcon } from "@/components/HugeiconsIcon";
import { Tag01Icon } from "@hugeicons/core-free-icons";
import { AnimatePresence, type HTMLMotionProps, m, useIsPresent } from "motion/react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { formatTagLabel } from "@/components/editor/noteProperties/utils";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/shadcn/popover";
import type { QuickAddToken } from "@/lib/taskFields/quickAdd";
import type { TagCount } from "@/lib/tauri";
import { TaskTagPicker } from "../menus/TaskTagButton";
import { QuickAddChipRemove } from "./QuickAddChipRemove";
import { useQuickAddChipMotion } from "./useQuickAddChipMotion";

interface QuickAddTagChipsProps {
	spaceTags: TagCount[];
	tags: readonly QuickAddToken[];
	onAdd: (tag: string) => void;
	onRemove: (token: QuickAddToken) => void;
}

function QuickAddTagChip({
	token,
	motion,
	onRemove,
}: {
	token: QuickAddToken;
	motion: HTMLMotionProps<"span">;
	onRemove: (token: QuickAddToken) => void;
}) {
	const isPresent = useIsPresent();
	return (
		<m.span
			className="tasksQuickAddChip"
			data-kind="tag"
			inert={!isPresent || undefined}
			{...motion}
		>
			<span className="tasksQuickAddChipLabel">{formatTagLabel(token.value)}</span>
			<QuickAddChipRemove label={token.value} onRemove={() => onRemove(token)} />
		</m.span>
	);
}

export function QuickAddTagChips({ spaceTags, tags, onAdd, onRemove }: QuickAddTagChipsProps) {
	const { t } = useTranslation("shell");
	const [open, setOpen] = useState(false);
	const chipMotion = useQuickAddChipMotion();
	const pick = (tag: string) => {
		setOpen(false);
		onAdd(tag);
	};
	return (
		<>
			<span className="tasksQuickAddChip" data-icon-only="true">
				<Popover open={open} onOpenChange={setOpen}>
					<PopoverTrigger
						render={
							<button
								type="button"
								className="tasksQuickAddChipButton"
								title={t("tasks.properties.tagSearch")}
								aria-label={t("tasks.properties.tagSearch")}
							/>
						}
					>
						<HugeiconsIcon icon={Tag01Icon} size="var(--icon-sm)" aria-hidden="true" />
					</PopoverTrigger>
					<PopoverContent align="start" sideOffset={6} className="tasksPopover">
						{open ? (
							<TaskTagPicker
								tags={spaceTags}
								taken={tags.map((token) => token.value.slice(1))}
								onPick={pick}
							/>
						) : null}
					</PopoverContent>
				</Popover>
			</span>
			<AnimatePresence initial={false} mode="popLayout">
				{tags.map((token) => (
					<QuickAddTagChip
						key={token.start}
						token={token}
						motion={chipMotion}
						onRemove={onRemove}
					/>
				))}
			</AnimatePresence>
		</>
	);
}
