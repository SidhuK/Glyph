import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { extractErrorMessage } from "../../lib/errorUtils";
import { selectSpaceFolder } from "../../lib/selectSpaceFolder";
import { loadSettings } from "../../lib/settings";
import { basename, parentDir } from "../../utils/path";
import type {
	OnboardingCurrentFolder,
	OnboardingFolderChoice,
	OnboardingProps,
	OnboardingRequest,
} from "./onboardingContract";

export const FOLDER_ACTION_KEY = ["onboarding", "folder"] as const;

export type FolderPose = "closed" | "daily" | "full" | "fullDaily";

interface FolderDraft {
	readonly source: OnboardingFolderChoice["kind"];
	readonly name: string;
	readonly path: string | null;
	readonly keepDailyNote: boolean;
}

function choiceFrom(draft: FolderDraft, name: string): OnboardingFolderChoice | null {
	if (draft.source === "new") return { kind: "new", name };
	return draft.path === null ? null : { kind: "existing", path: draft.path };
}

function poseFor(choice: OnboardingFolderChoice | null, keepDailyNote: boolean): FolderPose {
	if (choice?.kind === "existing") return keepDailyNote ? "fullDaily" : "full";
	return choice && keepDailyNote ? "daily" : "closed";
}

export function useOnboardingFolder(
	openWorkspace: OnboardingProps["openWorkspace"],
	currentFolder: OnboardingCurrentFolder | null,
) {
	const { t } = useTranslation("onboarding");
	const queryClient = useQueryClient();
	const [draft, setDraft] = useState<FolderDraft>(() => ({
		source: currentFolder ? "existing" : "new",
		name: t("folder.defaultName"),
		path: currentFolder?.path ?? null,
		keepDailyNote: currentFolder?.keepsDailyNote ?? false,
	}));
	const opening = useMutation({
		mutationKey: FOLDER_ACTION_KEY,
		mutationFn: (request: OnboardingRequest) => openWorkspace(request),
		networkMode: "always",
	});
	const picking = useMutation({
		mutationKey: FOLDER_ACTION_KEY,
		mutationFn: async () => {
			const path = await selectSpaceFolder(t("folder.pickerTitle"));
			if (path === null) return null;
			const { dailyNotes } = await loadSettings({ spacePath: path });
			return { path, keepsDailyNote: dailyNotes.folder !== null };
		},
		networkMode: "always",
		onSuccess: (picked) => {
			if (picked === null) return;
			setDraft((current) => ({
				...current,
				source: "existing",
				path: picked.path,
				keepDailyNote: picked.keepsDailyNote || (current.path === null && current.keepDailyNote),
			}));
		},
	});

	const name = draft.name.trim() || t("folder.defaultName");
	const choice = choiceFrom(draft, name);
	const isOpened = opening.data?.ok === true;
	const isOpening = opening.isPending || isOpened;
	const path = choice?.kind === "existing" ? choice.path : null;

	const problem = (() => {
		const failure = opening.error ?? picking.error;
		if (failure) return t("folder.failed", { message: extractErrorMessage(failure) });
		const result = opening.data;
		if (!result || result.ok) return null;
		if (result.reason === "failed") return t("folder.failed", { message: result.message });
		return t(`folder.${result.reason}`, { name });
	})();

	const isActing = () => isOpened || queryClient.isMutating({ mutationKey: FOLDER_ACTION_KEY }) > 0;
	const edit = (change: Partial<FolderDraft>) => {
		if (isActing()) return;
		opening.reset();
		picking.reset();
		setDraft((current) => ({ ...current, ...change }));
	};
	const pick = () => {
		if (isActing()) return;
		opening.reset();
		picking.mutate();
	};

	return {
		draft,
		choice,
		title: path === null ? name : basename(path),
		location: path === null ? t("folder.documents") : basename(parentDir(path)),
		pose: poseFor(choice, draft.keepDailyNote),
		isOpened,
		isOpening,
		isPicking: picking.isPending,
		problem,
		edit,
		pick,
		submit: () => {
			if (isActing()) return;
			if (choice) opening.mutate({ folder: choice, keepDailyNote: draft.keepDailyNote });
			else pick();
		},
	};
}

export type OnboardingFolder = ReturnType<typeof useOnboardingFolder>;
