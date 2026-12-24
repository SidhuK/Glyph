import { useEffect, useState } from "react";
import type { NoteProperty, TagCount } from "../../../lib/tauri";
import { X } from "../../Icons";
import { Button } from "../../ui/shadcn/button";
import { Input } from "../../ui/shadcn/input";
import type { EditorTextColor } from "../textColors";
import { NotePropertyValueField, type NotePropertyValuePatch } from "./NotePropertyValueField";
import { PropertyKindBadge } from "./PropertyKindBadge";
import { humanizePropertyKey } from "./utils";

interface NotePropertyRowProps {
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
	onRename: (index: number, name: string) => void;
	onStatusColorChange: (status: string, color: EditorTextColor | null) => void;
	onRemove: (index: number) => void;
}

export function NotePropertyRow({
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
	onRename,
	onStatusColorChange,
	onRemove,
}: NotePropertyRowProps) {
	const [keyDraft, setKeyDraft] = useState(property.key);
	const [editingKey, setEditingKey] = useState(false);

	useEffect(() => {
		setKeyDraft(property.key);
	}, [property.key]);

	const commitKeyDraft = () => {
		setEditingKey(false);
		const name = keyDraft.trim();
		setKeyDraft(name);
		if (name === property.key) return;
		onRename(index, name);
	};

	return (
		<div className="notePropertyRow">
			<div className="notePropertyIdentity">
				<PropertyKindBadge
					kind={property.kind}
					locked={
						property.kind === "nested" ||
						(property.kind === "list" && property.value_list.length > 1)
					}
					propertyKey={property.key}
					onSelect={(kind) => onUpdate(index, { kind })}
				/>
				<div className="notePropertyKeyWrap">
					{editingKey ? (
						<Input
							value={keyDraft}
							className="plainTextInput notePropertyKeyInput"
							placeholder="Key"
							aria-label="Property name"
							onChange={(event) => setKeyDraft(event.target.value)}
							onBlur={commitKeyDraft}
							onKeyDown={(event) => {
								if (event.key !== "Enter") return;
								event.preventDefault();
								event.currentTarget.blur();
							}}
							autoFocus
						/>
					) : (
						<button
							type="button"
							className="notePropertyKeyLabel"
							onClick={() => setEditingKey(true)}
						>
							{humanizePropertyKey(property.key) || (
								<span className="notePropertyKeyPlaceholder">Property</span>
							)}
						</button>
					)}
				</div>
			</div>
			<div className="notePropertyValueWrap">
				<NotePropertyValueField
					rowId={rowId}
					index={index}
					property={property}
					sourcePath={sourcePath}
					availableTags={availableTags}
					tagDraft={tagDraft}
					statusColors={statusColors}
					onSetTagDraft={onSetTagDraft}
					onAddTag={onAddTag}
					onRemoveTag={onRemoveTag}
					onUpdate={onUpdate}
					onStatusColorChange={onStatusColorChange}
				/>
			</div>
			<Button
				type="button"
				size="icon-sm"
				variant="ghost"
				className="notePropertyRemoveButton"
				onClick={() => onRemove(index)}
				aria-label={`Remove ${property.key || "property"}`}
			>
				<X size="var(--icon-xs)" />
			</Button>
		</div>
	);
}
