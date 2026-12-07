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
	private saving: Promise<void> | null = null;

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
			await this.saving;
			return this.flush();
		}
		if (this.timer !== null) {
			window.clearTimeout(this.timer);
			this.timer = null;
		}
		if (!this.pending) return;
		this.pending = false;
		this.options.onStateChange("saving");
		let failed = false;
		this.saving = this.options
			.serialize()
			.then((bytes) => this.options.write(bytes, this.etag))
			.then((etag) => {
				this.etag = etag;
				if (!this.pending) this.options.onStateChange("saved");
			})
			.catch((error: unknown) => {
				failed = true;
				this.pending = true;
				this.options.onError(error);
			})
			.finally(() => {
				this.saving = null;
			});
		await this.saving;
		if (this.pending && !failed) await this.flush();
	}
}
