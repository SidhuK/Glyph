import { extractErrorMessage } from "../../../lib/errorUtils";
import { useOnboardingSettings } from "../OnboardingSettings";

export function SettingsError() {
	const { error } = useOnboardingSettings();
	return error ? (
		<p className="onboardingError" role="alert">
			{extractErrorMessage(error)}
		</p>
	) : null;
}
