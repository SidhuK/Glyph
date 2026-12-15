import { queryOptions } from "@tanstack/react-query";
import { isMarkdownPath, isWorkspaceDocumentPath, normalizeRelPath } from "../utils/path";
import { ACTIVITY_TIMELINE_TAB_ID } from "./activityTimeline";
import { noteDocumentQueryOptions } from "./navigationPrefetch";
import { queryClient } from "./queryClient";
import { getSettingsStore, saveSettingsStore } from "./settingsStore";
import { invoke } from "./tauri";
import {
	MAX_SPLIT_RATIO,
	MIN_SPLIT_RATIO,
	PRIMARY_EDITOR_PANE_ID,
	type SplitEditorNode,
	paneIdsInLayout,
} from "./splitEditor";

const LEGACY_ALL_DOCS_TAB_ID = "__glyph_all_docs__";
const LEGACY_PINNED_DOCS_TAB_ID = "__glyph_pinned_docs__";

function normalizeSpecialTabTarget(target: string): string | null {
	if (target === LEGACY_PINNED_DOCS_TAB_ID) return null;
	return target === LEGACY_ALL_DOCS_TAB_ID ? ACTIVITY_TIMELINE_TAB_ID : target;
}

const WORKSPACE_SESSION_BY_SPACE_KEY = "workspace.sessionBySpace";

export interface WorkspaceSessionTabSnapshot {
	kind: "file" | "special";
	target: string;
	paneId: string;
	isPinned: boolean;
}

export interface WorkspaceSessionSnapshot {
	version: 1;
	savedAt: number;
	tabs: WorkspaceSessionTabSnapshot[];
	activeTabTarget: string | null;
	activeTabTargetByPane: Record<string, string | null>;
	focusedPaneId: string | null;
	splitLayout: SplitEditorNode | null;
}

function isRecord(value: unknown): value is Record<string, unknown> {
	return typeof value === "object" && value !== null && !Array.isArray(value);
}

function normalizeWorkspaceSessionTab(
	value: unknown,
	seenTargets: Set<string>,
): WorkspaceSessionTabSnapshot | null {
	if (!isRecord(value)) return null;
	if (value.kind !== "file" && value.kind !== "special") return null;
	if (typeof value.target !== "string") return null;

	const paneId =
		typeof value.paneId === "string" && value.paneId.trim()
			? value.paneId.trim()
			: PRIMARY_EDITOR_PANE_ID;

	if (value.kind === "file") {
		const target = normalizeRelPath(value.target);
		if (!isWorkspaceDocumentPath(target)) return null;
		const key = `file\0${target}`;
		const paneKey = `${paneId}\0${target}`;
		if (seenTargets.has(key) || seenTargets.has(paneKey)) return null;
		seenTargets.add(key);
		seenTargets.add(paneKey);
		return { kind: "file", target, paneId, isPinned: value.isPinned === true };
	}

	const target = normalizeSpecialTabTarget(value.target.trim());
	if (!target || target.length > 120) return null;
	const key = `${paneId}\0${target}`;
	if (seenTargets.has(key)) return null;
	seenTargets.add(key);
	return { kind: "special", target, paneId, isPinned: value.isPinned === true };
}

function normalizeSplitEditorNode(
	value: unknown,
	paneIds: Set<string>,
	splitIds: Set<string>,
	depth = 0,
): SplitEditorNode | null {
	if (!isRecord(value) || depth > 12) return null;
	if (value.type === "pane") {
		if (typeof value.paneId !== "string" || !value.paneId.trim()) return null;
		const paneId = value.paneId.trim();
		if (paneIds.has(paneId)) return null;
		paneIds.add(paneId);
		return { type: "pane", paneId };
	}
	if (
		value.type !== "split" ||
		typeof value.id !== "string" ||
		(value.direction !== "horizontal" && value.direction !== "vertical") ||
		typeof value.ratio !== "number" ||
		!Number.isFinite(value.ratio)
	) {
		return null;
	}
	const id = value.id.trim();
	if (!id || splitIds.has(id)) return null;
	splitIds.add(id);
	const first = normalizeSplitEditorNode(value.first, paneIds, splitIds, depth + 1);
	const second = normalizeSplitEditorNode(value.second, paneIds, splitIds, depth + 1);
	if (!first || !second) return null;
	return {
		type: "split",
		id,
		direction: value.direction,
		ratio: Math.min(MAX_SPLIT_RATIO, Math.max(MIN_SPLIT_RATIO, value.ratio)),
		first,
		second,
	};
}

function normalizeWorkspaceSessionSnapshot(value: unknown): WorkspaceSessionSnapshot | null {
	if (!isRecord(value) || value.version !== 1 || !Array.isArray(value.tabs)) {
		return null;
	}
	const seenTargets = new Set<string>();
	const tabs = value.tabs
		.map((tab) => normalizeWorkspaceSessionTab(tab, seenTargets))
		.filter((tab): tab is WorkspaceSessionTabSnapshot => tab !== null);
	const requestedActiveTarget =
		typeof value.activeTabTarget === "string"
			? normalizeSpecialTabTarget(value.activeTabTarget)
			: null;
	const activeTabTarget =
		requestedActiveTarget && tabs.some((tab) => tab.target === requestedActiveTarget)
			? requestedActiveTarget
			: null;
	const splitLayout = normalizeSplitEditorNode(value.splitLayout, new Set(), new Set());
	const layoutPaneIds = new Set(
		splitLayout ? paneIdsInLayout(splitLayout) : [PRIMARY_EDITOR_PANE_ID],
	);
	const activeTabTargetByPane: Record<string, string | null> = {};
	const rawActiveTargets = isRecord(value.activeTabTargetByPane) ? value.activeTabTargetByPane : {};
	for (const paneId of layoutPaneIds) {
		const target =
			typeof rawActiveTargets[paneId] === "string"
				? normalizeSpecialTabTarget(rawActiveTargets[paneId])
				: null;
		activeTabTargetByPane[paneId] =
			target && tabs.some((tab) => tab.paneId === paneId && tab.target === target) ? target : null;
	}
	const focusedPaneId =
		typeof value.focusedPaneId === "string" && layoutPaneIds.has(value.focusedPaneId)
			? value.focusedPaneId
			: null;
	const savedAt =
		typeof value.savedAt === "number" && Number.isFinite(value.savedAt)
			? Math.floor(value.savedAt)
			: 0;
	return {
		version: 1,
		savedAt,
		tabs,
		activeTabTarget,
		activeTabTargetByPane,
		focusedPaneId,
		splitLayout,
	};
}

