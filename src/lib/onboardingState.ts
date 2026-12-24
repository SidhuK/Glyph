import type { AppSettings } from "./settings";
import {
	getSettingsStore,
	loadSettingsEntries,
	saveSettingsStore,
	withSettingsStoreWriteLock,
} from "./settingsStore";

const ONBOARDING_STATE_KEY = "onboarding.state";
const ONBOARDING_STATE_VERSION = 1;

interface OnboardingState {
	version: typeof ONBOARDING_STATE_VERSION;
	completedAt: number | null;
}

function normalizeOnboardingState(value: unknown): OnboardingState {
	const completedAt =
		typeof value === "object" &&
		value !== null &&
		"version" in value &&
		value.version === ONBOARDING_STATE_VERSION &&
		"completedAt" in value &&
		typeof value.completedAt === "number"
			? value.completedAt
			: null;
	return { version: ONBOARDING_STATE_VERSION, completedAt };
}

async function isOnboardingCompleted(): Promise<boolean> {
	const entries = await loadSettingsEntries();
	return normalizeOnboardingState(entries.get(ONBOARDING_STATE_KEY)).completedAt !== null;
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
		} satisfies OnboardingState);
		await saveSettingsStore(store);
	});
}
