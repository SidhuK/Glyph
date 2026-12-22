import { HugeiconsIcon } from "@/components/HugeiconsIcon";
import { Calendar03Icon, PlusSignIcon, Search01Icon } from "@hugeicons/core-free-icons";
import type { RefObject } from "react";
import { useTranslation } from "react-i18next";
import { FOLIO_FILTER_SHORTCUT_LABEL } from "../folio/FolioFilterField";
import type { HomeDates } from "./useHomeDates";

interface HomeHeaderProps {
	dates: HomeDates;
	query: string;
	scopeName: string | null;
	searchInput: RefObject<HTMLInputElement | null>;
	onQuery: (value: string) => void;
	onSubmit: () => void;
	onOpenDailyNote: () => void;
	onNewNote: () => void;
}

export function HomeHeader({
	dates,
	query,
	scopeName,
	searchInput,
	onQuery,
	onSubmit,
	onOpenDailyNote,
	onNewNote,
}: HomeHeaderProps) {
	const { t } = useTranslation("shell");
	return (
		<header className="homeHeader">
			<h1>
				{dates.weekday} <span>{dates.longDay}</span>
			</h1>
			<div className="homeTools">
				<label className="homeSearch">
					<HugeiconsIcon icon={Search01Icon} size={15} />
					<input
						ref={searchInput}
						type="text"
						inputMode="search"
						value={query}
						placeholder={
							scopeName ? t("home.searchIn", { name: scopeName }) : t("home.search")
						}
						aria-label={t("home.search")}
						aria-keyshortcuts="Meta+F"
						spellCheck={false}
						autoComplete="off"
						onChange={(event) => onQuery(event.currentTarget.value)}
						onKeyDown={(event) => {
							if (event.nativeEvent.isComposing) return;
							if (event.key === "Escape" && query) {
								event.stopPropagation();
								onQuery("");
							}
							if (event.key === "Enter") onSubmit();
						}}
					/>
					{query ? null : <kbd>{FOLIO_FILTER_SHORTCUT_LABEL}</kbd>}
				</label>
				<button type="button" onClick={onOpenDailyNote}>
					<HugeiconsIcon icon={Calendar03Icon} size={15} />
					{t("home.todaysNote")}
				</button>
				<button type="button" onClick={onNewNote}>
					<HugeiconsIcon icon={PlusSignIcon} size={15} />
					{t("home.newNote")}
				</button>
			</div>
		</header>
	);
}
