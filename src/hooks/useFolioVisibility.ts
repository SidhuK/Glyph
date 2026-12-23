import { useQuery } from "@tanstack/react-query";
import { loadSettings } from "../lib/settings";
import { DEFAULT_FOLIO_VISIBILITY, type FolioVisibility } from "../lib/settings/folioVisibility";
import { SETTINGS_QUERY_KEY } from "../lib/settingsStore";

export function useFolioVisibility(): FolioVisibility {
	const { data } = useQuery({
		queryKey: SETTINGS_QUERY_KEY,
		queryFn: () => loadSettings(),
		select: (settings) => settings.ui.folioVisibility,
	});
	return data ?? DEFAULT_FOLIO_VISIBILITY;
}
