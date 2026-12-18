import { HugeiconsIcon } from "@/components/HugeiconsIcon";
import { PointerActivationConstraints } from "@dnd-kit/dom";
import { PointerSensor } from "@dnd-kit/react";
import { useSortable } from "@dnd-kit/react/sortable";
import { Cancel01Icon, PinIcon, PinOffIcon } from "@hugeicons/core-free-icons";
import { m, useIsPresent, useReducedMotion } from "motion/react";
import { memo, useCallback, useState } from "react";
import type { AnimationEvent, MouseEvent, MutableRefObject } from "react";
import { useTranslation } from "react-i18next";
import { useHoverPrefetch } from "../../hooks/useHoverPrefetch";
import { EASE_DRAWER, SPRING_SMOOTH_DURATION_MS, SPRING_SMOOTH_EASING } from "../ui/animations";
import { MorphText } from "../ui/MorphText";
import { isPathSpecial } from "./MainTabsBreadcrumbs";
import { MAIN_TAB_DND_TYPE } from "./splitEditorDnd";
import type { WorkspaceTab } from "./useTabManager";

const MAIN_TAB_SENSORS = [
	PointerSensor.configure({
		activationConstraints: [new PointerActivationConstraints.Distance({ value: 5 })],
	}),
];
const MAIN_TAB_GAP_PX = 5;
const TAB_GROW_ANIMATION = "main-tab-grow";
const CONTENT_FADE = { duration: 0.09, ease: "easeOut" } as const;
const COLLAPSE = { duration: 0.18, delay: 0.09, ease: EASE_DRAWER };
const PILL_FADE = { duration: 0.18, delay: 0.09, ease: "easeIn" } as const;
const REDUCED_EXIT = { opacity: 0, transition: { duration: 0.12 } };
const SORT_TRANSITION = { duration: SPRING_SMOOTH_DURATION_MS, easing: SPRING_SMOOTH_EASING };

interface TabItemProps {
	paneId: string;
	tab: WorkspaceTab;
	index: number;
	label: string;
	isActive: boolean;
	isNew: boolean;
	suppressClickRef: MutableRefObject<boolean>;
	onSelectTab: (tabId: string) => void;
	onPrefetchTab: (target: string | null) => void;
	onCloseTab: (tabId: string) => void;
	onToggleTabPinned: (tabId: string) => void;
	onStartRenamePath: (path: string) => void;
}

export const TabItem = memo(function TabItem({
	paneId,
	tab,
	index,
	label,
	isActive,
	isNew,
	suppressClickRef,
	onSelectTab,
	onPrefetchTab,
	onCloseTab,
	onToggleTabPinned,
	onStartRenamePath,
}: TabItemProps) {
	const { t } = useTranslation("shell");
	const reduceMotion = useReducedMotion();
	const [isEntering, setIsEntering] = useState(isNew && !reduceMotion);
	const { ref, handleRef, isDragging, isDropTarget } = useSortable({
		id: tab.id,
		index,
		group: `main-tabs:${paneId}`,
		type: MAIN_TAB_DND_TYPE,
		accept: (source) => source.data?.paneId === paneId,
		sensors: MAIN_TAB_SENSORS,
		data: { paneId, tabId: tab.id },
		transition: SORT_TRANSITION,
	});
	const { cancelHoverPrefetch, hoverPrefetchProps } = useHoverPrefetch(() => {
		onPrefetchTab(tab.target);
	});
	const handleSelect = useCallback(() => {
		cancelHoverPrefetch();
		if (suppressClickRef.current) {
			suppressClickRef.current = false;
			return;
		}
		onSelectTab(tab.id);
	}, [cancelHoverPrefetch, onSelectTab, suppressClickRef, tab.id]);
	const handleClose = useCallback(
		(event: MouseEvent<HTMLButtonElement>) => {
			event.stopPropagation();
			onCloseTab(tab.id);
		},
		[onCloseTab, tab.id],
	);
	const handleUnpin = useCallback(
		(event: MouseEvent<HTMLButtonElement>) => {
			event.stopPropagation();
			onToggleTabPinned(tab.id);
		},
		[onToggleTabPinned, tab.id],
	);
	const handleDoubleClick = useCallback(() => {
		if (!tab.target || tab.kind === "blank" || isPathSpecial(tab.target)) return;
		onStartRenamePath(tab.target);
	}, [onStartRenamePath, tab.kind, tab.target]);
	const handleAnimationEnd = (event: AnimationEvent<HTMLDivElement>) => {
		if (event.target === event.currentTarget && event.animationName === TAB_GROW_ANIMATION) {
			setIsEntering(false);
		}
	};

	const title =
		tab.kind === "blank" || (tab.target && isPathSpecial(tab.target))
			? label
			: (tab.target ?? label);
	const isPresent = useIsPresent();
	const contentExit = reduceMotion ? undefined : { opacity: 0, transition: CONTENT_FADE };

	return (
		<m.div
			ref={ref}
			className="mainTabWrap"
			data-pinned={tab.isPinned ? "true" : undefined}
			data-dragging={isDragging ? "true" : undefined}
			data-drop-target={isDropTarget ? "true" : undefined}
			data-entering={isEntering ? "true" : undefined}
			inert={!isPresent || undefined}
			onAnimationEnd={handleAnimationEnd}
			exit={
				reduceMotion
					? REDUCED_EXIT
					: { width: 0, marginRight: -MAIN_TAB_GAP_PX, transition: COLLAPSE }
			}
		>
			{tab.isPinned ? (
				<m.button
					type="button"
					className="mainTabPin"
					onClick={handleUnpin}
					title={t("tabs.unpinNamed", { label })}
					aria-label={t("tabs.unpinNamed", { label })}
					exit={contentExit}
				>
					<HugeiconsIcon icon={PinIcon} size={13} className="mainTabPinIcon mainTabPinIconPinned" />
					<HugeiconsIcon
						icon={PinOffIcon}
						size={13}
						className="mainTabPinIcon mainTabPinIconUnpin"
					/>
				</m.button>
			) : (
				<m.button
					type="button"
					className="mainTabClose"
					onClick={handleClose}
					aria-label={t("tabs.closeNamed", { label })}
					exit={contentExit}
				>
					<HugeiconsIcon icon={Cancel01Icon} size={13} aria-hidden="true" />
				</m.button>
			)}
			<m.button
				ref={handleRef}
				type="button"
				className={`mainTab ${isActive ? "is-active" : ""}`}
				onClick={handleSelect}
				{...hoverPrefetchProps}
				onFocus={() => onPrefetchTab(tab.target)}
				title={title}
				onDoubleClick={handleDoubleClick}
				exit={
					reduceMotion
						? undefined
						: { opacity: 0, paddingLeft: 0, paddingRight: 0, transition: PILL_FADE }
				}
			>
				<m.span className="mainTabText" exit={contentExit}>
					<MorphText
						className="mainTabLabel"
						text={label}
						sourceKey={tab.target ?? tab.id}
						morphFromKey={tab.renamedFrom}
					/>
				</m.span>
			</m.button>
		</m.div>
	);
});
