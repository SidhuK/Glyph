import { type UnlistenFn, listen } from "@tauri-apps/api/event";
import { useEffect, useLayoutEffect, useRef } from "react";
import type { DeeplinkErrorPayload, DeeplinkEvent } from "./deeplink";
import type { SettingsUpdatedPayload } from "./settings/model";

type TauriEventMap = {
	"menu:app_command": { command_id: string };
	"menu:open_recent_space": { path: string };
	"app:open_note": { path: string };
	"app:open_collection": { id: string };
	"quick-search:shown": undefined;
	"deeplink:action": DeeplinkEvent;
	"deeplink:error": DeeplinkErrorPayload;
	"external-markdown:close_requested": undefined;
	"git_sync:status": import("./tauri").GitSyncStatus;
	"ai:chunk": { job_id: string; delta: string };
	"ai:status": { job_id: string; status: string; detail?: string };
	"ai:done": { job_id: string; cancelled: boolean };
	"ai:error": { job_id: string; message: string };
	"ai:profiles-updated": undefined;
	"codex:chunk": { job_id: string; delta: string };
	"codex:status": { job_id: string; status: string; detail?: string };
	"codex:done": { job_id: string; cancelled: boolean };
	"codex:error": { job_id: string; message: string };
	"codex:tool": {
		job_id: string;
		tool: string;
		phase: string;
		at_ms?: number;
		call_id?: string;
		payload?: unknown;
		error?: string;
	};
	"ai:tool": {
		job_id: string;
		tool: string;
		phase: string;
		at_ms?: number;
		call_id?: string;
		payload?: unknown;
		error?: string;
	};
	"space:fs_changed": import("./spaceChange").SpaceChange;
	"space:registry_updated": undefined;
	"index:progress": import("./tauri").IndexProgress;
	"settings:updated": SettingsUpdatedPayload;
};

type TauriEventHandler<K extends keyof TauriEventMap> = TauriEventMap[K] extends undefined
	? () => void
	: (payload: TauriEventMap[K]) => void;

type PayloadListener = (payload: unknown) => void;

interface SharedEventSource {
	listeners: Set<PayloadListener>;
	stop: Promise<UnlistenFn>;
}

const sharedEventSources = new Map<string, SharedEventSource>();

async function listenForAll(event: string, listeners: Set<PayloadListener>): Promise<UnlistenFn> {
	return listen<unknown>(event, (evt) => {
		for (const listener of Array.from(listeners)) {
			try {
				listener(evt.payload);
			} catch (error) {
				console.error(`Listener for ${event} failed`, error);
			}
		}
	});
}

function sharedEventSource(event: string): SharedEventSource {
	const existing = sharedEventSources.get(event);
	if (existing) return existing;
	const listeners = new Set<PayloadListener>();
	const source: SharedEventSource = { listeners, stop: listenForAll(event, listeners) };
	sharedEventSources.set(event, source);
	source.stop.catch(() => {
		if (sharedEventSources.get(event) === source) sharedEventSources.delete(event);
	});
	return source;
}

if (import.meta.hot) {
	import.meta.hot.dispose(() => {
		for (const source of sharedEventSources.values()) {
			void source.stop.then(runUnlisten).catch(() => {});
		}
		sharedEventSources.clear();
	});
}

function runUnlisten(unlisten: (() => void) | null): void {
	if (!unlisten) return;

	try {
		const result = unlisten() as unknown;
		void Promise.resolve(result).catch(() => {
			// Tauri may already have cleaned up the listener during window teardown.
		});
	} catch {
		// Ignore teardown races from Tauri listener cleanup.
	}
}

export async function listenTauriEvent<K extends keyof TauriEventMap>(
	event: K,
	handler: TauriEventHandler<K>,
): Promise<() => void> {
	const source = sharedEventSource(event);
	const listener: PayloadListener = (value) => {
		const payload = value as TauriEventMap[K];
		if (payload === undefined) {
			(handler as () => void)();
			return;
		}
		(handler as (value: TauriEventMap[K]) => void)(payload);
	};
	source.listeners.add(listener);
	try {
		await source.stop;
	} catch (error) {
		source.listeners.delete(listener);
		throw error;
	}
	return () => {
		source.listeners.delete(listener);
	};
}

export function useTauriEvent<K extends keyof TauriEventMap>(
	event: K,
	handler: TauriEventHandler<K>,
	onListening?: () => (() => void) | undefined,
): void {
	const handlerRef = useRef(handler);
	const onListeningRef = useRef(onListening);

	useLayoutEffect(() => {
		handlerRef.current = handler;
		onListeningRef.current = onListening;
	}, [handler, onListening]);

	useEffect(() => {
		let active = true;
		let onListeningCleanup: (() => void) | null = null;
		const source = sharedEventSource(event);
		const listener: PayloadListener = (value) => {
			const payload = value as TauriEventMap[K];
			if (payload === undefined) {
				(handlerRef.current as () => void)();
				return;
			}
			(handlerRef.current as (value: TauriEventMap[K]) => void)(payload);
		};
		source.listeners.add(listener);
		void source.stop.then(
			() => {
				if (active) onListeningCleanup = onListeningRef.current?.() ?? null;
			},
			(error: unknown) => {
				console.error(`Failed to listen for ${event}`, error);
			},
		);

		return () => {
			active = false;
			source.listeners.delete(listener);
			runUnlisten(onListeningCleanup);
			onListeningCleanup = null;
		};
	}, [event]);
}
