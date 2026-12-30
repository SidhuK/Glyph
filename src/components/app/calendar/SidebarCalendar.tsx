import { useMutation, useQuery } from "@tanstack/react-query";
import type { MouseEvent } from "react";
import { useTranslation } from "react-i18next";
import { useSpace, useUILayoutContext } from "../../../contexts";
import {
	appleCalendarSettingsQueryOptions,
	setAppleCalendarEnabled,
} from "../../../lib/appleCalendar";
import { extractErrorMessage } from "../../../lib/errorUtils";
import { showNativeContextMenu } from "../../../lib/nativeContextMenu";
import { DURABLE_SETTINGS } from "../../../lib/settings/definitions";
import type { SidebarCalendarLayout } from "../../../lib/settings/model";
import { toast } from "../../../lib/toast";
import { requireSpacePath } from "../../settings/spaceFolderSelection";
import { CalendarView } from "./CalendarView";
import type { OpenPeriodNoteAtDate } from "./useCalendarView";

interface SidebarCalendarProps {
	onOpenPeriodNoteAtDate: OpenPeriodNoteAtDate;
	onOpenFile: (relPath: string) => void;
}

/** Calendar section pinned below the sidebar's file tree. */
export function SidebarCalendar({ onOpenPeriodNoteAtDate, onOpenFile }: SidebarCalendarProps) {
	const { t } = useTranslation("shell");
	const { spacePath } = useSpace();
	const appleCalendar = useQuery(appleCalendarSettingsQueryOptions(spacePath));
	const { sidebarCalendar: settings, setSidebarCalendar, sidebarVisibility } = useUILayoutContext();
	const showsEvents = appleCalendar.data?.enabled === true && settings.showDaySummary;
	const reportUpdateFailure = (error: unknown) =>
		toast.error(t("sidebarCalendar.updateFailed"), { description: extractErrorMessage(error) });
	const setLayout = useMutation({
		mutationFn: (layout: SidebarCalendarLayout) => setSidebarCalendar({ layout }),
		onError: reportUpdateFailure,
	});
	const setCollapsed = useMutation({
		mutationFn: (collapsed: boolean) => setSidebarCalendar({ collapsed }),
		onError: reportUpdateFailure,
	});
	const hideCalendar = useMutation({
		mutationFn: () =>
			DURABLE_SETTINGS.sidebarVisibility.write({ ...sidebarVisibility, calendar: false }),
		onError: reportUpdateFailure,
	});

	const setShowsEvents = useMutation({
		mutationFn: async (shows: boolean) => {
			if (shows) await setSidebarCalendar({ showDaySummary: true });
			await setAppleCalendarEnabled(requireSpacePath(spacePath), shows);
		},
		onError: reportUpdateFailure,
	});

	const handleContextMenu = (event: MouseEvent<HTMLElement>) => {
		const isWeek = settings.layout === "week";
		void showNativeContextMenu(event, [
			{
				label: isWeek
					? t("sidebarCalendar.menu.showMonth")
					: t("sidebarCalendar.menu.showWeekStrip"),
				action: () => setLayout.mutate(isWeek ? "month" : "week"),
			},
			{
				type: "check",
				label: t("sidebarCalendar.menu.showAppleCalendarEvents"),
				checked: showsEvents,
				action: () => setShowsEvents.mutate(!showsEvents),
			},
			{ type: "separator" },
			{ label: t("sidebarCalendar.menu.hide"), action: () => hideCalendar.mutate() },
		]).catch((error: unknown) => {
			console.error("Failed to show sidebar calendar context menu", error);
		});
	};

	return (
		<section
			className="sidebarCalendar"
			aria-label={t("sidebar.calendar")}
			onContextMenu={handleContextMenu}
		>
			<CalendarView
				layout={settings.layout}
				dayClick={settings.dayClick}
				showDaySummary={settings.showDaySummary}
				onOpenPeriodNoteAtDate={onOpenPeriodNoteAtDate}
				onOpenNote={onOpenFile}
				onShowMonth={() => setLayout.mutate("month")}
				collapse={{
					collapsed: settings.collapsed,
					onCollapsedChange: (collapsed) => setCollapsed.mutate(collapsed),
				}}
			/>
		</section>
	);
}
