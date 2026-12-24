import { queryOptions, useQuery, useQueryClient } from "@tanstack/react-query";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { TFunction } from "i18next";
import { useTranslation } from "react-i18next";
import { useEditorContext, useSpace, useUILayoutContext } from "../../contexts";
import type { SpaceOpenFailure, SpaceOpenRequest } from "../../contexts/SpaceContext";
import { dispatchAppCommand } from "../../lib/commands/commandDispatcher";
import { extractErrorMessage } from "../../lib/errorUtils";
import { buildHelpMenuCommandHandlers } from "../../lib/helpMenu";
import { selectSpaceFolder } from "../../lib/selectSpaceFolder";
import { SPACE_SETTINGS, loadSettings, writeSpaceSetting } from "../../lib/settings";
import { startupSettledWithin, trackStartupWork } from "../../lib/startupReveal";
import { invoke } from "../../lib/tauri";
import { useTauriEvent } from "../../lib/tauriEvents";
import { toast } from "../../lib/toast";
import type {
	OnboardingFolderChoice,
	OnboardingOpenResult,
	OnboardingProps,
	OnboardingRequest,
} from "./onboardingContract";

const DAILY_NOTES_FOLDER = "Daily";
const WORKSPACE_READY_DEADLINE_MS = 3000;

function workspaceSettledQuery(spacePath: string | null) {
	return queryOptions({
		queryKey: ["onboarding", "workspace-settled", spacePath],
		queryFn: () => startupSettledWithin(WORKSPACE_READY_DEADLINE_MS),
		networkMode: "always",
		retry: false,
		staleTime: Number.POSITIVE_INFINITY,
		gcTime: 0,
	});
}

function spaceRequestFor(folder: OnboardingFolderChoice): SpaceOpenRequest {
	return folder.kind === "new"
		? { mode: "createNamed", name: folder.name }
		: { mode: "open", path: folder.path };
}

function onboardingFailure(
	failure: SpaceOpenFailure,
	t: TFunction<"onboarding">,
): OnboardingOpenResult {
	switch (failure.reason) {
		case "nameTaken":
		case "nameInvalid":
			return { ok: false, reason: failure.reason };
		case "accessDenied":
			return { ok: false, reason: "failed", message: t("folder.accessDenied") };
		case "busy":
			return { ok: false, reason: "failed", message: t("folder.busy") };
		case "failed":
			return { ok: false, reason: "failed", message: failure.message };
	}
}

export function useOnboardingWorkspace(
	onExited: () => void,
): Pick<OnboardingProps, "currentFolder" | "openWorkspace" | "workspaceReady"> {
	const { t } = useTranslation("onboarding");
	const queryClient = useQueryClient();
	const { spacePath, openSpace, onOpenSpaceAtPath } = useSpace();
	const { dailyNotesFolder } = useUILayoutContext();
	const { saveAllEditors } = useEditorContext();
	const { isSuccess: workspaceReady } = useQuery({
		...workspaceSettledQuery(spacePath),
		enabled: spacePath !== null,
	});

	const saveDailyNoteChoice = async (openedPath: string, keepDailyNote: boolean) => {
		try {
			const scope = { spacePath: openedPath };
			const { dailyNotes } = await loadSettings(scope);
			const keepsDailyNote = dailyNotes.folder !== null;
			const isUnchosenFolderSetting = !keepDailyNote && openedPath !== spacePath;
			if (keepDailyNote === keepsDailyNote || isUnchosenFolderSetting) return;
			await writeSpaceSetting(
				SPACE_SETTINGS.dailyNotesFolder,
				keepDailyNote ? DAILY_NOTES_FOLDER : null,
				scope,
			);
		} catch (error) {
			toast.error(t("folder.dailyFailed"), { description: extractErrorMessage(error) });
		}
	};

	const openWorkspace = async (request: OnboardingRequest): Promise<OnboardingOpenResult> => {
		try {
			await saveAllEditors();
		} catch (error) {
			return { ok: false, reason: "failed", message: extractErrorMessage(error) };
		}
		trackStartupWork();
		const result = await openSpace(spaceRequestFor(request.folder));
		if (!result.ok) return onboardingFailure(result, t);
		await saveDailyNoteChoice(result.path, request.keepDailyNote);
		return { ok: true };
	};

	const openPickedFolder = async () => {
		const path = await selectSpaceFolder(t("folder.pickerTitle"));
		if (!path) return;
		await saveAllEditors();
		trackStartupWork();
		if (!(await onOpenSpaceAtPath(path))) return;
		await queryClient.fetchQuery(workspaceSettledQuery(path));
		onExited();
	};

	const handleMenuCommand = ({ command_id }: { command_id: string }) => {
		void dispatchAppCommand(command_id, {
			...buildHelpMenuCommandHandlers(() => {}),
			"open-space": openPickedFolder,
			"create-space": openPickedFolder,
			"close-active-tab": () => getCurrentWindow().close(),
		}).catch((error: unknown) => {
			toast.error(extractErrorMessage(error));
		});
	};

	useTauriEvent("menu:app_command", handleMenuCommand, () => {
		void invoke("menu_take_pending_commands")
			.then((commands) => {
				for (const command of commands) handleMenuCommand(command);
			})
			.catch((error: unknown) => {
				console.error("Failed to take pending menu commands during onboarding", error);
			});
		return undefined;
	});

	const currentFolder =
		spacePath === null ? null : { path: spacePath, keepsDailyNote: dailyNotesFolder !== null };

	return { currentFolder, openWorkspace, workspaceReady };
}