function normalizeWorkspaceSessionMap(value: unknown): Record<string, WorkspaceSessionSnapshot> {
	if (!isRecord(value)) return {};
	const out: Record<string, WorkspaceSessionSnapshot> = {};
	for (const [spacePath, snapshot] of Object.entries(value)) {
		const key = spacePath.trim();
		if (!key) continue;
		const normalized = normalizeWorkspaceSessionSnapshot(snapshot);
		if (normalized) out[key] = normalized;
	}
	return out;
}

export async function loadWorkspaceSessionSnapshot(
	spacePath: string,
): Promise<WorkspaceSessionSnapshot | null> {
	const store = await getSettingsStore();
	const sessionBySpace = normalizeWorkspaceSessionMap(
		await store.get<unknown>(WORKSPACE_SESSION_BY_SPACE_KEY),
	);
	return sessionBySpace[spacePath] ?? null;
}

export interface RestorableWorkspaceSession {
	snapshot: WorkspaceSessionSnapshot;
	tabs: WorkspaceSessionTabSnapshot[];
}

async function existingSessionTabs(
	tabs: WorkspaceSessionTabSnapshot[],
): Promise<WorkspaceSessionTabSnapshot[]> {
	const fileTargets = tabs.filter((tab) => tab.kind === "file").map((tab) => tab.target);
	if (!fileTargets.length) return tabs;

	const existingTargets = new Set(await invoke("space_existing_files", { paths: fileTargets }));
	return tabs.filter((tab) => tab.kind === "special" || existingTargets.has(tab.target));
}

async function loadRestorableWorkspaceSession(
	spacePath: string,
	resumeLastSession: boolean,
): Promise<RestorableWorkspaceSession | null> {
	const snapshot = await loadWorkspaceSessionSnapshot(spacePath);
	if (!snapshot) return null;
	const requestedTabs = resumeLastSession
		? snapshot.tabs
		: snapshot.tabs.filter((tab) => tab.isPinned);
	if (!requestedTabs.length && !(resumeLastSession && snapshot.splitLayout)) return null;
	return { snapshot, tabs: await existingSessionTabs(requestedTabs) };
}

function restorableWorkspaceSessionQuery(spacePath: string, resumeLastSession: boolean) {
	return queryOptions({
		queryKey: ["restorable-workspace-session", spacePath, resumeLastSession],
		queryFn: () => loadRestorableWorkspaceSession(spacePath, resumeLastSession),
		networkMode: "always",
		retry: false,
	});
}

function visibleSessionNotePaths(session: RestorableWorkspaceSession): string[] {
	const restoredFiles = new Set(
		session.tabs.filter((tab) => tab.kind === "file").map((tab) => tab.target),
	);
	const visibleTargets = [
		session.snapshot.activeTabTarget,
		...Object.values(session.snapshot.activeTabTargetByPane),
	];
	return [
		...new Set(
			visibleTargets.filter(
				(target): target is string =>
					target !== null && restoredFiles.has(target) && isMarkdownPath(target),
			),
		),
	];
}

export async function prefetchRestorableWorkspaceSession(
	spacePath: string,
	resumeLastSession: boolean,
): Promise<void> {
	const session = await queryClient
		.fetchQuery(restorableWorkspaceSessionQuery(spacePath, resumeLastSession))
		.catch(() => null);
	if (!session) return;
	await Promise.all(
		visibleSessionNotePaths(session).map((path) =>
			queryClient.prefetchQuery(noteDocumentQueryOptions(path)),
		),
	);
}

export async function takeRestorableWorkspaceSession(
	spacePath: string,
	resumeLastSession: boolean,
): Promise<RestorableWorkspaceSession | null> {
	const query = restorableWorkspaceSessionQuery(spacePath, resumeLastSession);
	try {
		return await queryClient.fetchQuery(query);
	} finally {
		queryClient.removeQueries({ queryKey: query.queryKey, exact: true });
	}
}

export async function saveWorkspaceSessionSnapshot(
	spacePath: string,
	snapshot: WorkspaceSessionSnapshot,
): Promise<void> {
	const store = await getSettingsStore();
	const sessionBySpace = normalizeWorkspaceSessionMap(
		await store.get<unknown>(WORKSPACE_SESSION_BY_SPACE_KEY),
	);
	const normalized = normalizeWorkspaceSessionSnapshot(snapshot);
	if (!normalized) throw new Error("Invalid workspace session snapshot");
	sessionBySpace[spacePath] = normalized;
	await store.set(WORKSPACE_SESSION_BY_SPACE_KEY, sessionBySpace);
	await saveSettingsStore(store);
}
