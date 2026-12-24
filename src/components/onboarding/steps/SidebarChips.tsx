import { HugeiconsIcon } from "@/components/HugeiconsIcon";
import { useId } from "react";
import { useTranslation } from "react-i18next";
import type { SidebarVisibility } from "../../../lib/settings/model";
import { SIDEBAR_ITEM_ICONS } from "../../app/sidebarItemIcons";
import { SIDEBAR_EXTRAS, type SidebarExtra } from "../sidebarExtras";

interface SidebarChipsProps {
	visibility: SidebarVisibility;
	disabled: boolean;
	onToggle: (item: SidebarExtra, visible: boolean) => void;
}

export function SidebarChips({ visibility, disabled, onToggle }: SidebarChipsProps) {
	const { t } = useTranslation("onboarding");
	const id = useId();
	return (
		<div role="group" aria-labelledby={id}>
			<div id={id} className="onboardingGroupLabel">
				{t("layout.sidebar")}
			</div>
			<div className="onboardingChips">
				{SIDEBAR_EXTRAS.map((item) => (
					<label key={item} className="onboardingChip" title={t(`layout.${item}`)}>
						<input
							type="checkbox"
							className="onboardingHiddenInput"
							checked={visibility[item]}
							disabled={disabled}
							onChange={(event) => onToggle(item, event.currentTarget.checked)}
						/>
						<span className="onboardingChipFace">
							<HugeiconsIcon icon={SIDEBAR_ITEM_ICONS[item]} size={18} aria-hidden="true" />
						</span>
						<span className="onboardingChipName">{t(`layout.${item}`)}</span>
					</label>
				))}
			</div>
		</div>
	);
}
