import type { ExcalidrawImperativeAPI } from "@excalidraw/excalidraw/types";
import { createRoot } from "react-dom/client";
import { InvalidAgentCanvas } from "./agentCanvas";
import { listenToHost, tellHost } from "./bridge";
import { Canvas } from "./Canvas";
import type { HostMessage, Look } from "./messages";
import { sendLinksOutside } from "./outside";
import "./page.css";
import { addInterfaceFont } from "./interfaceFont";
import { type Scene, addNoteCard, readScene, sceneText } from "./scene";
import { reportTyping } from "./typing";
import { errorText } from "./values";

interface Page {
	document: { revision: number; name: string; scene: Scene } | null;
	look: Look;
	language: string;
	active: boolean;
	hintSeen: boolean;
}

const container = document.getElementById("root");
if (!container) throw new Error("the canvas page has no root");
const root = createRoot(container);

let page: Page = {
	document: null,
	look: { dark: false, variables: {} },
	language: "en",
	active: false,
	hintSeen: false,
};
let api: ExcalidrawImperativeAPI | null = null;
let wantedRevision = 0;

function show(change: Partial<Page>) {
	page = { ...page, ...change };
	if (!page.document) return;
	const { revision, name, scene } = page.document;
	root.render(
		<Canvas
			key={revision}
			scene={scene}
			name={name}
			dark={page.look.dark}
			active={page.active}
			language={page.language}
			hintSeen={page.hintSeen}
			onReady={(ready) => {
				api = ready;
			}}
			onLoaded={() => tellHost({ type: "loaded", revision })}
			onDrawn={() => {
				tellHost({ type: "drawn" });
				show({ hintSeen: true });
			}}
		/>,
	);
}

async function load({ revision, text, name, hintSeen }: HostMessage & { type: "load" }) {
	wantedRevision = revision;
	api = null;
	try {
		const scene = await readScene(text);
		if (wantedRevision !== revision) return;
		show({ document: { revision, name, scene }, hintSeen });
	} catch (error) {
		const reason = error instanceof InvalidAgentCanvas ? "agentCanvas" : "document";
		tellHost({ type: "loadFailed", revision, reason, message: errorText(error) });
	}
}

function setLook(look: Look) {
	for (const [name, value] of Object.entries(look.variables)) {
		document.documentElement.style.setProperty(`--${name}`, value);
	}
	document.documentElement.style.colorScheme = look.dark ? "dark" : "light";
	show({ look });
}

function setActive(active: boolean) {
	if (!active && document.activeElement instanceof HTMLElement) document.activeElement.blur();
	show({ active });
}

function receive(message: HostMessage) {
	switch (message.type) {
		case "load":
			void load(message);
			return;
		case "look":
			setLook(message.look);
			return;
		case "language":
			show({ language: message.code });
			return;
		case "active":
			setActive(message.active);
			return;
		case "read":
			tellHost({ type: "text", id: message.id, text: api && sceneText(api) });
			return;
		case "dropNote":
			if (api) addNoteCard(api, message.path, message.x, message.y);
			return;
	}
}

sendLinksOutside();
reportTyping();
addInterfaceFont();
listenToHost(receive);
tellHost({ type: "ready" });
