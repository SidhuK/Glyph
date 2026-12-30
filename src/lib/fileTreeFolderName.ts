const INVALID_FOLDER_NAME_CHARS = /[<>:"/\\|?*]/;

export function spaceLabelFromAbsPath(path: string | null): string {
	if (!path) return "Glyph";
	const normalized = path.replace(/\\/g, "/").replace(/\/+$/, "");
	const parts = normalized.split("/").filter(Boolean);
	return parts[parts.length - 1] ?? path;
}

type FolderNameProblem = "characters" | "leadingDot" | "taken";

export function validateFolderName(
	name: string,
	siblingNames: Iterable<string>,
): FolderNameProblem | null {
	const trimmed = name.trim();
	if (INVALID_FOLDER_NAME_CHARS.test(trimmed)) return "characters";
	if (trimmed.startsWith(".")) return "leadingDot";
	const lower = trimmed.toLowerCase();
	for (const sibling of siblingNames) {
		if (sibling.toLowerCase() === lower) return "taken";
	}
	return null;
}

export function formatCreateFolderLocationLabel(spacePath: string, parentDir: string): string {
	if (!parentDir) return `${spaceLabelFromAbsPath(spacePath)} (root)`;
	return parentDir.split("/").filter(Boolean).join(" / ");
}
