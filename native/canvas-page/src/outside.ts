import { tellHost } from "./bridge";
import { errorText } from "./values";

async function base64(blob: Blob): Promise<string> {
	return new Promise((resolve, reject) => {
		const reader = new FileReader();
		reader.addEventListener("error", () => reject(new Error("the file could not be read")));
		reader.addEventListener("load", () => {
			const url = reader.result;
			if (typeof url === "string") resolve(url.slice(url.indexOf(",") + 1));
			else reject(new Error("the file could not be read"));
		});
		reader.readAsDataURL(blob);
	});
}

async function exportFile(address: string, name: string) {
	try {
		const response = await fetch(address);
		tellHost({ type: "export", name, data: await base64(await response.blob()) });
	} catch (error) {
		tellHost({ type: "failed", message: errorText(error) });
	}
}

function takeLink(link: HTMLAnchorElement): boolean {
	if (link.download && /^(blob|data):/.test(link.href)) {
		void exportFile(link.href, link.download);
		return true;
	}
	if (/^(https?|mailto):/.test(link.href)) {
		tellHost({ type: "openLink", address: link.href });
		return true;
	}
	return false;
}

export function sendLinksOutside() {
	HTMLAnchorElement.prototype.click = function click() {
		if (!takeLink(this))
			this.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
	};
	window.open = (address) => {
		if (address) tellHost({ type: "openLink", address: String(address) });
		return null;
	};
	document.addEventListener("click", (event) => {
		if (event.defaultPrevented) return;
		const target = event.target instanceof Element ? event.target.closest("a") : null;
		if (target && takeLink(target)) event.preventDefault();
	});
}
