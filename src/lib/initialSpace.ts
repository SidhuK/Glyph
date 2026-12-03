import { extractErrorMessage } from "./errorUtils";
import { queryClient } from "./queryClient";
import { type AppSettings, loadSettings } from "./settings";
import { SETTINGS_QUERY_KEY } from "./settingsStore";
import { invoke } from "./tauri";
import { prefetchRestorableWorkspaceSession } from "./workspaceSession";

export interface InitialSpace {
	spacePath: string | null;
	welcomeNotePath: string | null;
	recentSpaces: string[];
	settings: AppSettings | null;
	error: string;
}

export async function resolveInitialSpace(): Promise<InitialSpace> {
	const initial: InitialSpace = {
		spacePath: null,
		welcomeNotePath: null,
		recentSpaces: [],
		settings: null,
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
		if (space) {
			initial.spacePath = space.root;
			initial.welcomeNotePath = space.welcome_note_path ?? null;
			const spaceSettings = await loadSettings({ spacePath: space.root });
			initial.settings = spaceSettings;
			queryClient.setQueryData(SETTINGS_QUERY_KEY, spaceSettings);
			if (!initial.welcomeNotePath) {
				await prefetchRestorableWorkspaceSession(
					space.root,
					spaceSettings.ui.resumeLastSession,
				).catch(() => null);
			}
		}
	} catch (error) {
		initial.error = extractErrorMessage(error);
	}
	return initial;
}
