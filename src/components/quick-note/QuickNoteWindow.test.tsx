// @vitest-environment jsdom

import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { act } from "react";
import { type Root, createRoot } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vite-plus/test";
import { QuickNoteWindow } from "./QuickNoteWindow";

const {
	emitToMock,
	invokeMock,
	loadSettingsMock,
	editorReadyCallbackRef,
	mockEditor,
	setEditorText,
	additionalExtensionsRef,
} = vi.hoisted(() => {
	const listeners = new Map<string, Set<() => void>>();
	let text = "";
	const mockEditor = {
		getText: () => text,
		getMarkdown: () => text,
		commands: {
			focus: vi.fn(),
			setContent: vi.fn((content: string) => {
				text = content;
				for (const callback of listeners.get("update") ?? []) {
					callback();
				}
			}),
		},
		on: vi.fn((event: string, callback: () => void) => {
			if (!listeners.has(event)) {
				listeners.set(event, new Set());
			}
			listeners.get(event)?.add(callback);
		}),
		off: vi.fn((event: string, callback: () => void) => {
			listeners.get(event)?.delete(callback);
		}),
	};

	return {
		emitToMock: vi.fn(() => Promise.resolve()),
		invokeMock: vi.fn(),
		loadSettingsMock: vi.fn(() =>
			Promise.resolve({
				quickNotes: {
					folder: "Quick Notes",
				},
			}),
		),
		editorReadyCallbackRef: {
			current: null as
				| ((editor: typeof mockEditor | null, contentRoot: HTMLElement | null) => void)
				| null,
		},
		additionalExtensionsRef: {
			current: null as unknown[] | null,
		},
		mockEditor,
		setEditorText(next: string) {
			text = next;
			for (const callback of listeners.get("update") ?? []) {
				callback();
			}
		},
	};
});

(
	globalThis as typeof globalThis & {
		IS_REACT_ACT_ENVIRONMENT?: boolean;
	}
).IS_REACT_ACT_ENVIRONMENT = true;

vi.mock("@tauri-apps/api/event", () => ({
	emitTo: emitToMock,
}));

vi.mock("../../lib/settings", () => ({
	loadSettings: loadSettingsMock,
}));

vi.mock("../../lib/tauri", () => ({
	invoke: invokeMock,
}));

vi.mock("../../lib/tauriEvents", () => ({
	useTauriEvent: () => {},
}));

vi.mock("../editor/markdown/noteWriter", () => ({
	noteMarkdown: (editor: typeof mockEditor) => editor.getMarkdown(),
}));

vi.mock("../editor/NoteInlineEditor", () => ({
	NoteInlineEditor: ({
		onChange,
		onEditorReady,
		additionalExtensions,
	}: {
		onChange: (nextMarkdown: string) => void;
		onEditorReady?: (editor: typeof mockEditor | null, contentRoot: HTMLElement | null) => void;
		additionalExtensions?: unknown[];
	}) => {
		editorReadyCallbackRef.current = onEditorReady ?? null;
		if (additionalExtensions) {
			if (
				additionalExtensionsRef.current &&
				additionalExtensionsRef.current !== additionalExtensions
			) {
				(
					globalThis as typeof globalThis & {
						__quickNoteAdditionalExtensionsChanged?: boolean;
					}
				).__quickNoteAdditionalExtensionsChanged = true;
			}
			additionalExtensionsRef.current = additionalExtensions;
		}
		return (
			<div>
				<textarea
					aria-label="Quick note editor"
					onChange={(event) => {
						setEditorText(event.target.value);
						onChange(event.target.value);
					}}
				/>
			</div>
		);
	},
}));

vi.mock("./QuickNoteTargetBreadcrumbs", () => ({
	QUICK_NOTE_TARGET_VALUE: "__quick-note-today__",
	QuickNoteTargetBreadcrumbs: () => null,
}));

vi.mock("./QuickNoteTargetSummary", () => ({
	QUICK_NOTE_TARGET_SUMMARY_KEY: "quick-note-target-summary",
	QuickNoteDestination: () => null,
	QuickNoteModeControl: () => null,
	QuickNoteKindControl: ({ onChange }: { onChange: (kind: "note" | "task") => void }) => (
		<button type="button" onClick={() => onChange("task")}>
			Task tab
		</button>
	),
}));

vi.mock("./useQuickNoteWindowFrame", () => ({
	useQuickNoteWindowFrame: () => ({ windowFocused: true }),
}));

vi.mock("../Icons", () => ({
	FileText: () => null,
	Save: () => null,
}));

vi.mock("@hugeicons/react", () => ({
	HugeiconsIcon: () => null,
}));

