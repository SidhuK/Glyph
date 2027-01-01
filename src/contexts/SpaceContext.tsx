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
import { recordOnboardingCompleted } from "../lib/onboardingState";
import { selectSpaceFolder } from "../lib/selectSpaceFolder";
import {
	loadRegisteredSpacePaths,
	removeRegisteredSpacePath,
	setCurrentSpacePath,
} from "../lib/settings";
import { TauriInvokeError, invoke } from "../lib/tauri";
import { useTauriEvent } from "../lib/tauriEvents";
import { toast } from "../lib/toast";
import { warnAboutUnreadableNotes } from "../lib/unreadableNotes";

export type SpaceOpenRequest =
	| { readonly mode: "open" | "create"; readonly path: string }
	| { readonly mode: "createNamed"; readonly name: string };

type SpaceOpenFailureReason = "busy" | "nameTaken" | "nameInvalid" | "accessDenied" | "failed";

export interface SpaceOpenFailure {
	readonly ok: false;
	readonly reason: SpaceOpenFailureReason;
	readonly message: string;
}

export type SpaceOpenResult = { readonly ok: true; readonly path: string } | SpaceOpenFailure;

const SPACE_FOLDER_PICKER_TITLE = "Select a space folder";

const NAMED_SPACE_FAILURE_REASONS = new Map<unknown, SpaceOpenFailureReason>([
	["name_taken", "nameTaken"],
	["name_invalid", "nameInvalid"],
	["access_denied", "accessDenied"],
]);

interface SpaceContextValue {
	setError: (error: string) => void;
	spacePath: string | null;
	welcomeNotePath: string | null;
	consumeWelcomeNotePath: () => void;
	startIndexRebuild: () => Promise<void>;
	startIndexSync: () => Promise<void>;
	openSpace: (request: SpaceOpenRequest) => Promise<SpaceOpenResult>;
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

function requestSpace(request: SpaceOpenRequest) {
	switch (request.mode) {
		case "open":
			return invoke("space_open", { path: request.path });
		case "create":
			return invoke("space_create", { path: request.path });
		case "createNamed":
			return invoke("space_create_named", { name: request.name });
	}
}

function spaceOpenFailure(error: unknown): SpaceOpenFailure {
	const raw = error instanceof TauriInvokeError ? error.raw : null;
	const code = typeof raw === "object" && raw !== null && "code" in raw ? raw.code : null;
	return {
		ok: false,
		reason: NAMED_SPACE_FAILURE_REASONS.get(code) ?? "failed",
		message: extractErrorMessage(error),
	};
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
			.then(({ indexed, unreadable }) => {
				if (currentSpacePathRef.current === currentSpacePath) {
					warnAboutUnreadableNotes(unreadable);
				}
				return indexed > 0
					? queryClient.invalidateQueries({ queryKey: ["navigation"] })
					: undefined;
			})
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

	const openSpace = useCallback(
		async (request: SpaceOpenRequest): Promise<SpaceOpenResult> => {
			if (isOpeningSpaceRef.current) return { ok: false, reason: "busy", message: "" };
			isOpeningSpaceRef.current = true;
			try {
				if (request.mode !== "createNamed" && request.path === currentSpacePathRef.current) {
					return { ok: true, path: request.path };
				}
				const spaceInfo = await requestSpace(request);
				clearAiPanelCaches();
				clearInlineImageHydrationCache();
				invalidateNavigationPrefetch();
				setSpacePath(spaceInfo.root);
				setWelcomeNotePath(spaceInfo.welcome_note_path ?? null);
				setSpacePaths((prev) => normalizeSpacePaths(prev, spaceInfo.root));
				void recordOnboardingCompleted().catch((error: unknown) => {
					console.warn("Failed to record that onboarding is complete", error);
				});
				try {
					await setCurrentSpacePath(spaceInfo.root);
					await refreshSpaceRegistry({ currentSpacePath: spaceInfo.root });
				} catch (err) {
					setError(extractErrorMessage(err));
				}
				return { ok: true, path: spaceInfo.root };
			} catch (err) {
				return spaceOpenFailure(err);
			} finally {
				isOpeningSpaceRef.current = false;
			}
		},
		[refreshSpaceRegistry],
	);

	const openSpaceOrShowError = useCallback(
		async (request: SpaceOpenRequest): Promise<boolean> => {
			const result = await openSpace(request);
			if (!result.ok) setError(result.message);
			return result.ok;
		},
		[openSpace],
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
		const path = await selectSpaceFolder(SPACE_FOLDER_PICKER_TITLE);
		if (path) await openSpaceOrShowError({ mode: "open", path });
	}, [openSpaceOrShowError]);

	const onOpenSpaceAtPath = useCallback(
		async (path: string) => openSpaceOrShowError({ mode: "open", path }),
		[openSpaceOrShowError],
	);

	const onCreateSpace = useCallback(async () => {
		const path = await selectSpaceFolder(SPACE_FOLDER_PICKER_TITLE);
		if (path) await openSpaceOrShowError({ mode: "create", path });
	}, [openSpaceOrShowError]);

	const value = useMemo<SpaceContextValue>(
		() => ({
			setError,
			spacePath,
			welcomeNotePath,
			consumeWelcomeNotePath,
			startIndexRebuild,
			startIndexSync,
			openSpace,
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
			openSpace,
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
