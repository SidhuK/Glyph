const ATTRIBUTE = String.raw`\s+[A-Za-z_:][A-Za-z0-9_.:-]*(?:\s*=\s*(?:[^\s"'=<>\x60]+|'[^']*'|"[^"]*"))?`;
const OPEN_TAG = String.raw`<[A-Za-z][A-Za-z0-9-]*(?:${ATTRIBUTE})*\s*\/?>`;
const CLOSE_TAG = String.raw`<\/[A-Za-z][A-Za-z0-9-]*\s*>`;
const URI_AUTOLINK = String.raw`<[A-Za-z][A-Za-z0-9+.-]{1,31}:[^\s<>]*>`;
const EMAIL_AUTOLINK = String.raw`<[^\s<>@]+@[^\s<>]+>`;
const OTHER_RAW_HTML = String.raw`<(?:!--|\?|![A-Za-z]|!\[CDATA\[)`;
const UNFINISHED_TAG = String.raw`<\/?[A-Za-z][^<>]*$`;

export const INLINE_TAG_RE = new RegExp(`^(?:${OPEN_TAG}|${CLOSE_TAG})`);

const MEANINGFUL_LESS_THAN_RE = new RegExp(
	`<(?=${[OPEN_TAG, CLOSE_TAG, URI_AUTOLINK, EMAIL_AUTOLINK, OTHER_RAW_HTML, UNFINISHED_TAG]
		.map((pattern) => pattern.slice(1))
		.join("|")})`,
	"g",
);

export function escapeMeaningfulLessThan(text: string): string {
	return text.replace(MEANINGFUL_LESS_THAN_RE, "&lt;");
}
