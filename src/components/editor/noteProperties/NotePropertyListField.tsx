import { useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { isImeComposing } from "../../../lib/imeComposition";
import { Plus, X } from "../../Icons";
import { WikiLinkSuggestionList, useWikiLinkAutocomplete } from "../hooks/useWikiLinkAutocomplete";
import { WikiLinkedText } from "./WikiLinkedText";

interface NotePropertyListFieldProps {
	name: string;
	items: string[];
	sourcePath?: string | null;
	onChange: (items: string[]) => void;
}

export function NotePropertyListField({
	name,
	items,
	sourcePath,
	onChange,
}: NotePropertyListFieldProps) {
	const { t } = useTranslation("editor");
	const [draft, setDraft] = useState("");
	const inputRef = useRef<HTMLInputElement | null>(null);
	const autocomplete = useWikiLinkAutocomplete({
		enabled: true,
		inputRef,
		value: draft,
		onChange: setDraft,
	});

	const commitDraft = () => {
		autocomplete.close();
		const item = draft.trim();
		setDraft("");
		if (item) onChange([...items, item]);
	};

	const removeItem = (index: number) =>
		onChange(items.filter((_, currentIndex) => currentIndex !== index));

	return (
		<div className="notePropertyTextEditor">
			<div
				role="presentation"
				className="notePropertyTagField"
				onMouseDown={(event) => {
					if (event.target !== event.currentTarget) return;
					event.preventDefault();
					inputRef.current?.focus();
				}}
			>
				{items.map((item, index) => (
					<span
						key={`${index}-${item}`}
						className="notePropertyPill notePropertyListItem"
						data-chip-tone="neutral"
						data-removable=""
						title={item}
					>
						<span className="tagPathLeaf">
							<WikiLinkedText value={item || "—"} sourcePath={sourcePath} />
						</span>
						<button
							type="button"
							className="notePropertyPillRemove"
							aria-label={t("properties.removeItem", { item })}
							onClick={() => removeItem(index)}
						>
							<X size="var(--icon-xs)" aria-hidden="true" />
						</button>
					</span>
				))}
				<input
					ref={inputRef}
					type="text"
					className="plainTextInput notePropertyTagInput"
					value={draft}
					placeholder={items.length > 0 ? "" : t("properties.addItem")}
					data-collapsed={items.length > 0 && !draft ? "" : undefined}
					aria-label={`${name}: ${t("properties.addItem")}`}
					onChange={(event) => {
						setDraft(event.target.value);
						autocomplete.refresh(event.target.value, event.currentTarget.selectionStart);
					}}
					onBlur={commitDraft}
					onKeyDown={(event) => {
						if (isImeComposing(event)) return;
						if (autocomplete.handleKeyDown(event)) return;
						if (event.key === "Enter") {
							event.preventDefault();
							commitDraft();
							return;
						}
						if (event.key !== "Backspace" || draft || items.length === 0) return;
						event.preventDefault();
						removeItem(items.length - 1);
					}}
				/>
				{items.length > 0 ? (
					<button
						type="button"
						className="notePropertyTagAdd"
						aria-label={t("properties.addItem")}
						onClick={() => inputRef.current?.focus()}
					>
						<Plus size="var(--icon-xs)" aria-hidden="true" />
					</button>
				) : null}
			</div>
			{autocomplete.items.length > 0 ? (
				<WikiLinkSuggestionList
					items={autocomplete.items}
					activeIndex={autocomplete.activeIndex}
					className="notePropertyWikiLinkSuggestions"
					onSelect={autocomplete.select}
					onHighlight={autocomplete.highlight}
				/>
			) : null}
		</div>
	);
}
