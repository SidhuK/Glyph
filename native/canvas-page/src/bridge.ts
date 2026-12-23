import { type HostMessage, type PageMessage, parseHostMessage } from "./messages";
import { errorText } from "./values";

declare global {
	interface Window {
		EXCALIDRAW_ASSET_PATH?: string;
		EXCALIDRAW_EXPORT_SOURCE?: string;
		glyph?: { receive: (message: unknown) => void };
		webkit?: { messageHandlers?: { glyph?: { postMessage: (message: string) => void } } };
	}
}

export function tellHost(message: PageMessage) {
	window.webkit?.messageHandlers?.glyph?.postMessage(JSON.stringify(message));
}

export function listenToHost(receive: (message: HostMessage) => void) {
	window.glyph = {
		receive(value) {
			const message = parseHostMessage(value);
			if (message) receive(message);
			else tellHost({ type: "failed", message: "the canvas page got an unknown message" });
		},
	};
}

export function reportErrors() {
	window.addEventListener("error", (event) => tellHost({ type: "failed", message: event.message }));
	window.addEventListener("unhandledrejection", (event) =>
		tellHost({ type: "failed", message: errorText(event.reason) }),
	);
}
