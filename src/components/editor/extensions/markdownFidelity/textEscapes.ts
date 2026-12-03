import type { JSONContent } from "@tiptap/core";
import { readAutolinkStyle } from "./autolink";
import { type TextBoundary, textBoundaryOf } from "./inlineContent";

interface Unit {
	char: string;
	escaped: boolean;
}

const WORD_CHAR_RE = /[\p{L}\p{N}]/u;
const WHITESPACE_RE = /\s/u;
const URL_RE = /(?<=^|[\s(])(?:https?:\/\/|www\.)[^\s<]*/giu;
const URL_TRAILING_PUNCTUATION_RE = /[?!.,:;*_~'"]+$/;
const URL_SAFE_ESCAPES: ReadonlySet<string> = new Set(["_", "*", "~"]);
const LINK_CONTINUATIONS: ReadonlySet<string> = new Set(["(", "[", "]", "\u2063"]);
const OPENER_GUARDS: ReadonlySet<string | null> = new Set([null, "!", "[", "]"]);
const UNKNOWN_BOUNDARY: TextBoundary = { before: null, after: null };

function toUnits(encoded: string): Unit[] {
	const units: Unit[] = [];
	for (let index = 0; index < encoded.length; index += 1) {
		const char = encoded.charAt(index);
		const next = encoded.charAt(index + 1);
		if (char === "\\" && next) {
			units.push({ char: next, escaped: true });
			index += 1;
		} else {
			units.push({ char, escaped: false });
		}
	}
	return units;
}

function isWordChar(char: string | null): boolean {
	return char !== null && WORD_CHAR_RE.test(char);
}

function isSpace(char: string | null): boolean {
	return char !== null && char !== "" && WHITESPACE_RE.test(char);
}

function urlInteriorIndexes(units: readonly Unit[]): Set<number> {
	const text = units.map((unit) => unit.char).join("");
	const interior = new Set<number>();
	for (const match of text.matchAll(URL_RE)) {
		const url = match[0].replace(URL_TRAILING_PUNCTUATION_RE, "");
		for (let offset = 0; offset < url.length; offset += 1) interior.add(match.index + offset);
	}
	return interior;
}

function bracketKeeps(units: readonly Unit[], boundary: TextBoundary): Set<number> {
	const keep = new Set<number>();
	const open: number[] = [];
	const charAt = (index: number) =>
		units[index]?.char ?? (index < 0 ? boundary.before : boundary.after);
	units.forEach((unit, index) => {
		if (!unit.escaped) return;
		const before = charAt(index - 1);
		const after = charAt(index + 1);
		if (unit.char === "[") {
			open.push(index);
			if (OPENER_GUARDS.has(before) || after === "[" || after === "^") {
				keep.add(index);
			}
			return;
		}
		if (unit.char !== "]") return;
		const opener = open.pop();
		const startsDefinition = after === ":" && (opener === undefined || charAt(opener - 1) === "");
		const closesLink =
			after === null || LINK_CONTINUATIONS.has(after) || before === "]" || startsDefinition;
		if (opener === undefined) {
			if (closesLink || boundary.before === null) keep.add(index);
			return;
		}
		if (closesLink || keep.has(opener)) {
			keep.add(index);
			keep.add(opener);
		}
	});
	if (boundary.after === null) for (const index of open) keep.add(index);
	return keep;
}

function keepsEscape(units: readonly Unit[], index: number, boundary: TextBoundary): boolean {
	const unit = units[index];
	const before = units[index - 1]?.char ?? boundary.before;
	const after = units[index + 1]?.char ?? boundary.after;
	if (unit?.char === "_") return !(isWordChar(before) && isWordChar(after));
	if (unit?.char === "*") return !(isSpace(before) && isSpace(after));
	return true;
}

function hasLinkMark(node: JSONContent): boolean {
	return (node.marks ?? []).some((mark) => mark.type === "link");
}

export function isAutolinkText(node: JSONContent): boolean {
	return (node.marks ?? []).some(
		(mark) => mark.type === "link" && readAutolinkStyle(mark.attrs) !== null,
	);
}

export function relaxMarkdownEscapes(encoded: string, node: JSONContent): string {
	if (!encoded.includes("\\")) return encoded;
	const boundary = textBoundaryOf(node) ?? UNKNOWN_BOUNDARY;
	const units = toUnits(encoded);
	const linked = hasLinkMark(node);
	const urlInterior = linked ? new Set<number>() : urlInteriorIndexes(units);
	const brackets = linked ? null : bracketKeeps(units, boundary);
	return units
		.map((unit, index) => {
			if (!unit.escaped) return unit.char;
			const isBracket = unit.char === "[" || unit.char === "]";
			const keep = isBracket
				? !brackets || brackets.has(index)
				: !(urlInterior.has(index) && URL_SAFE_ESCAPES.has(unit.char)) &&
					keepsEscape(units, index, boundary);
			return keep ? `\\${unit.char}` : unit.char;
		})
		.join("");
}
