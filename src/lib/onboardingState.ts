import type { AppSettings } from "./settings";
import {
	getSettingsStore,
	loadSettingsEntries,
	saveSettingsStore,
	withSettingsStoreWriteLock,
} from "./settingsStore";

const ONBOARDING_STATE_KEY = "onboarding.state";
const ONBOARDING_STATE_VERSION = 1;

async function isOnboardingCompleted(): Promise<boolean> {
	return (await loadSettingsEntries()).has(ONBOARDING_STATE_KEY);
}

export async function isOnboardingDue(
	settings: Pick<AppSettings, "currentSpacePath" | "recentSpaces">,
): Promise<boolean> {
	const hasUsedSpace = settings.currentSpacePath !== null || settings.recentSpaces.length > 0;
	return !hasUsedSpace && !(await isOnboardingCompleted());
}

export async function recordOnboardingCompleted(): Promise<void> {
	if (await isOnboardingCompleted()) return;
	await withSettingsStoreWriteLock(async () => {
		const store = await getSettingsStore();
		await store.set(ONBOARDING_STATE_KEY, {
			version: ONBOARDING_STATE_VERSION,
			completedAt: Date.now(),
		});
		await saveSettingsStore(store);
	});
}
