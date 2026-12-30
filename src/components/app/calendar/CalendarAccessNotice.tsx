import { useMutation } from "@tanstack/react-query";
import { openUrl } from "@tauri-apps/plugin-opener";
import { useTranslation } from "react-i18next";
import {
	CALENDAR_PRIVACY_SETTINGS_URL,
	requestAppleCalendarAccess,
} from "../../../lib/appleCalendar";
import { extractErrorMessage } from "../../../lib/errorUtils";
import { toast } from "../../../lib/toast";
import { Button } from "../../ui/shadcn/button";

interface CalendarAccessNoticeProps {
	access: "denied" | "not_determined";
}

export function CalendarAccessNotice({ access }: CalendarAccessNoticeProps) {
	const { t } = useTranslation("shell");
	const isDenied = access === "denied";
	const resolveAccess = useMutation({
		mutationFn: async () => {
			if (isDenied) await openUrl(CALENDAR_PRIVACY_SETTINGS_URL);
			else await requestAppleCalendarAccess();
		},
		onError: (error) =>
			toast.error(t("calendar.events.accessFailed"), { description: extractErrorMessage(error) }),
	});

	return (
		<div className="calendarAccessNotice">
			<p className="calendarMessage">
				{isDenied ? t("calendar.events.accessDenied") : t("calendar.events.accessNeeded")}
			</p>
			<Button
				type="button"
				variant="secondary"
				size="xs"
				disabled={resolveAccess.isPending}
				onClick={() => resolveAccess.mutate()}
			>
				{isDenied ? t("calendar.events.openSystemSettings") : t("calendar.events.allowAccess")}
			</Button>
		</div>
	);
}
