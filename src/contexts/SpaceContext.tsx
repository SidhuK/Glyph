import {
	type ReactNode,
	createContext,
	useCallback,
	useContext,
	useEffect,
	useMemo,
	useRef,
	useState,
} from "react";
import { clearAiPanelCaches } from "../components/ai/cache";
import { clearInlineImageHydrationCache } from "../components/editor/hooks/useHydrateInlineImages";
import { extractErrorMessage } from "../lib/errorUtils";
import type { InitialSpace } from "../lib/initialSpace";
import { queryClient } from "../lib/queryClient";
import { invalidateNavigationPrefetch } from "../lib/navigationPrefetch";
import {
	loadRegisteredSpacePaths,
	removeRegisteredSpacePath,
	setCurrentSpacePath,
} from "../lib/settings";
import { invoke } from "../lib/tauri";
import { useTauriEvent } from "../lib/tauriEvents";
import { toast } from "../lib/toast";

interface SpaceContextValue {
	setError: (error: string) => void;
	spacePath: string | null;
	welcomeNotePath: string | null;
	consumeWelcomeNotePath: () => void;
	startIndexRebuild: () => Promise<void>;
	startIndexSync: () => Promise<void>;
	onOpenSpace: () => Promise<void>;
	/** Resolves to whether the space is now open. */
	onOpenSpaceAtPath: (path: string) => Promise<boolean>;
	onCreateSpace: () => Promise<void>;
	closeSpace: () => Promise<void>;
}

const SpaceContext = createContext<SpaceContextValue | null>(null);
const IsIndexingContext = createContext(false);

function normalizeSpacePaths(paths: readonly string[], currentSpacePath: string | null): string[] {
	const out: string[] = [];
	const seen = new Set<string>();
	const pushUnique = (value: string | null) => {
		if (!value) return;
		if (seen.has(value)) return;
		seen.add(value);
		out.push(value);
	};
	for (const value of paths) pushUnique(value);
	const normalized = out.slice(-20);
	const current = currentSpacePath;
	if (!current || normalized.includes(current)) return normalized;
	if (normalized.length === 20) normalized.shift();
	normalized.push(current);
	return normalized;
}

// Space-level errors surface as top toasts; there is no persistent error state.
function setError(message: string) {
	if (message) toast.error(message, { id: "glyph-space-error" });
}

async function selectSpaceFolder(): Promise<string | null> {
	const { open } = await import("@tauri-apps/plugin-dialog");
	const selection = await open({
		title: "Select a space folder",
		directory: true,
		multiple: false,
	});
	if (!selection) return null;
	return Array.isArray(selection) ? (selection[0] ?? null) : selection;
}

