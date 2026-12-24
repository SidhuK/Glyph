import { useId } from "react";
import { useTranslation } from "react-i18next";
import type { OnboardingFolder } from "../useOnboardingFolder";
import { SettingsError } from "./SettingsError";
import { type PaneEntrance, StepPane } from "./StepPane";

const FOLDER_NAME_MAX_LENGTH = 28;

interface FolderStepProps {
	entrance: PaneEntrance;
	folder: OnboardingFolder;
}

export function FolderStep({ entrance, folder }: FolderStepProps) {
	const { t } = useTranslation("onboarding");
	const id = useId();
	const { draft, edit, problem } = folder;
	const isBusy = folder.isOpening || folder.isPicking;
	const problemId = `${id}-problem`;
	const isNew = draft.source === "new";

	return (
		<StepPane
			step="folder"
			entrance={entrance}
			footer={
				<>
					<label className="onboardingSwitchRow">
						<span>
							<span className="onboardingChoiceTitle">{t("folder.daily")}</span>
							<span className="onboardingChoiceBody">{t("folder.dailyBody")}</span>
						</span>
						<input
							type="checkbox"
							role="switch"
							className="onboardingHiddenInput"
							checked={draft.keepDailyNote}
							aria-disabled={isBusy}
							onChange={(event) => edit({ keepDailyNote: event.currentTarget.checked })}
						/>
						<span className="onboardingSwitch" aria-hidden="true" />
					</label>
					{problem ? (
						<p id={problemId} className="onboardingError" role="alert">
							{problem}
						</p>
					) : null}
					<SettingsError />
				</>
			}
		>
			<div role="radiogroup" aria-label={t("folder.groupLabel")}>
				<div className="onboardingSource">
					<input
						id={`${id}-new`}
						type="radio"
						className="onboardingHiddenInput"
						name={id}
						checked={isNew}
						aria-disabled={isBusy}
						onChange={() => edit({ source: "new" })}
					/>
					<span className="onboardingRadio" aria-hidden="true" />
					<div className="onboardingSourceBody">
						<label htmlFor={`${id}-new`} className="onboardingSourceLabel">
							<span className="onboardingChoiceTitle">{t("folder.newTitle")}</span>
							<span className="onboardingChoiceBody">{t("folder.newBody")}</span>
						</label>
						<input
							type="text"
							className="onboardingNameInput"
							value={draft.name}
							maxLength={FOLDER_NAME_MAX_LENGTH}
							aria-label={t("folder.nameLabel")}
							aria-invalid={isNew && problem !== null}
							aria-describedby={isNew && problem ? problemId : undefined}
							data-muted={!isNew}
							spellCheck={false}
							autoComplete="off"
							readOnly={isBusy}
							onClick={() => {
								if (!isNew) edit({ source: "new" });
							}}
							onChange={(event) => edit({ source: "new", name: event.currentTarget.value })}
						/>
					</div>
				</div>
				<hr className="onboardingRule" />
				<div className="onboardingSource">
					<input
						id={`${id}-existing`}
						type="radio"
						className="onboardingHiddenInput"
						name={id}
						checked={!isNew}
						aria-disabled={isBusy}
						onChange={() => edit({ source: "existing" })}
						onClick={() => {
							if (!isNew && draft.path !== null) folder.pick();
						}}
					/>
					<span className="onboardingRadio" aria-hidden="true" />
					<label htmlFor={`${id}-existing`} className="onboardingSourceBody onboardingSourceLabel">
						<span className="onboardingChoiceTitle">{t("folder.existingTitle")}</span>
						<span className="onboardingChoiceBody onboardingPath" title={draft.path ?? undefined}>
							{draft.path ?? t("folder.existingBody")}
						</span>
					</label>
				</div>
			</div>
		</StepPane>
	);
}
