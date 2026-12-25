import { useState } from "react";
import { useTranslation } from "react-i18next";
import type { NoteProperty, TagCount } from "../../../lib/tauri";
import { Toggle } from "../../base/toggle/toggle";
import { ChangeOldStatusesDialog } from "../../status/ChangeOldStatusesDialog";
import { PropertyOptionPicker } from "../../status/PropertyOptionPicker";
import type { EditorTextColor } from "../textColors";
import { TextPropertyValueField } from "./TextPropertyValueField";
import { NotePropertyListField } from "./NotePropertyListField";
import { NotePropertyTagField } from "./NotePropertyTagField";

export type NotePropertyValuePatch = Partial<Omit<NoteProperty, "key">>;

export interface NotePropertyValueFieldProps {
	rowId: string;
	index: number;
	property: NoteProperty;
	sourcePath?: string | null;
	availableTags: TagCount[];
	tagDraft: string;
	statusColors: Record<string, EditorTextColor>;
	onSetTagDraft: (rowId: string, value: string) => void;
	onAddTag: (rowId: string, index: number, rawValue: string) => void;
	onRemoveTag: (index: number, tag: string) => void;
	onUpdate: (index: number, patch: NotePropertyValuePatch) => void;
}

export function NotePropertyValueField({
	rowId,
	index,
	property,
	sourcePath,
	availableTags,
	tagDraft,
	statusColors,
	onSetTagDraft,
	onAddTag,
	onRemoveTag,
	onUpdate,
}: NotePropertyValueFieldProps) {
	const { t } = useTranslation("editor");
	const [changingOldStatuses, setChangingOldStatuses] = useState(false);
	if (property.kind === "status") {
		const currentValue = property.value_text ?? "";
		return (
			<>
				<PropertyOptionPicker
					kind="status"
					value={currentValue}
					colors={statusColors}
					triggerClassName="notePropertyStatusTrigger"
					triggerAriaLabel={property.key || "Status property"}
					onChange={(value) => onUpdate(index, { value_text: value })}
					onChangeOldStatuses={() => setChangingOldStatuses(true)}
				/>
				<ChangeOldStatusesDialog open={changingOldStatuses} onOpenChange={setChangingOldStatuses} />
			</>
		);
	}

	if (property.kind === "priority") {
		const currentValue = property.value_text ?? "";
		return (
			<PropertyOptionPicker
				kind="priority"
				value={currentValue}
				triggerClassName="notePropertyStatusTrigger"
				triggerAriaLabel={property.key || "Priority property"}
				onChange={(value) => onUpdate(index, { value_text: value })}
			/>
		);
	}

	if (property.kind === "checkbox") {
		return (
			<Toggle
				slim
				size="sm"
				className="notePropertyToggle"
				ariaLabel={property.key || "Checkbox property"}
				checked={Boolean(property.value_bool)}
				onCheckedChange={(checked) => onUpdate(index, { value_bool: checked })}
			/>
		);
	}

	if (property.kind === "tags") {
		return (
			<NotePropertyTagField
				rowId={rowId}
				index={index}
				property={property}
				availableTags={availableTags}
				tagDraft={tagDraft}
				onSetTagDraft={onSetTagDraft}
				onAddTag={onAddTag}
				onRemoveTag={onRemoveTag}
			/>
		);
	}

	if (property.kind === "list") {
		return (
			<NotePropertyListField
				name={property.key}
				items={property.value_list}
				sourcePath={sourcePath}
				onChange={(items) => onUpdate(index, { value_list: items })}
			/>
		);
	}

	if (property.kind === "nested") {
		return (
			<pre className="notePropertyNestedValue" title={t("properties.nestedReadOnly")}>
				{property.value_text}
			</pre>
		);
	}

	return (
		<TextPropertyValueField
			key={`${property.kind}:${property.value_text ?? ""}`}
			property={property}
			sourcePath={sourcePath}
			onUpdate={(patch) => onUpdate(index, patch)}
		/>
	);
}
