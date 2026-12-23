import { reportErrors } from "./bridge";

reportErrors();
window.EXCALIDRAW_ASSET_PATH = new URL("./", document.baseURI).href;
window.EXCALIDRAW_EXPORT_SOURCE = "tauri://localhost";
void import("./page");
