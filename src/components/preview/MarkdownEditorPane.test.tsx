// @vitest-environment jsdom

import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { type ComponentProps, type ReactNode, act } from "react";
import { type Root, createRoot } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vite-plus/test";
import { MarkdownEditorPane as Pane } from "./MarkdownEditorPane";

const queryClient = new QueryClient();

function MarkdownEditorPane(props: ComponentProps<typeof Pane>) {
	return (
		<QueryClientProvider client={queryClient}>
			<Pane {...props} />
		</QueryClientProvider>
	);
}

const { noteInlineEditorMock, localNoteConnectionsDialogMock, invokeMock } = vi.hoisted(() => ({
	noteInlineEditorMock: vi.fn(),
	localNoteConnectionsDialogMock: vi.fn(),
	invokeMock: vi.fn(),
}));

// React 19 expects tests to opt into act-aware scheduling.
(
	globalThis as typeof globalThis & {
		IS_REACT_ACT_ENVIRONMENT?: boolean;
	}
).IS_REACT_ACT_ENVIRONMENT = true;

vi.mock("react-i18next", () => ({
	useTranslation: () => ({
		t: (key: string, options?: { defaultValue?: string }) => {
			const labels: Record<string, string> = {
				"mode.label": "Editor mode",
				"mode.raw": "Raw",
				"mode.rich": "Rich",
				"mode.preview": "Preview",
				"toolbar.info": "Info",
			};
			return labels[key] ?? options?.defaultValue ?? key;
		},
	}),
}));

vi.mock("../../hooks/useNoteArchive", () => ({
	useArchivedPaths: () => ({ data: new Set<string>() }),
	useNoteArchive: () => ({ enabled: false, isPending: false, setArchived: vi.fn() }),
}));

vi.mock("../../hooks/useShortcutBindings", () => ({
	useShortcutBindings: () => ({ getBinding: () => null }),
}));

vi.mock("../../contexts", () => ({
	useAISidebarContext: () => ({
		aiEnabled: false,
		aiPanelOpen: false,
		setAiPanelOpen: vi.fn(),
	}),
	useEditorRegistration: () => {},
	useGitSyncContext: () => ({ status: null }),
	useSpace: () => ({ spacePath: "/spaces/test" }),
	useUILayoutContext: () => ({
		showToc: false,
	}),
}));

vi.mock("../../lib/tauri", () => ({
	invoke: invokeMock,
}));

vi.mock("../../lib/tauriEvents", () => ({
	useTauriEvent: () => {},
}));

vi.mock("../editor/NoteInlineEditor", async () => {
	const { useLayoutEffect, useRef } = await import("react");
	return {
		NoteInlineEditor: ({
			onChange,
			onFlushPendingEditsReady,
			mode,
			pasteMarkdownBehavior,
		}: {
			onChange: (nextText: string) => void;
			onFlushPendingEditsReady?: (flush: (() => void) | null) => void;
			mode: "plain" | "rich" | "preview";
			pasteMarkdownBehavior?: "plain-text" | "smart-markdown";
		}) => {
			const bufferedTextRef = useRef<string | null>(null);
			const flushBufferedText = () => {
				const bufferedText = bufferedTextRef.current;
				bufferedTextRef.current = null;
				if (bufferedText !== null) onChange(bufferedText);
			};
			useLayoutEffect(() => {
				onFlushPendingEditsReady?.(flushBufferedText);
				return () => {
					flushBufferedText();
					onFlushPendingEditsReady?.(null);
				};
			});
			return (
				<>
					<button
						type="button"
						onClick={() => onChange("latest typed text")}
						data-paste-markdown-behavior={pasteMarkdownBehavior}
						data-mode={mode}
						ref={() => {
							noteInlineEditorMock({
								mode,
								pasteMarkdownBehavior,
							});
						}}
					>
						Type latest text
					</button>
					<button
						type="button"
						onClick={() => {
							bufferedTextRef.current = "buffered typed text";
						}}
					>
						Type without syncing
					</button>
				</>
			);
		},
	};
});