describe("QuickNoteWindow", () => {
	let container: HTMLDivElement;
	let root: Root;

	beforeEach(() => {
		container = document.createElement("div");
		document.body.append(container);
		root = createRoot(container);
		setEditorText("");
		additionalExtensionsRef.current = null;
		(
			globalThis as typeof globalThis & {
				__quickNoteAdditionalExtensionsChanged?: boolean;
			}
		).__quickNoteAdditionalExtensionsChanged = false;
		emitToMock.mockClear();
		invokeMock.mockReset();
		loadSettingsMock.mockClear();
		invokeMock.mockImplementation((command: string) => {
			if (command === "space_read_text") {
				return Promise.resolve({ text: "", mtime_ms: 0 });
			}
			if (command === "space_write_text") {
				return Promise.resolve();
			}
			return Promise.resolve();
		});
	});

	afterEach(() => {
		act(() => {
			root.unmount();
		});
		container.remove();
	});

	async function renderWindow() {
		const queryClient = new QueryClient({
			defaultOptions: { queries: { retry: false } },
		});
		await act(async () => {
			root.render(
				<QueryClientProvider client={queryClient}>
					<QuickNoteWindow />
				</QueryClientProvider>,
			);
		});
		await act(async () => {
			editorReadyCallbackRef.current?.(mockEditor, null);
		});
	}

	function getSaveButton() {
		return container.querySelector(".quickNoteSaveButton") as HTMLButtonElement | null;
	}

	function typeInEditor(value: string) {
		act(() => {
			setEditorText(value);
		});
	}

	it("keeps editor extensions stable while typing", async () => {
		await renderWindow();
		const initialExtensions = additionalExtensionsRef.current;
		expect(initialExtensions).not.toBeNull();
		act(() => {
			setEditorText("first");
		});
		act(() => {
			setEditorText("first second");
		});
		await act(async () => {
			await Promise.resolve();
		});
		expect(additionalExtensionsRef.current).toBe(initialExtensions);
		expect(
			(
				globalThis as typeof globalThis & {
					__quickNoteAdditionalExtensionsChanged?: boolean;
				}
			).__quickNoteAdditionalExtensionsChanged,
		).not.toBe(true);
	});

	it("enables save from live editor text before draft state syncs", async () => {
		await renderWindow();
		const saveButton = getSaveButton();
		expect(saveButton?.disabled).toBe(true);
		act(() => {
			setEditorText("instant note");
		});
		await act(async () => {
			await Promise.resolve();
		});
		expect(getSaveButton()?.disabled).toBe(false);
	});

	it("saves from the save button and clears the editor", async () => {
		await renderWindow();
		typeInEditor("capture this");
		const saveButton = getSaveButton();
		expect(saveButton?.disabled).toBe(false);
		await act(async () => {
			saveButton?.click();
		});
		await vi.waitFor(() => {
			expect(invokeMock).toHaveBeenCalledWith(
				"space_write_text",
				expect.objectContaining({
					text: "capture this\n",
				}),
			);
		});
		expect(invokeMock).toHaveBeenCalledWith("space_read_text", {
			path: expect.stringContaining("Quick Note"),
		});
		expect(mockEditor.commands.setContent).toHaveBeenCalledWith("", {
			contentType: "markdown",
		});
		expect(emitToMock).toHaveBeenCalledWith(
			"main",
			"app:open_note",
			expect.objectContaining({ path: expect.stringContaining("Quick Note") }),
		);
	});

	it("adds a parsed task to today's quick note from the Task tab", async () => {
		invokeMock.mockImplementation((command: string) => {
			if (command === "space_get_current") return Promise.resolve("/space");
			if (command === "tasks_create") {
				return Promise.resolve({
					note_path: "Quick Notes/today.md",
					start: 0,
					outcome: { kind: "saved", etag: "1" },
				});
			}
			return Promise.resolve();
		});
		await renderWindow();
		const taskTab = Array.from(container.querySelectorAll("button")).find(
			(button) => button.textContent === "Task tab",
		);
		act(() => taskTab?.click());
		const input = container.querySelector<HTMLInputElement>(".tasksQuickAddInput");
		expect(input).not.toBeNull();
		const setValue = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set;
		act(() => {
			setValue?.call(input, "Call the plumber tomorrow !! #home");
			input?.dispatchEvent(new Event("input", { bubbles: true }));
		});
		await act(async () => {
			input?.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
		});
		const now = new Date();
		const stamp = (date: Date) =>
			[date.getFullYear(), date.getMonth() + 1, date.getDate()]
				.map((part) => String(part).padStart(2, "0"))
				.join("-");
		const tomorrow = new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1);
		await vi.waitFor(() => {
			expect(invokeMock).toHaveBeenCalledWith("tasks_create", {
				request: {
					space_path: "/space",
					note_path: `Quick Notes/${stamp(now)} - Quick Note.md`,
					title: "Call the plumber #home",
					due: stamp(tomorrow),
					priority: 2,
					description: null,
				},
			});
		});
		await vi.waitFor(() => expect(input?.value).toBe(""));
		expect(emitToMock).not.toHaveBeenCalled();
	});
});
