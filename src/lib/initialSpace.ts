import { extractErrorMessage } from "./errorUtils";
import { isOnboardingDue, recordOnboardingCompleted } from "./onboardingState";
import { queryClient } from "./queryClient";
import { type AppSettings, loadSettings } from "./settings";
import { SETTINGS_QUERY_KEY } from "./settingsStore";
import { type FileTreeAppearance, type FsEntry, invoke } from "./tauri";
import { prefetchRestorableWorkspaceSession } from "./workspaceSession";

export interface InitialFileTree {
	rootEntries: FsEntry[];
	itemAppearance: Record<string, FileTreeAppearance>;
	pinnedFiles: string[];
}

export interface InitialSpace {
	spacePath: string | null;
	fileTree: InitialFileTree | null;
	welcomeNotePath: string | null;
	recentSpaces: string[];
	settings: AppSettings | null;
	showOnboarding: boolean;
	error: string;
}

async function loadInitialFileTree(): Promise<InitialFileTree | null> {
	try {
		const [rootEntries, itemAppearance, pinnedFiles] = await Promise.all([
			invoke("space_list_dir", {}),
			invoke("file_tree_appearance_list"),
			invoke("pinned_files_list"),
		]);
		return { rootEntries, itemAppearance, pinnedFiles };
	} catch {
		return null;
	}
}

export async function resolveInitialSpace(): Promise<InitialSpace> {
	const initial: InitialSpace = {
		spacePath: null,
		fileTree: null,
		welcomeNotePath: null,
		recentSpaces: [],
		settings: null,
		showOnboarding: false,
		error: "",
	};
	try {
		const settings = await loadSettings();
		initial.settings = settings;
		initial.recentSpaces = settings.recentSpaces;
		const savedSpacePath =
			settings.currentSpacePath && settings.recentSpaces.includes(settings.currentSpacePath)
				? settings.currentSpacePath
				: null;
		const [currentWindowSpace] = await Promise.all([
			invoke("space_get_current_info"),
			invoke("index_set_people_mentions_as_tags_enabled", {
				enabled: settings.editor.enablePeopleMentionsAsTags,
			}).catch((error: unknown) => {
				console.warn("Failed to sync people mentions setting with index runtime", error);
			}),
		]);
		const space =
			currentWindowSpace ??
			(savedSpacePath
				? await invoke("space_open", { path: savedSpacePath }).catch(() => null)
				: null);
		if (!space) {
			initial.showOnboarding = await isOnboardingDue(settings);
		} else {
			void recordOnboardingCompleted().catch((error: unknown) => {
				console.warn("Failed to record that onboarding is complete", error);
			});
			initial.spacePath = space.root;
			initial.welcomeNotePath = space.welcome_note_path ?? null;
			const [spaceSettings, fileTree] = await Promise.all([
				loadSettings({ spacePath: space.root }),
				loadInitialFileTree(),
			]);
			initial.settings = spaceSettings;
			initial.fileTree = fileTree;
			queryClient.setQueryData(SETTINGS_QUERY_KEY, spaceSettings);
			if (!initial.welcomeNotePath) {
				await prefetchRestorableWorkspaceSession(space.root, spaceSettings.ui.resumeLastSession);
			}
		}
	} catch (error) {
		initial.error = extractErrorMessage(error);
	}
	return initial;
}
