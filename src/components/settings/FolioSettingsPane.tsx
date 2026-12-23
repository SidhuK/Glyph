import { useTranslation } from "react-i18next";
import { extractErrorMessage } from "../../lib/errorUtils";
import { DURABLE_SETTINGS } from "../../lib/settings/definitions";
import {
	DEFAULT_FOLIO_VISIBILITY,
	FOLIO_CARD_KEYS,
	FOLIO_LIST_KEYS,
	FOLIO_PAGE_KEYS,
} from "../../lib/settings/folioVisibility";
import { Button } from "../ui/shadcn/button";
import { fileTreeSortOptions } from "./FileTreeSettingsSection";
import { FolioVisibilityRows } from "./FolioVisibilityRows";
import { SettingsRow, SettingsSection } from "./SettingsScaffold";
import { SettingsSelect } from "./SettingsSelect";
import {
	pendingOr,
	useAppearanceSettingsQuery,
	useSettingWrite,
} from "./themes/useAppearanceThemeSettings";

export function FolioSettingsPane() {
	const { t } = useTranslation("settings.folio");
	const settings = useAppearanceSettingsQuery();
	const saveVisibility = useSettingWrite(DURABLE_SETTINGS.folioVisibility);
	const saveSort = useSettingWrite(DURABLE_SETTINGS.folioSortMode);
	const ui = settings.data?.ui;
	const visibility = pendingOr(saveVisibility, ui?.folioVisibility) ?? DEFAULT_FOLIO_VISIBILITY;
	const sortMode =
		pendingOr(saveSort, ui?.folioSortMode) ?? DURABLE_SETTINGS.folioSortMode.defaultValue;
	const disabled = !ui;
	const taskProgressOff = ui?.showTaskProgressRings === false;
	const error = settings.error ?? saveVisibility.error ?? saveSort.error;

	return (
		<div className="settingsPane">
			{error ? (
				<div className="settingsError" role="alert">
					{extractErrorMessage(error)}
				</div>
			) : null}
			<div className="settingsGrid">
				<div className="settingsSectionHeader">
					<div className="settingsSectionHeaderCopy">
						<div className="settingsCardDescription">{t("description")}</div>
					</div>
					<div className="settingsCardActions">
						<Button
							type="button"
							variant="ghost"
							size="sm"
							className="settingsSidebarReset"
							aria-label={t("showEverything")}
							title={t("showEverything")}
							disabled={disabled}
							onClick={() => saveVisibility.mutate(DEFAULT_FOLIO_VISIBILITY)}
						>
							{t("reset")}
						</Button>
					</div>
				</div>
				<SettingsSection
					title={t("list.title")}
					description={t("list.description")}
					searchId="folio-notes-list"
				>
					<SettingsRow
						label={t("sort.label")}
						description={t("sort.description")}
						interactive={false}
						searchId="appearance-layout-folio-sort"
					>
						<SettingsSelect
							aria-label={t("sort.label")}
							value={sortMode}
							disabled={disabled}
							options={fileTreeSortOptions()}
							onValueChange={(mode) => saveSort.mutate(mode)}
						/>
					</SettingsRow>
					<FolioVisibilityRows
						section={t("list.title")}
						keys={FOLIO_LIST_KEYS}
						shown={visibility.list}
						disabled={disabled}
						taskProgressOff={taskProgressOff}
						onChange={(list) => saveVisibility.mutate({ ...visibility, list })}
					/>
				</SettingsSection>
				<SettingsSection
					title={t("page.title")}
					description={t("page.description")}
					searchId="folio-all-notes-page"
				>
					<FolioVisibilityRows
						section={t("page.title")}
						keys={FOLIO_PAGE_KEYS}
						shown={visibility.page}
						disabled={disabled}
						onChange={(page) => saveVisibility.mutate({ ...visibility, page })}
					/>
				</SettingsSection>
				<SettingsSection
					title={t("cards.title")}
					description={t("cards.description")}
					searchId="folio-note-cards"
				>
					<FolioVisibilityRows
						section={t("cards.title")}
						keys={FOLIO_CARD_KEYS}
						shown={visibility.card}
						disabled={disabled}
						taskProgressOff={taskProgressOff}
						onChange={(card) => saveVisibility.mutate({ ...visibility, card })}
					/>
				</SettingsSection>
			</div>
		</div>
	);
}
