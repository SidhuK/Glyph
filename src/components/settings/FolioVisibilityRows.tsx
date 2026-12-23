import { useTranslation } from "react-i18next";
import { SettingsRow, SettingsToggle } from "./SettingsScaffold";

interface FolioVisibilityRowsProps<Key extends string> {
	section: string;
	keys: readonly Key[];
	shown: Readonly<Record<Key, boolean>>;
	disabled: boolean;
	taskProgressOff?: boolean;
	onChange: (shown: Readonly<Record<Key, boolean>>) => void;
}

export function FolioVisibilityRows<Key extends string>({
	section,
	keys,
	shown,
	disabled,
	taskProgressOff,
	onChange,
}: FolioVisibilityRowsProps<Key>) {
	const { t } = useTranslation("settings.folio");

	return keys.map((key) => {
		const item = t(`items.${key}`);
		const blocked = key === "taskProgress" && taskProgressOff;
		const hint = key === "filterField" ? t("filterFieldHint") : undefined;
		return (
			<SettingsRow key={key} label={item} description={blocked ? t("taskProgressOff") : hint}>
				<SettingsToggle
					checked={shown[key]}
					disabled={disabled || blocked}
					ariaLabel={t("itemAria", { section, item })}
					onCheckedChange={(checked) => onChange({ ...shown, [key]: checked })}
				/>
			</SettingsRow>
		);
	});
}
