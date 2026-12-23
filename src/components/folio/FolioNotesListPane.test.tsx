// @vitest-environment jsdom

import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { act } from "react";
import { type Root, createRoot } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vite-plus/test";
import { FolioNotesListPane } from "./FolioNotesListPane";
import { FolioListContext } from "./FolioListContext";
import type { FolioScope } from "./folioScopes";

const translate = vi.hoisted(() => {
	const labels: Record<string, string> = {
		"folio.filter": "Filter notes",
		"sidebar.sortNotes": "Sort notes",
		"folio.untitled": "Untitled",
		"folio.noPreview": "No preview",
		"folio.noDate": "No date",
		"sort.nameAsc": "Name A-Z",
		"sort.nameDesc": "Name Z-A",
		"sort.modifiedNewest": "Modified newest",
		"sort.modifiedOldest": "Modified oldest",
		"sort.createdNewest": "Created newest",
		"sort.createdOldest": "Created oldest",
	};
	return (key: string) => labels[key.replace(/^shell:/, "")] ?? key;
});

vi.mock("react-i18next", () => ({
	useTranslation: () => ({ t: translate }),
}));

vi.mock("../../i18n", () => ({
	i18n: { t: translate },
}));

vi.mock("@tanstack/react-virtual", () => ({
	useVirtualizer: ({
		count,
		estimateSize,
		getItemKey,
	}: {
		count: number;
		estimateSize: (index: number) => number;
		getItemKey: (index: number) => string | number;
	}) => {
		const starts = Array.from({ length: count }, (_, index) =>
			Array.from({ length: index }, (__, previousIndex) => estimateSize(previousIndex)).reduce(
				(total, size) => total + size,
				0,
			),
		);
		return {
			getVirtualItems: () =>
				starts.map((start, index) => ({
					index,
					key: getItemKey(index),
					start,
				})),
			getTotalSize: () =>
				Array.from({ length: count }, (_, index) => estimateSize(index)).reduce(
					(total, size) => total + size,
					0,
				),
			measureElement: () => {},
			scrollToIndex: (index: number) => {
				window.requestAnimationFrame(() => {
					document
						.querySelector<HTMLElement>(`[data-index="${index}"]`)
						?.scrollIntoView({ block: "nearest" });
				});
			},
		};
	},
}));

vi.mock("@dnd-kit/react", async (importOriginal) => {
	const actual = await importOriginal<typeof import("@dnd-kit/react")>();
	return {
		...actual,
		useDraggable: () => ({
			ref: () => {},
			handleRef: () => {},
			isDragging: false,
		}),
	};
});

const { prefetchNoteMock, invokeMock, scopeRef, sortModeRef, setFolioSortModeMock } = vi.hoisted(
	() => {
		const scopeRef: { current: FolioScope } = { current: { kind: "all" } };
		const sortModeRef = { current: "name-asc" };
		return {
			prefetchNoteMock: vi.fn(),
			invokeMock: vi.fn(),
			scopeRef,
			sortModeRef,
			setFolioSortModeMock: vi.fn((sortMode: string) => {
				sortModeRef.current = sortMode;
			}),
		};
	},
);

vi.mock("../../contexts", () => ({
	useSpace: () => ({ spacePath: "/space" }),
	useDateDisplayFormat: () => "friendly",
	useEditorContext: () => ({ getEditorState: () => null, saveCurrentEditor: vi.fn() }),
	useUILayoutContext: () => ({
		folioSortMode: sortModeRef.current,
		setFolioScope: vi.fn(),
		setFolioSortMode: setFolioSortModeMock,
	}),
	useFileTreeContext: () => ({
		itemAppearance: {},
		setItemAppearance: vi.fn(),
		setActiveDirPath: vi.fn(),
		tagAppearance: {},
		beautifulTags: false,
		pinnedFiles: [],
		togglePinnedFile: vi.fn(),
	}),
}));

vi.mock("../../hooks/useFolioVisibility", async () => {
	const { DEFAULT_FOLIO_VISIBILITY } = await import("../../lib/settings/folioVisibility");
	return { useFolioVisibility: () => DEFAULT_FOLIO_VISIBILITY };
});

vi.mock("../../lib/tauri", async () => {
	const actual = await vi.importActual<typeof import("../../lib/tauri")>("../../lib/tauri");
	return {
		...actual,
		invoke: invokeMock,
	};
});

vi.mock("../../lib/navigationPrefetch", async () => {
	const actual = await vi.importActual<typeof import("../../lib/navigationPrefetch")>(
		"../../lib/navigationPrefetch",
	);
	return {
		...actual,
		prefetchNote: prefetchNoteMock,
	};
});

vi.mock("../../lib/tauriEvents", () => ({
	useTauriEvent: () => {},
}));

(
	globalThis as typeof globalThis & {
		IS_REACT_ACT_ENVIRONMENT?: boolean;
	}
).IS_REACT_ACT_ENVIRONMENT = true;