vi.mock("../editor/rollover/DailyNoteRollover", () => ({
	DailyNoteRollover: ({ children }: { children: (actions: null) => ReactNode }) => children(null),
}));

vi.mock("../editor/FloatingTOC", () => ({
	FloatingTOC: () => null,
}));

vi.mock("../connections/LocalNoteConnectionsDialog", () => ({
	LocalNoteConnectionsDialog: ({
		open,
		noteId,
		connectionsRefreshKey,
	}: {
		open: boolean;
		onOpenChange: (open: boolean) => void;
		noteId: string;
		connectionsRefreshKey?: number;
	}) => {
		localNoteConnectionsDialogMock({ open, noteId, connectionsRefreshKey });
		return open ? <div data-testid="local-note-connections">Local connections</div> : null;
	},
}));

vi.mock("./infoSidebar/NotesInfoSidebar", () => ({
	NotesInfoSidebar: ({ open }: { open: boolean }) =>
		open ? <div data-testid="notes-info-sidebar">Info</div> : null,
}));

vi.mock("./useUnlinkedMentions", () => ({
	useUnlinkedMentions: () => ({
		mentions: [],
		isLoading: false,
		isLinking: false,
		linkedCount: 0,
		skippedCount: 0,
		error: null,
		linkMention: vi.fn(),
		linkAll: vi.fn(),
	}),
}));

vi.mock("@hugeicons/react", () => ({
	HugeiconsIcon: () => null,
}));

