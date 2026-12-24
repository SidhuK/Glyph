import { useTranslation } from "react-i18next";
import painting from "../../../assets/onboarding-painting.jpg";
import { useOnboardingSettings } from "../OnboardingSettings";
import { PreviewTag } from "./PreviewTag";

function PreviewTask({ text, done = false }: { text: string; done?: boolean }) {
	return (
		<p className="onboardingPreviewTask" data-done={done}>
			<span className="onboardingPreviewCheck" />
			<span>{text}</span>
		</p>
	);
}

export function PreviewNote() {
	const { t } = useTranslation("onboarding");
	const { headings } = useOnboardingSettings();
	return (
		<div className="onboardingPreviewPage" data-colorful-headings={headings !== "plain"}>
			<h1>{t("preview.notes.walk.title")}</h1>
			<p>
				{t("preview.notes.walk.text")} <PreviewTag tag="walks" /> {t("preview.page.routeFrom")}{" "}
				<span className="onboardingPreviewLink">{t("preview.notes.questions.title")}</span>.
			</p>
			<h2>{t("preview.page.beforeWeGo")}</h2>
			<PreviewTask text={t("preview.page.ferry")} done />
			<PreviewTask text={t("preview.page.map")} />
			<h3>{t("preview.page.saw")}</h3>
			<p>{t("preview.page.sawBody")}</p>
			<figure>
				<img src={painting} alt={t("preview.page.imageAlt")} />
				<figcaption>{t("preview.page.caption")}</figcaption>
			</figure>
		</div>
	);
}
