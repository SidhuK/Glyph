import { HugeiconsIcon } from "@/components/HugeiconsIcon";
import { Folder01Icon, PinIcon, SidebarLeftIcon } from "@hugeicons/core-free-icons";
import { AnimatePresence, m } from "motion/react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { SIDEBAR_ITEM_ICONS } from "../../app/sidebarItemIcons";
import { useOnboardingSettings } from "../OnboardingSettings";
import { HOUSE } from "../onboardingMotion";
import type { SidebarExtra } from "../sidebarExtras";
import { SAMPLE_FOLDERS, SAMPLE_NOTE_COUNT } from "./sampleNotes";

type RowIcon = (typeof SIDEBAR_ITEM_ICONS)[keyof typeof SIDEBAR_ITEM_ICONS];

interface PreviewRowProps {
	icon: RowIcon;
	kind?: "new" | "active";
	tone?: string;
	children: ReactNode;
}

function PreviewRow({ icon, kind, tone, children }: PreviewRowProps) {
	return (
		<div className="onboardingPreviewRow" data-kind={kind} data-tone={tone}>
			<HugeiconsIcon icon={icon} size={16} />
			{children}
		</div>
	);
}

function PreviewExtra({ item }: { item: SidebarExtra }) {
	const { t } = useTranslation("onboarding");
	const { sidebar } = useOnboardingSettings();
	return (
		<AnimatePresence initial={false}>
			{sidebar[item] ? (
				<m.div
					key={item}
					className="onboardingPreviewExtra"
					initial={{ height: 0, opacity: 0 }}
					animate={{ height: 30, opacity: 1 }}
					exit={{ height: 0, opacity: 0 }}
					transition={{ ...HOUSE, opacity: { duration: 0.18 } }}
				>
					<PreviewRow icon={SIDEBAR_ITEM_ICONS[item]}>{t(`layout.${item}`)}</PreviewRow>
				</m.div>
			) : null}
		</AnimatePresence>
	);
}

export function PreviewSidebar() {
	const { t } = useTranslation("onboarding");
	return (
		<div className="onboardingPreviewSidebarInner">
			<HugeiconsIcon icon={SidebarLeftIcon} size={16} className="onboardingPreviewToggle" />
			<PreviewExtra item="agent" />
			<PreviewRow icon={SIDEBAR_ITEM_ICONS.newNote} kind="new">
				{t("preview.newNote")}
			</PreviewRow>
			<PreviewExtra item="inbox" />
			<PreviewRow icon={SIDEBAR_ITEM_ICONS.allNotes} kind="active">
				{t("preview.allNotes")}
				<span className="onboardingPreviewCount">{SAMPLE_NOTE_COUNT}</span>
			</PreviewRow>
			<PreviewRow icon={SIDEBAR_ITEM_ICONS.databases}>{t("preview.collections")}</PreviewRow>
			<PreviewExtra item="tasks" />
			<PreviewRow icon={SIDEBAR_ITEM_ICONS.connections}>{t("preview.connections")}</PreviewRow>
			<PreviewExtra item="search" />
			<div className="onboardingPreviewFiles">
				<b>{t("preview.files")}</b>
				<HugeiconsIcon icon={Folder01Icon} size={14} />
				<HugeiconsIcon icon={PinIcon} size={14} />
			</div>
			{SAMPLE_FOLDERS.map(({ id, tone }) => (
				<PreviewRow key={id} icon={Folder01Icon} tone={tone}>
					{t(`preview.folders.${id}`)}
				</PreviewRow>
			))}
			<PreviewExtra item="calendar" />
		</div>
	);
}