export function SpaceProvider({
	children,
	initialSpace,
}: {
	children: ReactNode;
	initialSpace: InitialSpace;
}) {
	const [spacePath, setSpacePath] = useState(initialSpace.spacePath);
	const [welcomeNotePath, setWelcomeNotePath] = useState(initialSpace.welcomeNotePath);
	const [spacePaths, setSpacePaths] = useState(() =>
		normalizeSpacePaths(initialSpace.recentSpaces, initialSpace.spacePath),
	);
	const [isIndexing, setIsIndexing] = useState(false);
	const isOpeningSpaceRef = useRef(false);
	const currentSpacePathRef = useRef<string | null>(spacePath);
	const registryRefreshIdRef = useRef(0);
	const indexSyncRef = useRef<{
		spacePath: string;
		promise: Promise<void>;
	} | null>(null);
	currentSpacePathRef.current = spacePath;
	useEffect(() => {
		if (!spacePath) indexSyncRef.current = null;
	}, [spacePath]);

	const syncRecentSpacesMenu = useCallback((spaces: string[]) => {
		void invoke("set_recent_spaces_menu", {
			recent_spaces: spaces,
		}).catch((error) => {
			console.warn("Failed to sync native recent spaces menu", error);
		});
	}, []);

	useEffect(() => {
		syncRecentSpacesMenu(spacePaths.filter((path) => path !== spacePath).slice(0, 20));
	}, [spacePaths, spacePath, syncRecentSpacesMenu]);

	const refreshSpaceRegistry = useCallback(
		async ({ currentSpacePath }: { currentSpacePath?: string | null } = {}) => {
			const refreshId = ++registryRefreshIdRef.current;
			const registeredPaths = await loadRegisteredSpacePaths();
			if (refreshId !== registryRefreshIdRef.current) return;
			const activePath =
				currentSpacePath === undefined ? currentSpacePathRef.current : currentSpacePath;
			setSpacePaths(normalizeSpacePaths(registeredPaths, activePath));
		},
		[],
	);

	useTauriEvent("space:registry_updated", () => {
		void refreshSpaceRegistry().catch((error) => {
			console.warn("Failed to refresh the space registry", error);
		});
	});

	const startIndexRebuild = useCallback(async (): Promise<void> => {
		setIsIndexing(true);
		try {
			await invoke("index_rebuild");
			await queryClient.invalidateQueries({ queryKey: ["navigation"] });
		} finally {
			setIsIndexing(false);
		}
	}, []);

	const startIndexSync = useCallback((): Promise<void> => {
		const currentSpacePath = currentSpacePathRef.current;
		if (!currentSpacePath) return Promise.resolve();
		if (indexSyncRef.current?.spacePath === currentSpacePath) {
			return indexSyncRef.current.promise;
		}

		setIsIndexing(true);
		const promise = invoke("index_sync")
			.then(({ indexed }) =>
				indexed > 0 ? queryClient.invalidateQueries({ queryKey: ["navigation"] }) : undefined,
			)
			.catch(() => {
				/* the index is derived and will retry on the next open */
			})
			.finally(() => {
				if (indexSyncRef.current?.promise === promise) {
					indexSyncRef.current = null;
				}
				if (
					currentSpacePathRef.current === currentSpacePath ||
					currentSpacePathRef.current === null
				) {
					setIsIndexing(false);
				}
			});
		indexSyncRef.current = { spacePath: currentSpacePath, promise };
		return promise;
	}, []);

	const applySpaceSelection = useCallback(
		async (path: string, mode: "open" | "create"): Promise<boolean> => {
			if (isOpeningSpaceRef.current) return false;
			isOpeningSpaceRef.current = true;
			try {
				if (path === currentSpacePathRef.current) return true;
				const spaceInfo =
					mode === "create"
						? await invoke("space_create", { path })
						: await invoke("space_open", { path });
				clearAiPanelCaches();
				clearInlineImageHydrationCache();
				invalidateNavigationPrefetch();
				setSpacePath(spaceInfo.root);
				setWelcomeNotePath(spaceInfo.welcome_note_path ?? null);
				setSpacePaths((prev) => normalizeSpacePaths(prev, spaceInfo.root));
				try {
					await setCurrentSpacePath(spaceInfo.root);
					await refreshSpaceRegistry({ currentSpacePath: spaceInfo.root });
				} catch (err) {
					setError(extractErrorMessage(err));
				}
				return true;
			} catch (err) {
				setError(extractErrorMessage(err));
				return false;
			} finally {
				isOpeningSpaceRef.current = false;
			}
		},
		[refreshSpaceRegistry],
	);

	const closeSpace = useCallback(async () => {
		const closingSpacePath = currentSpacePathRef.current;
		try {
			await invoke("space_close");
			clearAiPanelCaches();
			clearInlineImageHydrationCache();
			invalidateNavigationPrefetch();
			setSpacePath(null);
			setWelcomeNotePath(null);
			if (closingSpacePath) {
				await removeRegisteredSpacePath({ path: closingSpacePath });
				await refreshSpaceRegistry({ currentSpacePath: null });
			}
		} catch (err) {
			setError(extractErrorMessage(err));
		}
	}, [refreshSpaceRegistry]);

	const consumeWelcomeNotePath = useCallback(() => {
		setWelcomeNotePath(null);
	}, []);

	const onOpenSpace = useCallback(async () => {
		const path = await selectSpaceFolder();
		if (path) await applySpaceSelection(path, "open");
	}, [applySpaceSelection]);

	const onOpenSpaceAtPath = useCallback(
		async (path: string) => applySpaceSelection(path, "open"),
		[applySpaceSelection],
	);

	const onCreateSpace = useCallback(async () => {
		const path = await selectSpaceFolder();
		if (path) await applySpaceSelection(path, "create");
	}, [applySpaceSelection]);

	const value = useMemo<SpaceContextValue>(
		() => ({
			setError,
			spacePath,
			welcomeNotePath,
			consumeWelcomeNotePath,
			startIndexRebuild,
			startIndexSync,
			onOpenSpace,
			onOpenSpaceAtPath,
			onCreateSpace,
			closeSpace,
		}),
		[
			spacePath,
			welcomeNotePath,
			consumeWelcomeNotePath,
			startIndexRebuild,
			startIndexSync,
			onOpenSpace,
			onOpenSpaceAtPath,
			onCreateSpace,
			closeSpace,
		],
	);

	return (
		<SpaceContext.Provider value={value}>
			<IsIndexingContext.Provider value={isIndexing}>{children}</IsIndexingContext.Provider>
		</SpaceContext.Provider>
	);
}

export function useIsIndexing(): boolean {
	return useContext(IsIndexingContext);
}

export function useSpace(): SpaceContextValue {
	const ctx = useContext(SpaceContext);
	if (!ctx) throw new Error("useSpace must be used within SpaceProvider");
	return ctx;
}
