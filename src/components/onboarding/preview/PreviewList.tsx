import { HugeiconsIcon } from "@/components/HugeiconsIcon";
import { PlusSignIcon, SearchIcon } from "@hugeicons/core-free-icons";
import { useTranslation } from "react-i18next";
import painting from "../../../assets/onboarding-painting.jpg";
import { PreviewTag } from "./PreviewTag";
import { SAMPLE_NOTES, SAMPLE_NOTE_COUNT } from "./sampleNotes";

const OPEN_NOTE_ID = "walk";

export function PreviewList() {
	const { t } = useTranslation("onboarding");
	return (
		<div className="onboardingPreviewListInner">
			<div className="onboardingPreviewListHead">
				{t("preview.allNotes")}
				<span>{SAMPLE_NOTE_COUNT}</span>
				<HugeiconsIcon icon={PlusSignIcon} size={16} />
			</div>
			<div className="onboardingPreviewFilter">
				<HugeiconsIcon icon={SearchIcon} size={14} />
				{t("preview.filter")}
			</div>
			{SAMPLE_NOTES.map(({ id, tag }) => (
				<div key={id} className="onboardingPreviewItem" data-open={id === OPEN_NOTE_ID}>
					<div className="onboardingPreviewItemText">
						<b>{t(`preview.notes.${id}.title`)}</b>
						<small>
							{t(`preview.notes.${id}.time`)}
							{tag ? <PreviewTag tag={tag} /> : null}
						</small>
						<p>{t(`preview.notes.${id}.text`)}</p>
					</div>
					{id === OPEN_NOTE_ID ? <img src={painting} alt="" /> : null}
				</div>
			))}
		</div>
	);
}