describe("MarkdownEditorPane", () => {
	let container: HTMLDivElement;
	let root: Root;

	type ReadTextArgs = { path: string };
	type WriteTextArgs = {
		path: string;
		text: string;
		base_mtime_ms?: number | null;
	};

	function mockInvoke(
		...args:
			| [command: "space_read_text", params: ReadTextArgs]
			| [command: "space_write_text", params: WriteTextArgs]
			| [command: "backlinks", params: { note_id: string }]
			| [command: "note_relationships", params: { note_id: string }]
			| [command: "note_frontmatter_parse_properties", params: { frontmatter?: string | null }]
			| [command: "databases_preview_context", params: { note_path: string }]
	) {
		const [command, params] = args;
		if (command === "space_write_text") {
			return Promise.resolve({
				etag: `${params.path}-saved`,
				mtime_ms: 2,
			});
		}
		if (command === "space_read_text") {
			return Promise.resolve(makeDoc(params.path, "", 1));
		}
		if (command === "databases_preview_context") {
			return Promise.resolve({
				note_path: params.note_path,
				title: "Note",
				markdown: "",
				created: "2026-04-23T10:00:00.000Z",
				updated: "2026-04-23T10:00:00.000Z",
				word_count: 0,
				character_count: 0,
				line_count: 1,
				reading_time_minutes: 1,
				backlinks: [],
			});
		}
		if (command === "backlinks") {
			return Promise.resolve([]);
		}
		if (command === "note_relationships") {
			return Promise.resolve([]);
		}
		if (command === "note_frontmatter_parse_properties") {
			return Promise.resolve([]);
		}
		throw new Error(`Unexpected command: ${command satisfies never}`);
	}

	const makeDoc = (relPath: string, text: string, mtimeMs = 1) => ({
		rel_path: relPath,
		text,
		etag: `${relPath}-etag-${mtimeMs}`,
		mtime_ms: mtimeMs,
	});

	beforeEach(() => {
		vi.useFakeTimers();
		globalThis.ResizeObserver = class {
			disconnect() {}
			observe() {}
			unobserve() {}
		} as typeof ResizeObserver;
		invokeMock.mockReset();
		invokeMock.mockImplementation(mockInvoke);
		noteInlineEditorMock.mockReset();
		localNoteConnectionsDialogMock.mockReset();

		container = document.createElement("div");
		document.body.appendChild(container);
		root = createRoot(container);
	});

	afterEach(() => {
		act(() => {
			root.unmount();
		});
		container.remove();
		vi.useRealTimers();
	});

	it("flushes the latest note snapshot when switching away quickly", async () => {
		await act(async () => {
			root.render(
				<MarkdownEditorPane
					relPath="notes/first.md"
					initialDoc={makeDoc("notes/first.md", "initial text")}
				/>,
			);
		});

		const changeButton = Array.from(container.querySelectorAll("button")).find((button) =>
			button.textContent?.includes("Type latest text"),
		);
		expect(changeButton).not.toBeNull();

		await act(async () => {
			changeButton?.dispatchEvent(new MouseEvent("click", { bubbles: true }));
		});

		await act(async () => {
			root.render(
				<MarkdownEditorPane
					relPath="notes/second.md"
					initialDoc={makeDoc("notes/second.md", "other note")}
				/>,
			);
		});

		expect(invokeMock).toHaveBeenCalledWith("space_write_text", {
			path: "notes/first.md",
			text: "latest typed text",
			base_mtime_ms: 1,
		});
	});

	it("saves an edit the editor still buffers when the pane closes", async () => {
		await act(async () => {
			root.render(
				<MarkdownEditorPane
					relPath="notes/closing.md"
					initialDoc={makeDoc("notes/closing.md", "initial text")}
				/>,
			);
		});

		const typeButton = Array.from(container.querySelectorAll("button")).find((button) =>
			button.textContent?.includes("Type without syncing"),
		);
		expect(typeButton).not.toBeNull();
		await act(async () => {
			typeButton?.dispatchEvent(new MouseEvent("click", { bubbles: true }));
		});

		await act(async () => {
			root.render(<div />);
		});

		expect(invokeMock).toHaveBeenCalledWith("space_write_text", {
			path: "notes/closing.md",
			text: "buffered typed text",
			base_mtime_ms: 1,
		});
	});

	it("keeps newer typed text when the initialDoc cache refreshes mid-session", async () => {
		// Regression test for issue #399: autosave and file-tree refreshes hand
		// the pane a new `initialDoc` object for the same note. That must not
		// reset the session, or text typed since the last save is rolled back
		// and silently lost.
		await act(async () => {
			root.render(
				<MarkdownEditorPane
					relPath="notes/race.md"
					initialDoc={makeDoc("notes/race.md", "initial text")}
				/>,
			);
		});

		const changeButton = Array.from(container.querySelectorAll("button")).find((button) =>
			button.textContent?.includes("Type latest text"),
		);
		expect(changeButton).not.toBeNull();
		await act(async () => {
			changeButton?.dispatchEvent(new MouseEvent("click", { bubbles: true }));
		});

		// Same note, new cache object with the pre-edit text (as after a save).
		await act(async () => {
			root.render(
				<MarkdownEditorPane
					relPath="notes/race.md"
					initialDoc={makeDoc("notes/race.md", "initial text", 1)}
				/>,
			);
		});

		await act(async () => {
			vi.advanceTimersByTime(900);
		});

		expect(invokeMock).toHaveBeenCalledWith("space_write_text", {
			path: "notes/race.md",
			text: "latest typed text",
			base_mtime_ms: 1,
		});
	});

	it("switches editor mode from the top toggle", async () => {
		await act(async () => {
			root.render(
				<MarkdownEditorPane
					relPath="notes/mode.md"
					initialDoc={makeDoc("notes/mode.md", "seed text")}
				/>,
			);
		});

		const rawButton = container.querySelector('button[aria-label="Raw"]');
		expect(rawButton).not.toBeNull();

		await act(async () => {
			rawButton?.dispatchEvent(new MouseEvent("click", { bubbles: true }));
		});

		expect(noteInlineEditorMock).toHaveBeenLastCalledWith({
			mode: "plain",
			pasteMarkdownBehavior: "smart-markdown",
		});
	});
});
