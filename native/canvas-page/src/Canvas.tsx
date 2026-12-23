import { Excalidraw } from "@excalidraw/excalidraw";
import type { ExcalidrawImperativeAPI } from "@excalidraw/excalidraw/types";
import { useState } from "react";
import { tellHost } from "./bridge";
import { linkedNote } from "./noteCard";
import { showsPanningHint } from "./panningHint";
import type { Scene } from "./scene";

interface CanvasProps {
	scene: Scene;
	name: string;
	dark: boolean;
	active: boolean;
	language: string;
	hintSeen: boolean;
	onReady: (api: ExcalidrawImperativeAPI) => void;
	onLoaded: () => void;
	onDrawn: () => void;
}

export function Canvas(props: CanvasProps) {
	const [isLoaded, setLoaded] = useState(false);
	const [isHintShowing, setHintShowing] = useState(true);
	return (
		<div
			className="canvas"
			data-panning-hint-hidden={(props.hintSeen && isHintShowing) || undefined}
		>
			<Excalidraw
				initialData={props.scene}
				excalidrawAPI={props.onReady}
				theme={props.dark ? "dark" : "light"}
				langCode={props.language}
				autoFocus={props.active}
				handleKeyboardGlobally={props.active}
				name={props.name}
				UIOptions={{ canvasActions: { loadScene: false, saveToActiveFile: false } }}
				onChange={(elements, appState) => {
					if (!isLoaded) {
						setLoaded(true);
						props.onLoaded();
					}
					setHintShowing(showsPanningHint(appState));
					if (!props.hintSeen && elements.some((element) => !element.isDeleted)) props.onDrawn();
					tellHost({ type: "changed" });
				}}
				onLinkOpen={(element, event) => {
					event.preventDefault();
					const path = linkedNote(element);
					if (path) tellHost({ type: "openNote", path });
					else if (element.link) tellHost({ type: "openLink", address: element.link });
				}}
			/>
		</div>
	);
}
