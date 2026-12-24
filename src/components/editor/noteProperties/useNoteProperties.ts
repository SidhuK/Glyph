import { useMutation } from "@tanstack/react-query";
import { useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { extractErrorMessage } from "../../../lib/errorUtils";
import { type NoteProperty, type NotePropertyEdit, invoke } from "../../../lib/tauri";
import { toast } from "../../../lib/toast";
import type { NotePropertyValuePatch } from "./NotePropertyValueField";
import { emptyProperty, normalizeForKind } from "./utils";

const NOTE_CHANGED = "note_changed";

interface PropertyRow {
	id: string;
	property: NoteProperty;
	savedProperty: NoteProperty;
	resetCount: number;
}

interface PropertyRowEdit {
	rowId: string;
	sourcePath: string | null | undefined;
	edit: NotePropertyEdit;
	property: NoteProperty | null;
}

interface UseNotePropertiesOptions {
	frontmatter: string | null;
	sourcePath: string | null | undefined;
	onChange: (frontmatter: string | null) => void;
}

function normalizeFrontmatter(frontmatter: string | null): string | null {
	return frontmatter?.trim() || null;
}

export function useNoteProperties({ frontmatter, sourcePath, onChange }: UseNotePropertiesOptions) {
	const { t } = useTranslation("editor");
	const scopeId = useId();
	const [mode, setMode] = useState<"properties" | "raw">("properties");
	const [rows, setRows] = useState<PropertyRow[]>([]);
	const [rawDraft, setRawDraft] = useState(frontmatter ?? "");
	const documentRef = useRef({ sourcePath, frontmatter });
	const syncedRef = useRef<{ sourcePath: string | null | undefined; frontmatter: string | null }>({
		sourcePath,
		frontmatter: null,
	});
	const rowIdCounterRef = useRef(0);
	const parseRequestIdRef = useRef(0);

	useEffect(() => {
		const requestId = ++parseRequestIdRef.current;
		const incoming = normalizeFrontmatter(frontmatter);
		if (
			documentRef.current.sourcePath !== sourcePath ||
			normalizeFrontmatter(documentRef.current.frontmatter) !== incoming
		) {
			documentRef.current = { sourcePath, frontmatter };
		}
		setRawDraft(frontmatter ?? "");
		if (
			mode === "raw" ||
			(sourcePath === syncedRef.current.sourcePath && incoming === syncedRef.current.frontmatter)
		) {
			return;
		}
		void invoke("note_frontmatter_parse_properties", { frontmatter })
			.then((parsed) => {
				if (requestId !== parseRequestIdRef.current) return;
				setRows(
					parsed.map((property) => ({
						id: `property-row-${rowIdCounterRef.current++}`,
						property,
						savedProperty: property,
						resetCount: 0,
					})),
				);
				syncedRef.current = { sourcePath, frontmatter: incoming };
			})
			.catch(() => {
				if (requestId !== parseRequestIdRef.current) return;
				setMode("raw");
			});
	}, [frontmatter, mode, sourcePath]);

	const { mutate } = useMutation({
		scope: { id: `note-properties:${scopeId}` },
		networkMode: "always",
		mutationFn: async ({ sourcePath: editedPath, edit }: PropertyRowEdit) => {
			const base = documentRef.current;
			if (base.sourcePath !== editedPath) throw new Error(NOTE_CHANGED);
			const next = await invoke("note_frontmatter_edit_property", {
				frontmatter: base.frontmatter,
				edit,
			});
			if (documentRef.current !== base) throw new Error(NOTE_CHANGED);
			documentRef.current = { sourcePath: editedPath, frontmatter: next };
			return { previous: normalizeFrontmatter(base.frontmatter), next };
		},
		onSuccess: ({ previous, next }, { rowId, sourcePath: editedPath, property }) => {
			setRows((current) =>
				current.flatMap((row) => {
					if (row.id !== rowId) return [row];
					if (!property) return [];
					return [
						{
							...row,
							property: row.property === row.savedProperty ? property : row.property,
							savedProperty: property,
						},
					];
				}),
			);
			const saved = normalizeFrontmatter(next);
			if (saved === previous) return;
			if (syncedRef.current.frontmatter === previous) {
				syncedRef.current = { sourcePath: editedPath, frontmatter: saved };
			}
			setRawDraft(next ?? "");
			onChange(next);
		},
		onError: (error, { rowId }) => {
			const message = extractErrorMessage(error);
			toast.error(t("properties.saveFailed"), {
				description: t(`properties.errors.${message}`, { defaultValue: message }),
			});
			setRows((current) =>
				current.map((row) =>
					row.id === rowId
						? { ...row, property: row.savedProperty, resetCount: row.resetCount + 1 }
						: row,
				),
			);
		},
	});

	const updateProperty = (index: number, patch: NotePropertyValuePatch) => {
		const row = rows[index];
		const property = normalizeForKind({ ...row.property, ...patch });
		const savedProperty = property.key ? row.savedProperty : property;
		setRows((current) =>
			current.map((candidate) =>
				candidate.id === row.id ? { ...candidate, property, savedProperty } : candidate,
			),
		);
		if (!property.key) return;
		mutate({
			rowId: row.id,
			sourcePath: syncedRef.current.sourcePath,
			edit: { type: "set", property },
			property,
		});
	};

	const renameProperty = (index: number, name: string) => {
		const row = rows[index];
		const property = { ...row.property, key: name };
		const edit: NotePropertyEdit = row.property.key
			? { type: "rename", from: row.property.key, to: name }
			: { type: "add", property };
		mutate({ rowId: row.id, sourcePath: syncedRef.current.sourcePath, edit, property });
	};

	const removeProperty = (index: number) => {
		const row = rows[index];
		if (!row.property.key) {
			setRows(rows.filter((current) => current !== row));
			return;
		}
		mutate({
			rowId: row.id,
			sourcePath: syncedRef.current.sourcePath,
			edit: { type: "remove", key: row.property.key },
			property: null,
		});
	};

	const addProperty = () => {
		const id = `property-row-${rowIdCounterRef.current++}`;
		const property = emptyProperty();
		setRows([...rows, { id, property, savedProperty: property, resetCount: 0 }]);
	};

	const changeRaw = (value: string | null, rawText: string) => {
		setRawDraft(rawText);
		onChange(value);
	};

	return {
		mode,
		setMode,
		rows,
		rawDraft,
		updateProperty,
		renameProperty,
		removeProperty,
		addProperty,
		changeRaw,
	};
}
