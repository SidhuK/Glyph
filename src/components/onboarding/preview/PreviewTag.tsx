import { useTranslation } from "react-i18next";
import { type SampleTag, TAG_TONES } from "./sampleNotes";

export function PreviewTag({ tag }: { tag: SampleTag }) {
	const { t } = useTranslation("onboarding");
	return (
		<span className="onboardingPreviewTag" data-chip-tone={TAG_TONES[tag]}>
			{t(`preview.tags.${tag}`)}
		</span>
	);
}
