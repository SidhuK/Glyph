import { createContext, useContext } from "react";
import type { FolioListScope } from "./folioScopes";

interface FolioListContextValue {
	listScope: FolioListScope;
	renamingPath: string | null;
	setRenamingPath: (path: string | null) => void;
}

export const FolioListContext = createContext<FolioListContextValue | null>(null);

export function useFolioListContext(): FolioListContextValue {
	const value = useContext(FolioListContext);
	if (!value) throw new Error("useFolioListContext must be used within FolioListContext");
	return value;
}
