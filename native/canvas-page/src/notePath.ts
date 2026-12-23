export function normalizeRelPath(path: string): string {
	return path
		.trim()
		.replace(/\u200b/g, "")
		.replace(/\\/g, "/")
		.replace(/^\/+|\/+$/g, "");
}

export function parentDir(path: string): string {
	const end = path.lastIndexOf("/");
	return end < 0 ? "" : path.slice(0, end);
}

export function displayName(path: string): string {
	const name = path.split("/").filter(Boolean).at(-1) ?? path;
	return name.startsWith(".") ? name : name.replace(/\.[^./]+$/, "") || name;
}

export function safeNotePath(value: string): string | null {
	const path = normalizeRelPath(value);
	const isSafe = !path.split("/").includes("..") && /\.(md|markdown)$/i.test(path);
	return isSafe ? path : null;
}
