import {
	CaptureUpdateAction,
	convertToExcalidrawElements,
	loadFromBlob,
	serializeAsJSON,
	viewportCoordsToSceneCoords,
} from "@excalidraw/excalidraw";
import type { ExcalidrawImperativeAPI } from "@excalidraw/excalidraw/types";
import { agentCanvasSkeletons } from "./agentCanvas";
import { droppedNote } from "./noteCard";

export async function readScene(text: string) {
	const skeletons = agentCanvasSkeletons(text);
	if (skeletons) {
		return {
			elements: convertToExcalidrawElements(skeletons),
			appState: { viewBackgroundColor: "#ffffff" },
			files: {},
		};
	}
	return loadFromBlob(new Blob([text], { type: "application/json" }), null, null);
}

export type Scene = Awaited<ReturnType<typeof readScene>>;

export function sceneText(api: ExcalidrawImperativeAPI): string | null {
	if (api.getAppState().isLoading) return null;
	return serializeAsJSON(api.getSceneElements(), api.getAppState(), api.getFiles(), "local");
}

export function addNoteCard(
	api: ExcalidrawImperativeAPI,
	path: string,
	clientX: number,
	clientY: number,
) {
	const point = viewportCoordsToSceneCoords({ clientX, clientY }, api.getAppState());
	const card = convertToExcalidrawElements([droppedNote(path, point.x, point.y)]);
	api.updateScene({
		elements: [...api.getSceneElements(), ...card],
		captureUpdate: CaptureUpdateAction.IMMEDIATELY,
	});
}
