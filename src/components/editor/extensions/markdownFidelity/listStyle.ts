import type { RenderContext } from "@tiptap/core";

export const DEFAULT_BULLET = "-";
export const DEFAULT_DELIMITER = ".";

const BULLETS: ReadonlySet<unknown> = new Set(["-", "+", "*"]);
const DELIMITERS: ReadonlySet<unknown> = new Set([".", ")"]);
const LIST_MARKER_RE = /^[ \t]*(?:([-+*])|\d{1,9}([.)]))/;

export interface ListStyle {
	bullet: string;
	delimiter: string;
	ordered: boolean;
	start: number;
}

function readAttr(attrs: unknown, key: string): unknown {
	if (typeof attrs !== "object" || attrs === null || !(key in attrs)) return undefined;
	const value: unknown = Reflect.get(attrs, key);
	return value;
}

export function readListStyle(attrs: unknown): ListStyle {
	const bullet = readAttr(attrs, "bullet");
	const delimiter = readAttr(attrs, "delimiter");
	const start = readAttr(attrs, "start");
	return {
		bullet: typeof bullet === "string" && BULLETS.has(bullet) ? bullet : DEFAULT_BULLET,
		delimiter:
			typeof delimiter === "string" && DELIMITERS.has(delimiter) ? delimiter : DEFAULT_DELIMITER,
		ordered: readAttr(attrs, "ordered") === true,
		start: typeof start === "number" && Number.isInteger(start) && start >= 0 ? start : 1,
	};
}

export function listStyleOfSource(raw: string): Pick<ListStyle, "bullet" | "delimiter"> {
	const match = raw.match(LIST_MARKER_RE);
	return { bullet: match?.[1] ?? DEFAULT_BULLET, delimiter: match?.[2] ?? DEFAULT_DELIMITER };
}

export function listItemMarker(ctx: RenderContext): string {
	const style = readListStyle(ctx.meta?.parentAttrs);
	const ordered = ctx.parentType === "orderedList" || style.ordered;
	return ordered ? `${String(style.start + ctx.index)}${style.delimiter} ` : `${style.bullet} `;
}

export function listStyleAttribute<T>(defaultValue: T) {
	return { default: defaultValue, rendered: false, parseHTML: () => defaultValue };
}
