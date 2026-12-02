export type AutolinkStyle = "bare" | "angle";

export interface AutolinkBoundary {
	before: string | null;
	afterText: string | null;
}

const BARE_URL_RE = /^https?:\/\/[A-Za-z0-9-][^\s<>]*$/i;
const BARE_WWW_RE = /^www\.[A-Za-z0-9-][^\s<>]*$/i;
const BARE_URL_SAFE_END_RE = /[A-Za-z0-9/#=+-]$/;
const ANGLE_URL_RE = /^[A-Za-z][A-Za-z0-9+.-]{1,31}:[^\s<>\p{Cc}]*$/u;
const ANGLE_EMAIL_RE =
	/^[A-Za-z0-9.!#$%&'*+/=?^_`{|}~-]+@[A-Za-z0-9](?:[A-Za-z0-9-]{0,61}[A-Za-z0-9])?(?:\.[A-Za-z0-9](?:[A-Za-z0-9-]{0,61}[A-Za-z0-9])?)*$/;
const BARE_EMAIL_RE = /^[A-Za-z0-9._+-]+@[A-Za-z0-9_-]+(?:\.[A-Za-z0-9_-]*[A-Za-z0-9])+$/;
const BARE_BEFORE_RE = /^[\s(*_~]$/u;
const MAX_BARE_PARENTHESIS_DEPTH = 1;
const BARE_AFTER_RE = /^[?!.,:;*_~'")]*(?:\s|$)/u;

function readString(attrs: unknown, key: string): string {
	const value: unknown = attrs && typeof attrs === "object" ? Reflect.get(attrs, key) : undefined;
	return typeof value === "string" ? value : "";
}

function hasBalancedParentheses(url: string): boolean {
	let depth = 0;
	for (const char of url) {
		if (char === "(") depth += 1;
		if (char === ")") depth -= 1;
		if (depth < 0 || depth > MAX_BARE_PARENTHESIS_DEPTH) return false;
	}
	return depth === 0;
}

function hasSafeBareEnd(url: string): boolean {
	if (!hasBalancedParentheses(url)) return false;
	return BARE_URL_SAFE_END_RE.test(url) || url.endsWith(")");
}

function hasBareBoundary({ before, afterText }: AutolinkBoundary): boolean {
	const beforeOk = before === "" || (before !== null && BARE_BEFORE_RE.test(before));
	return beforeOk && afterText !== null && BARE_AFTER_RE.test(afterText);
}

interface AutolinkForms {
	bare: boolean;
	angle: boolean;
}

function autolinkForms(href: string, text: string): AutolinkForms | null {
	if (href === text) {
		return {
			bare: BARE_URL_RE.test(text) && hasSafeBareEnd(text),
			angle: ANGLE_URL_RE.test(text),
		};
	}
	if (href === `http://${text}`) {
		return { bare: BARE_WWW_RE.test(text) && hasSafeBareEnd(text), angle: false };
	}
	if (href === `mailto:${text}`) {
		return { bare: BARE_EMAIL_RE.test(text), angle: ANGLE_EMAIL_RE.test(text) };
	}
	return null;
}

export function autolinkStyle(
	attrs: unknown,
	text: string,
	boundary: AutolinkBoundary,
): AutolinkStyle | null {
	const href = readString(attrs, "href");
	if (!href || !text || readString(attrs, "title")) return null;
	const forms = autolinkForms(href, text);
	if (!forms) return null;
	const wantsAngle = attrs && typeof attrs === "object" && Reflect.get(attrs, "angle") === true;
	if (wantsAngle && forms.angle) return "angle";
	if (forms.bare && hasBareBoundary(boundary)) return "bare";
	return forms.angle ? "angle" : null;
}

export function readAutolinkStyle(attrs: unknown): AutolinkStyle | null {
	const style = readString(attrs, "autolink");
	return style === "bare" || style === "angle" ? style : null;
}