const notes = [
	{
		note_path: "Ideas/Sketch.md",
		title: "Sketch",
		preview: "A fast idea",
		updated: "2026-05-02T10:00:00.000Z",
		created: "2026-04-30T09:00:00.000Z",
		tags: ["ideas"],
		people: ["mira"],
	},
	{
		note_path: "Projects/Roadmap.md",
		title: "Roadmap",
		preview: "# Roadmap\n\nLaunch   planning\nand milestones",
		updated: "2026-05-01T10:00:00.000Z",
		created: "2026-05-01T09:00:00.000Z",
		tags: ["planning"],
		people: ["alex"],
	},
];

async function waitFor(check: () => boolean) {
	for (let attempt = 0; attempt < 20; attempt += 1) {
		if (check()) return;
		await act(async () => {
			await new Promise((resolve) => window.setTimeout(resolve, 0));
		});
	}
}

function renderedNotePaths(container: Element): string[] {
	return Array.from(container.querySelectorAll("[data-folio-note-path]")).map(
		(row) => row.getAttribute("data-folio-note-path") ?? "",
	);
}

describe("FolioNotesListPane", () => {
	let container: HTMLDivElement;
	let root: Root;
	let queryClient: QueryClient;
	let onOpenFile: (relPath: string) => Promise<void>;
	let onOpenFileInNewTab: (relPath: string) => Promise<void>;
	let onDeleteFile: (relPath: string) => Promise<boolean>;
	let originalScrollIntoView: HTMLElement["scrollIntoView"];
	let scrollIntoViewMock: ReturnType<typeof vi.fn<HTMLElement["scrollIntoView"]>>;

	beforeEach(() => {
		vi.clearAllMocks();
		scopeRef.current = { kind: "all" };
		sortModeRef.current = "name-asc";

		invokeMock.mockImplementation((command: string, args?: Record<string, unknown>) => {
			if (command === "space_list_non_markdown_files") {
				return Promise.resolve({ files: [], truncated: false });
			}
			if (command !== "all_docs_list") return Promise.resolve([]);
			const person = typeof args?.person === "string" ? args.person.replace(/^@/, "") : "";
			const query = typeof args?.query === "string" ? args.query.toLowerCase() : "";
			return Promise.resolve(
				notes.filter(
					(note) =>
						(!person || note.people.includes(person)) &&
						(!query ||
							`${note.title} ${note.preview} ${note.note_path}`.toLowerCase().includes(query)),
				),
			);
		});
		queryClient = new QueryClient({
			defaultOptions: { queries: { retry: false, gcTime: 0 } },
		});
		onOpenFile = vi.fn(async () => {});
		onOpenFileInNewTab = vi.fn(async () => {});
		onDeleteFile = vi.fn(async () => true);
		originalScrollIntoView = HTMLElement.prototype.scrollIntoView;
		scrollIntoViewMock = vi.fn<HTMLElement["scrollIntoView"]>();
		HTMLElement.prototype.scrollIntoView = scrollIntoViewMock;
		container = document.createElement("div");
		document.body.appendChild(container);
		root = createRoot(container);
	});

	afterEach(() => {
		act(() => {
			root.unmount();
		});
		container.remove();
		queryClient.clear();
		HTMLElement.prototype.scrollIntoView = originalScrollIntoView;
	});

	function renderPane(activeTabPath: string | null = null) {
		root.render(
			<QueryClientProvider client={queryClient}>
				<FolioListContext.Provider
					value={{ listScope: scopeRef.current, renamingPath: null, setRenamingPath: vi.fn() }}
				>
					<FolioNotesListPane
						activeTabPath={activeTabPath}
						onOpenFile={onOpenFile}
						onOpenFileInNewTab={onOpenFileInNewTab}
						onDeleteFile={onDeleteFile}
						onNewFileInDir={vi.fn(async () => null)}
						onCreateFromTemplateInDir={vi.fn()}
						onRequestCreateFolder={vi.fn()}
						onDuplicateFile={vi.fn(async () => null)}
					/>
				</FolioListContext.Provider>
			</QueryClientProvider>,
		);
	}

	it("renders dense note rows from all docs", async () => {
		await act(async () => renderPane("Projects/Roadmap.md"));
		await waitFor(() => container.textContent?.includes("Roadmap") ?? false);

		expect(container.textContent).toContain("Roadmap");
		expect(container.textContent).toContain("Launch planning and milestones");
		expect(container.textContent).toContain("Sketch");
		expect(renderedNotePaths(container)).toEqual(["Projects/Roadmap.md", "Ideas/Sketch.md"]);
		expect(
			container
				.querySelector('[data-folio-note-path="Projects/Roadmap.md"]')
				?.getAttribute("data-state"),
		).toBe("selected");
	});

	it("filters rows", async () => {
		await act(async () => renderPane());
		await waitFor(() => container.textContent?.includes("Sketch") ?? false);

		const input = container.querySelector(
			'input[aria-label="Filter notes"]',
		) as HTMLInputElement | null;
		expect(input).toBeTruthy();

		await act(async () => {
			if (!input) return;
			const valueSetter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set;
			valueSetter?.call(input, "road");
			input.dispatchEvent(new Event("input", { bubbles: true }));
		});
		await waitFor(
			() =>
				(container.textContent?.includes("Roadmap") ?? false) &&
				!(container.textContent?.includes("Sketch") ?? false),
		);

		expect(container.textContent).toContain("Roadmap");
		expect(container.textContent).not.toContain("Sketch");
	});

	function sortTrigger() {
		return container.querySelector<HTMLButtonElement>('button[aria-label="Sort notes"]');
	}

	function sortMenuItem(label: string) {
		return (
			Array.from(document.querySelectorAll<HTMLElement>('[role="menuitemradio"]')).find(
				(item) => item.textContent === label,
			) ?? null
		);
	}

	async function chooseSortMode(label: string) {
		const trigger = sortTrigger();
		expect(trigger).toBeTruthy();
		await act(async () => {
			trigger?.click();
		});
		await waitFor(() => sortMenuItem(label) !== null);
		const item = sortMenuItem(label);
		expect(item).toBeTruthy();
		await act(async () => {
			item?.click();
			renderPane();
		});
	}

	it("sorts by edited time when selected", async () => {
		await act(async () => renderPane());
		await waitFor(() => container.textContent?.includes("Sketch") ?? false);

		await chooseSortMode("Modified newest");
		await waitFor(() => renderedNotePaths(container).length === 2);

		expect(setFolioSortModeMock).toHaveBeenCalledWith("modified-desc");
		expect(renderedNotePaths(container)).toEqual(["Ideas/Sketch.md", "Projects/Roadmap.md"]);
	});

	it("sorts by created time when selected", async () => {
		await act(async () => renderPane());
		await waitFor(() => container.textContent?.includes("Sketch") ?? false);

		await chooseSortMode("Created newest");
		await waitFor(() => renderedNotePaths(container).length === 2);

		expect(setFolioSortModeMock).toHaveBeenCalledWith("created-desc");
		expect(renderedNotePaths(container)).toEqual(["Projects/Roadmap.md", "Ideas/Sketch.md"]);
	});

	it("keeps sort control keys out of note navigation", async () => {
		await act(async () => renderPane("Projects/Roadmap.md"));
		await waitFor(() => container.textContent?.includes("Sketch") ?? false);

		const trigger = sortTrigger();
		expect(trigger).toBeTruthy();

		for (const key of ["ArrowDown", "Enter"]) {
			const event = new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true });
			await act(async () => {
				trigger?.dispatchEvent(event);
				await new Promise((resolve) => window.requestAnimationFrame(resolve));
			});
		}

		expect(vi.mocked(onOpenFile)).not.toHaveBeenCalled();
	});

	it("filters person scopes by indexed people metadata", async () => {
		scopeRef.current = { kind: "person", handle: "@mira" };
		await act(async () => renderPane());
		await waitFor(() => container.textContent?.includes("Sketch") ?? false);

		expect(renderedNotePaths(container)).toEqual(["Ideas/Sketch.md"]);
		expect(container.textContent).not.toContain("Roadmap");
	});

	it("opens a note on row click", async () => {
		await act(async () => renderPane());
		await waitFor(
			() => container.querySelector('[data-folio-note-path="Projects/Roadmap.md"]') !== null,
		);

		const row = container.querySelector('[data-folio-note-path="Projects/Roadmap.md"]');
		expect(row).toBeTruthy();

		await act(async () => {
			row?.dispatchEvent(new MouseEvent("click", { bubbles: true }));
		});

		expect(vi.mocked(onOpenFile)).toHaveBeenCalledWith("Projects/Roadmap.md");
	});

	it("uses arrow keys to open and scroll to the next note instead of scrolling the list", async () => {
		await act(async () => renderPane("Projects/Roadmap.md"));
		await waitFor(() => container.querySelector(".folioNotesList") !== null);

		const list = container.querySelector(".folioNotesList");
		expect(list).toBeTruthy();
		scrollIntoViewMock.mockClear();

		const event = new KeyboardEvent("keydown", {
			key: "ArrowDown",
			bubbles: true,
			cancelable: true,
		});
		await act(async () => {
			list?.dispatchEvent(event);
			await new Promise((resolve) => window.requestAnimationFrame(resolve));
		});

		expect(event.defaultPrevented).toBe(true);
		expect(vi.mocked(onOpenFile)).toHaveBeenCalledWith("Ideas/Sketch.md");
		expect(scrollIntoViewMock).toHaveBeenCalledWith({ block: "nearest" });
	});
});
