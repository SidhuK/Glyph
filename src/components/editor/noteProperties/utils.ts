import {
	DEFAULT_DATE_DISPLAY_FORMAT,
	type DateDisplayFormat,
	formatDisplayDate,
} from "../../../lib/dateDisplayFormat";
import type { NoteProperty, TagCount } from "../../../lib/tauri";

/** Keep in sync with `TAG_SEGMENT_PATTERN` / `INLINE_TAG_PATTERN` in `src-tauri/src/index/tags.rs`. */
const TAG_SEGMENT_PATTERN = /^[\p{L}\p{N}_][\p{L}\p{M}\p{N}_-]*$/u;

/** Inline `#tag` matcher shared by rich and raw editor decorations. */
export const INLINE_TAG_PATTERN =
	/(^|[^\p{L}\p{M}\p{N}_/#])#([\p{L}\p{N}_][\p{L}\p{M}\p{N}_/-]*)/gu;

const HEX_COLOR_CODE_PATTERN =
	/^(?=[0-9a-f]*\d)(?=[0-9a-f]*[a-f])(?:[0-9a-f]{3,4}|[0-9a-f]{6}|[0-9a-f]{8})$/i;

export function isHexColorCode(name: string): boolean {
	return HEX_COLOR_CODE_PATTERN.test(name);
}

export function humanizePropertyKey(key: string): string {
	if (!key) return "";
	return key.replace(/[_-]+/g, " ").replace(/\b\w/g, (c) => c.toUpperCase());
}

/** Theme palette slots tags rotate through; gray is left out so every tag reads as colored. */
const TAG_COLOR_SLOTS = ["red", "orange", "yellow", "green", "cyan", "blue", "purple"] as const;

type TagColorSlot = (typeof TAG_COLOR_SLOTS)[number];

/** Stable per-name pick of a theme palette slot, so tag colors follow the active theme. The
 * name is hashed without its "#" and case, so `#Testing` in the editor, `testing` in
 * frontmatter and the index's form all get one colour. */
export function tagColorFromName(name: string): TagColorSlot {
	const key = name.trim().replace(/^#+/, "").toLowerCase();
	let hash = 0;
	for (let i = 0; i < key.length; i++) {
		hash = key.charCodeAt(i) + ((hash << 5) - hash);
	}
	return TAG_COLOR_SLOTS[Math.abs(hash) % TAG_COLOR_SLOTS.length];
}

export function formatPropertyDate(
	value: string,
	format: DateDisplayFormat = DEFAULT_DATE_DISPLAY_FORMAT,
): string {
	if (!value) return "";
	return formatDisplayDate(value, format);
}

export function emptyProperty(): NoteProperty {
	return {
		key: "",
		kind: "text",
		value_text: "",
		value_bool: null,
		value_list: [],
	};
}

function fromDelimitedText(value: string): string[] {
	return value
		.split(",")
		.map((item) => item.trim())
		.filter(Boolean);
}

function sanitizeTagText(value: string): string {
	return value
		.trim()
		.replace(/^#+/, "")
		.toLowerCase()
		.replace(/\s+/g, "-")
		.replace(/[^\p{L}\p{M}\p{N}_/-]/gu, "");
}

export function normalizeTagToken(value: string): string | null {
	const normalized = sanitizeTagText(value);
	if (
		!normalized ||
		normalized.startsWith("/") ||
		normalized.endsWith("/") ||
		normalized.includes("//")
	) {
		return null;
	}
	const segments = normalized.split("/");
	return segments.every((segment) => TAG_SEGMENT_PATTERN.test(segment)) ? normalized : null;
}

export function normalizeTagDraftPrefix(value: string): string {
	const normalized = sanitizeTagText(value);
	if (!normalized || normalized.startsWith("/")) {
		return "";
	}
	return normalized;
}

export function formatTagLabel(tag: string): string {
	return tag.startsWith("#") ? tag : `#${tag}`;
}

export interface TagPath {
	parent: string;
	leaf: string;
}

export function splitTagPath(tag: string): TagPath {
	const name = tag.replace(/^#+/, "");
	const slash = name.lastIndexOf("/");
	if (slash < 0) return { parent: "", leaf: name };
	return { parent: name.slice(0, slash + 1), leaf: name.slice(slash + 1) };
}

export function isKindLocked(property: NoteProperty): boolean {
	return (
		property.kind === "nested" || (property.kind === "list" && property.value_list.length > 1)
	);
}

export function normalizeForKind(property: NoteProperty): NoteProperty {
	switch (property.kind) {
		case "checkbox":
			return {
				...property,
				value_bool:
					property.value_bool ?? (property.value_text ?? "").trim().toLowerCase() === "true",
			};
		case "tags":
		case "list":
			return {
				...property,
				value_text: null,
				value_list:
					property.value_list.length > 0
						? property.value_list
						: fromDelimitedText(property.value_text ?? ""),
			};
		case "status":
			return {
				...property,
				value_text:
					property.value_text?.trim() ||
					(property.value_list.length > 0 ? property.value_list[0] : "") ||
					"Not started",
				value_bool: null,
				value_list: [],
			};
		case "priority":
			return {
				...property,
				value_text:
					property.value_text?.trim() ||
					(property.value_list.length > 0 ? property.value_list[0] : "") ||
					"No",
				value_bool: null,
				value_list: [],
			};
		default:
			return {
				...property,
				value_text:
					property.value_text ??
					(property.value_list.length > 0
						? property.value_list.join(", ")
						: property.value_bool != null
							? String(property.value_bool)
							: ""),
				value_list: [],
			};
	}
}

export function buildTagSuggestions(
	availableTags: TagCount[],
	selectedTags: string[],
	draft: string,
	limit = 8,
): Array<{ tag: string; count: number }> {
	const normalizedDraft = normalizeTagDraftPrefix(draft);
	if (!normalizedDraft || normalizedDraft.length < 2) {
		return [];
	}
	const selectedTagSet = new Set(
		selectedTags.map((tag) => normalizeTagToken(tag)).filter((tag): tag is string => Boolean(tag)),
	);
	const descendantPrefix = normalizedDraft.endsWith("/") ? normalizedDraft : `${normalizedDraft}/`;
	return availableTags
		.filter(
			({ tag, is_explicit }) =>
				is_explicit &&
				!selectedTagSet.has(tag) &&
				(tag.startsWith(normalizedDraft) || tag.includes(normalizedDraft)),
		)
		.sort((left, right) => {
			const leftRank = rankSuggestion(left.tag, normalizedDraft, descendantPrefix);
			const rightRank = rankSuggestion(right.tag, normalizedDraft, descendantPrefix);
			if (leftRank !== rightRank) {
				return leftRank - rightRank;
			}
			return left.tag.localeCompare(right.tag);
		})
		.map(({ tag, direct_count }) => ({ tag, count: direct_count }))
		.slice(0, limit);
}

function rankSuggestion(tag: string, normalizedDraft: string, descendantPrefix: string): number {
	if (tag === normalizedDraft) {
		return 0;
	}
	if (tag.startsWith(descendantPrefix)) {
		return 1;
	}
	if (tag.startsWith(normalizedDraft)) {
		return 2;
	}
	return 3;
}
