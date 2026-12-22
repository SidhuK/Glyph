import { basename } from "../../utils/path";
import { formatDatabaseTagLabel } from "../database/databaseTagLabel";
import type { FolioScope } from "./folioScopes";

export function folioScopeName(scope: FolioScope): string | null {
	switch (scope.kind) {
		case "folder":
			return scope.folderPrefix ? basename(scope.folderPrefix) : null;
		case "tag":
			return `#${formatDatabaseTagLabel(scope.tag)}`;
		case "person":
			return `@${scope.handle.replace(/^@/, "")}`;
		default:
			return null;
	}
}
