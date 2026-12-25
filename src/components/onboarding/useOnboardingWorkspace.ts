import { queryOptions, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useTranslation } from "react-i18next";
import { useEditorContext, useSpace, useUILayoutContext } from "../../contexts";
import type { SpaceOpenRequest, SpaceOpenResult } from "../../contexts/SpaceContext";
import { dispatchAppCommand } from "../../lib/commands/commandDispatcher";
import { extractErrorMessage } from "../../lib/errorUtils";
import { buildHelpMenuCommandHandlers } from "../../lib/helpMenu";
import { selectSpaceFolder } from "../../lib/selectSpaceFolder";
import { SPACE_SETTINGS, loadSettings, writeSpaceSetting } from "../../lib/settings";
import { startupSettledWithin, trackStartupWork } from "../../lib/startupReveal";
import { invoke } from "../../lib/tauri";
import { useTauriEvent } from "../../lib/tauriEvents";
import { toast } from "../../lib/toast";

export const FOLDER_ACTION_KEY = ["onboarding", "folder"] as const;
const DAILY_NOTES_FOLDER = "Daily";
const INBOX_FOLDER = "Inbox";
const WORKSPACE_READY_DEADLINE_MS = 3000;

async function ensureInboxFolder(): Promise<string> {
	const entries = await invoke("space_list_dir", {});
	const existing = entries.find(
		(entry) => entry.kind === "dir" && entry.name.toLowerCase() === INBOX_FOLDER.toLowerCase(),
	);
	if (existing) return existing.rel_path;
	await invoke("space_create_dir", { path: INBOX_FOLDER });
	return INBOX_FOLDER;
}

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

export interface OnboardingRequest {
	readonly folder: SpaceOpenRequest;
	readonly keepDailyNote: boolean;
	readonly wantsInbox: boolean;
}

export function useOnboardingWorkspace(onExited: () => void) {
	const { t } = useTranslation("onboarding");
	const { t: tShell } = useTranslation("shell");
	const queryClient = useQueryClient();
	const { spacePath, openSpace, onOpenSpaceAtPath } = useSpace();
	const { dailyNotesFolder } = useUILayoutContext();
	const { prepareEditorsForExternalMutation } = useEditorContext();
	const { isSuccess: workspaceReady } = useQuery({
		...workspaceSettledQuery(spacePath),
		enabled: spacePath !== null,
	});

	const saveDailyNoteChoice = async (openedPath: string, keepDailyNote: boolean) => {
		try {
			const scope = { spacePath: openedPath };
			const { dailyNotes } = await loadSettings(scope);
			if (keepDailyNote === (dailyNotes.folder !== null)) return;
			await writeSpaceSetting(
				SPACE_SETTINGS.dailyNotesFolder,
				keepDailyNote ? DAILY_NOTES_FOLDER : null,
				scope,
			);
		} catch (error) {
			toast.error(t("folder.dailyFailed"), { description: extractErrorMessage(error) });
		}
	};

	const setUpInbox = async (openedPath: string) => {
		try {
			const scope = { spacePath: openedPath };
			const { noteCreation } = await loadSettings(scope);
			if (noteCreation.defaultFolder !== null) return;
			await writeSpaceSetting(
				SPACE_SETTINGS.noteCreationDefaultFolder,
				await ensureInboxFolder(),
				scope,
			);
		} catch (error) {
			toast.error(t("folder.inboxFailed"), { description: extractErrorMessage(error) });
		}
	};

	const canLeaveForFolder = async (path: string | null) =>
		spacePath === null || path === spacePath || (await prepareEditorsForExternalMutation());

	const openWorkspace = async ({
		folder,
		keepDailyNote,
		wantsInbox,
	}: OnboardingRequest): Promise<SpaceOpenResult> => {
		if (!(await canLeaveForFolder(folder.mode === "createNamed" ? null : folder.path))) {
			return { ok: false, reason: "failed", message: tShell("workspace.switchSaveFailed") };
		}
		trackStartupWork();
		const result = await openSpace(folder);
		if (result.ok) {
			await saveDailyNoteChoice(result.path, keepDailyNote);
			if (wantsInbox) await setUpInbox(result.path);
		}
		return result;
	};

	const openingPickedFolder = useMutation({
		mutationKey: FOLDER_ACTION_KEY,
		mutationFn: async () => {
			const path = await selectSpaceFolder(t("folder.pickerTitle"));
			if (!path) return;
			if (!(await canLeaveForFolder(path))) throw new Error(tShell("workspace.switchSaveFailed"));
			trackStartupWork();
			if (!(await onOpenSpaceAtPath(path))) return;
			await queryClient.fetchQuery(workspaceSettledQuery(path));
			onExited();
		},
		networkMode: "always",
		onError: (error) => toast.error(extractErrorMessage(error)),
	});
	const openPickedFolder = () => {
		if (queryClient.isMutating({ mutationKey: FOLDER_ACTION_KEY }) > 0) return;
		openingPickedFolder.mutate();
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
