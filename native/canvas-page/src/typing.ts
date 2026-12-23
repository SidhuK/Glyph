import { tellHost } from "./bridge";

function takesText(target: EventTarget | null): boolean {
	return (
		target instanceof HTMLInputElement ||
		target instanceof HTMLTextAreaElement ||
		(target instanceof HTMLElement && target.isContentEditable)
	);
}

export function reportTyping() {
	document.addEventListener("focusin", (event) => {
		if (takesText(event.target)) tellHost({ type: "typing", typing: true });
	});
	document.addEventListener("focusout", (event) => {
		if (takesText(event.target)) tellHost({ type: "typing", typing: false });
	});
}
