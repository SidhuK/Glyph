const PDF_AUTOSAVE_DELAY_MS = 800;

interface EditorCommandManager {
	addCommands(params: object): void;
	undo(): void;
	redo(): void;
}

export function saveAfterEditorCommands(manager: EditorCommandManager, onEdit: () => void) {
	const addCommands = manager.addCommands.bind(manager);
	const undo = manager.undo.bind(manager);
	const redo = manager.redo.bind(manager);
	Object.assign(manager, {
		addCommands: (params: object) => {
			addCommands(params);
			onEdit();
		},
		undo: () => {
			undo();
			onEdit();
		},
		redo: () => {
			redo();
			onEdit();
		},
	});
}

interface PdfSaveQueueOptions {
	initialEtag: string;
	serialize: () => Promise<Uint8Array>;
	write: (bytes: Uint8Array, baseEtag: string) => Promise<string>;
	onStateChange: (state: "dirty" | "saving" | "saved") => void;
	onError: (error: unknown) => void;
}

export class PdfSaveQueue {
	private etag: string;
	private pending = false;
	private timer: number | null = null;
	private saving: Promise<boolean> | null = null;

	constructor(private readonly options: PdfSaveQueueOptions) {
		this.etag = options.initialEtag;
	}

	enqueue() {
		this.pending = true;
		this.options.onStateChange("dirty");
		if (this.timer !== null) window.clearTimeout(this.timer);
		this.timer = window.setTimeout(() => {
			this.timer = null;
			void this.flush();
		}, PDF_AUTOSAVE_DELAY_MS);
	}

	async flush(): Promise<void> {
		if (this.saving) {
			if (await this.saving) return this.flush();
			return;
		}
		if (this.timer !== null) {
			window.clearTimeout(this.timer);
			this.timer = null;
		}
		if (!this.pending) return;
		this.pending = false;
		this.options.onStateChange("saving");
		this.saving = this.options
			.serialize()
			.then((bytes) => this.options.write(bytes, this.etag))
			.then((etag) => {
				this.etag = etag;
				if (!this.pending) this.options.onStateChange("saved");
				return true;
			})
			.catch((error: unknown) => {
				this.pending = true;
				this.options.onError(error);
				return false;
			})
			.finally(() => {
				this.saving = null;
			});
		if ((await this.saving) && this.pending) await this.flush();
	}
}
