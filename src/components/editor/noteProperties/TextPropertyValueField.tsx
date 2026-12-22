import { useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useDateDisplayFormat } from "../../../contexts";
import type { NoteProperty } from "../../../lib/tauri";
import { Edit } from "../../Icons";
import { Button } from "../../ui/shadcn/button";
import { Input } from "../../ui/shadcn/input";
import { WikiLinkSuggestionList, useWikiLinkAutocomplete } from "../hooks/useWikiLinkAutocomplete";
import { findWikiLinkSpans } from "../markdown/wikiLinkCodec";
import type { NotePropertyValuePatch } from "./NotePropertyValueField";
import { WikiLinkedText } from "./WikiLinkedText";
import { formatPropertyDate } from "./utils";

interface TextPropertyValueFieldProps {
	property: NoteProperty;
	sourcePath?: string | null;
	onUpdate: (patch: NotePropertyValuePatch) => void;
}

export function TextPropertyValueField({
	property,
	sourcePath,
	onUpdate,
}: TextPropertyValueFieldProps) {
	const { t } = useTranslation("menu");
	const dateDisplayFormat = useDateDisplayFormat();
	const value = property.value_text ?? "";
	const isTextProperty = property.kind === "text";
	// Dates read as formatted text and only become the native segmented input while edited.
	const isDateProperty = property.kind === "date";
	const containsWikiLinks = isTextProperty && findWikiLinkSpans(value).length > 0;
	const restsAsText = containsWikiLinks || isDateProperty;
	const [draft, setDraft] = useState(value);
	const [isEditing, setIsEditing] = useState(() => !restsAsText);
	const inputRef = useRef<HTMLInputElement | null>(null);
	const wikiLinkAutocomplete = useWikiLinkAutocomplete({
		enabled: isTextProperty && isEditing,
		inputRef,
		value: draft,
		onChange: setDraft,
	});
	const hasWikiLinks = isTextProperty && findWikiLinkSpans(draft).length > 0;

	const commitDraft = () => {
		wikiLinkAutocomplete.close();
		if (draft !== value) onUpdate({ value_text: draft });
		setIsEditing(!hasWikiLinks && !isDateProperty);
	};

	if (!isEditing && isDateProperty) {
		const formatted = formatPropertyDate(draft, dateDisplayFormat);
		return (
			<button
				type="button"
				className="notePropertyDateButton"
				data-empty={formatted ? undefined : "true"}
				onClick={() => setIsEditing(true)}
			>
				{formatted || "—"}
			</button>
		);
	}

	if (!isEditing && hasWikiLinks) {
		return (
			<div className="notePropertyWikiLinkDisplay">
				<WikiLinkedText value={draft} sourcePath={sourcePath} />
				<Button
					type="button"
					variant="ghost"
					size="icon-xs"
					className="notePropertyWikiLinkEdit"
					aria-label={t("submenus.edit")}
					title={t("submenus.edit")}
					onClick={() => setIsEditing(true)}
				>
					<Edit size="var(--icon-xs)" />
				</Button>
			</div>
		);
	}

	return (
		<div className="notePropertyTextEditor">
			<Input
				ref={inputRef}
				autoFocus={hasWikiLinks || isDateProperty}
				className="plainTextInput notePropertyFieldInput"
				style={{ color: "var(--text-primary)" }}
				type={property.kind === "date" ? "date" : property.kind === "url" ? "url" : "text"}
				value={draft}
				placeholder={draft ? "" : "—"}
				aria-label={`${property.key || "Property"} value`}
				onChange={(event) => {
					const nextValue = event.target.value;
					setDraft(nextValue);
					wikiLinkAutocomplete.refresh(nextValue, event.currentTarget.selectionStart);
				}}
				onBlur={commitDraft}
				onFocus={(event) => {
					wikiLinkAutocomplete.refresh(
						event.currentTarget.value,
						event.currentTarget.selectionStart,
					);
				}}
				onClick={(event) => {
					wikiLinkAutocomplete.refresh(
						event.currentTarget.value,
						event.currentTarget.selectionStart,
					);
				}}
				onKeyDown={(event) => {
					if (event.key === "Escape") {
						event.preventDefault();
						wikiLinkAutocomplete.close();
						setDraft(value);
						setIsEditing(!restsAsText);
						return;
					}
					if (wikiLinkAutocomplete.handleKeyDown(event)) return;
					if (event.key !== "Enter") return;
					event.preventDefault();
					event.currentTarget.blur();
				}}
			/>
			{wikiLinkAutocomplete.items.length > 0 ? (
				<WikiLinkSuggestionList
					items={wikiLinkAutocomplete.items}
					activeIndex={wikiLinkAutocomplete.activeIndex}
					className="notePropertyWikiLinkSuggestions"
					onSelect={wikiLinkAutocomplete.select}
					onHighlight={wikiLinkAutocomplete.highlight}
				/>
			) : null}
		</div>
	);
}
