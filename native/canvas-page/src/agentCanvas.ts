import type { ExcalidrawElementSkeleton } from "@excalidraw/excalidraw/data/transform";
import { cardSkeleton } from "./noteCard";
import { safeNotePath } from "./notePath";
import { isRecord } from "./values";

interface AgentNode {
	id: string;
	label: string;
	notePath: string | null;
	x: number;
	y: number;
}

interface AgentEdge {
	from: string;
	to: string;
	label: string | null;
}

export class InvalidAgentCanvas extends Error {
	constructor() {
		super("Invalid glyphCanvas data");
		this.name = "InvalidAgentCanvas";
	}
}

function parseNode(value: unknown): AgentNode {
	if (!isRecord(value)) throw new InvalidAgentCanvas();
	const { id, label, notePath, x, y } = value;
	if (
		typeof id !== "string" ||
		typeof label !== "string" ||
		(notePath !== null && typeof notePath !== "string") ||
		typeof x !== "number" ||
		typeof y !== "number" ||
		!Number.isFinite(x) ||
		!Number.isFinite(y)
	) {
		throw new InvalidAgentCanvas();
	}
	const safePath = notePath === null ? null : safeNotePath(notePath);
	if (notePath !== null && safePath === null) throw new InvalidAgentCanvas();
	return { id, label, notePath: safePath, x, y };
}

function parseEdge(value: unknown): AgentEdge {
	if (!isRecord(value)) throw new InvalidAgentCanvas();
	const { from, to, label } = value;
	if (
		typeof from !== "string" ||
		typeof to !== "string" ||
		(label !== null && typeof label !== "string")
	) {
		throw new InvalidAgentCanvas();
	}
	return { from, to, label };
}

function arrowSkeleton({ from, to, label }: AgentEdge): ExcalidrawElementSkeleton {
	return {
		type: "arrow",
		x: 0,
		y: 0,
		start: { id: from },
		end: { id: to },
		label: label ? { text: label, fontSize: 16 } : undefined,
	};
}

function parsedJson(text: string): unknown {
	try {
		return JSON.parse(text);
	} catch {
		return null;
	}
}

export function agentCanvasSkeletons(text: string): ExcalidrawElementSkeleton[] | null {
	const parsed = parsedJson(text);
	if (!isRecord(parsed) || !("glyphCanvas" in parsed)) return null;
	const canvas = parsed.glyphCanvas;
	if (
		!isRecord(canvas) ||
		canvas.version !== 1 ||
		!Array.isArray(canvas.nodes) ||
		!Array.isArray(canvas.edges)
	) {
		throw new InvalidAgentCanvas();
	}
	const nodes = canvas.nodes.map(parseNode);
	const edges = canvas.edges.map(parseEdge);
	const ids = new Set(nodes.map((node) => node.id));
	const isWhole =
		ids.size === nodes.length && edges.every((edge) => ids.has(edge.from) && ids.has(edge.to));
	if (!isWhole) throw new InvalidAgentCanvas();
	return [...edges.map(arrowSkeleton), ...nodes.map(cardSkeleton)];
}
