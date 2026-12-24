import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { useStatusPropertyColors } from "../../hooks/useStatusPropertyColors";
import type { TagCount } from "../../lib/tauri";
import { invoke } from "../../lib/tauri";
import { Plus } from "../Icons";
import { Button } from "../ui/shadcn/button";
import { NotePropertiesToolbar } from "./noteProperties/NotePropertiesToolbar";
import { NotePropertyRow } from "./noteProperties/NotePropertyRow";
import { RawFrontmatterEditor } from "./noteProperties/RawFrontmatterEditor";
import { useNoteProperties } from "./noteProperties/useNoteProperties";
import { normalizeTagToken } from "./noteProperties/utils";

interface NotePropertiesPanelProps {
	frontmatter: string | null;
	sourcePath?: string | null;
	onChange: (frontmatter: string | null) => void;
}

export function NotePropertiesPanel({
	frontmatter,
	sourcePath,
	onChange,
}: NotePropertiesPanelProps) {
	const { t } = useTranslation("editor");
	const {
		mode,
		setMode,
		rows,
		rawDraft,
		updateProperty,
		renameProperty,
		removeProperty,
		addProperty,
		changeRaw,
	} = useNoteProperties({ frontmatter, sourcePath, onChange });
	const [availableTags, setAvailableTags] = useState<TagCount[]>([]);
	const [tagDrafts, setTagDrafts] = useState<Record<string, string>>({});
	const { colors: statusColors, setStatusColor } = useStatusPropertyColors();

	useEffect(() => {
		void invoke("tags_list", { limit: 40 })
			.then((tags) => setAvailableTags(tags))
			.catch(() => setAvailableTags([]));
	}, []);

	const setTagDraft = (rowId: string, value: string) =>
		setTagDrafts((current) => ({ ...current, [rowId]: value }));

	return (
		<div className="notePropertiesPanel">
			<NotePropertiesToolbar
				mode={mode}
				canShowProperties={rows.length > 0 || !rawDraft.trim()}
				onModeChange={setMode}
			/>
			{mode === "raw" ? (
				<RawFrontmatterEditor value={rawDraft} onChange={changeRaw} />
			) : (
				<div className="notePropertiesList">
					{rows.map(({ id, property, resetCount }, index) => (
						<NotePropertyRow
							key={`${id}:${resetCount}`}
							rowId={id}
							index={index}
							property={property}
							sourcePath={sourcePath}
							availableTags={availableTags}
							tagDraft={tagDrafts[id] ?? ""}
							statusColors={statusColors}
							onSetTagDraft={setTagDraft}
							onAddTag={(rowId, propertyIndex, rawValue) => {
								const nextTag = normalizeTagToken(rawValue);
								if (!nextTag) return;
								setTagDraft(rowId, "");
								if (property.value_list.includes(nextTag)) return;
								updateProperty(propertyIndex, {
									value_list: [...property.value_list, nextTag],
								});
							}}
							onRemoveTag={(propertyIndex, tag) =>
								updateProperty(propertyIndex, {
									value_list: property.value_list.filter((currentTag) => currentTag !== tag),
								})
							}
							onUpdate={updateProperty}
							onRename={renameProperty}
							onStatusColorChange={setStatusColor}
							onRemove={removeProperty}
						/>
					))}
					<div className="notePropertyAddWrap">
						<Button
							type="button"
							variant="ghost"
							size="xs"
							className="notePropertyAddButton"
							onClick={addProperty}
						>
							<span className="notePropertyAddIcon" aria-hidden="true">
								<Plus size="var(--icon-sm)" />
							</span>
							{t("properties.add")}
						</Button>
					</div>
				</div>
			)}
		</div>
	);
}
