import { isRecord } from "./values";

export interface Look {
	dark: boolean;
	variables: Record<string, string>;
}

export type HostMessage =
	| { type: "load"; revision: number; text: string; name: string; hintSeen: boolean }
	| { type: "look"; look: Look }
	| { type: "language"; code: string }
	| { type: "active"; active: boolean }
	| { type: "read"; id: number }
	| { type: "dropNote"; path: string; x: number; y: number };

export type PageMessage =
	| { type: "ready" }
	| { type: "loaded"; revision: number }
	| { type: "loadFailed"; revision: number; reason: "agentCanvas" | "document"; message: string }
	| { type: "changed" }
	| { type: "drawn" }
	| { type: "typing"; typing: boolean }
	| { type: "text"; id: number; text: string | null }
	| { type: "openNote"; path: string }
	| { type: "openLink"; address: string }
	| { type: "export"; name: string; data: string }
	| { type: "failed"; message: string };

function parseVariables(value: unknown): Record<string, string> | null {
	if (!isRecord(value)) return null;
	const variables: Record<string, string> = {};
	for (const [name, setting] of Object.entries(value)) {
		if (typeof setting !== "string") return null;
		variables[name] = setting;
	}
	return variables;
}

function parseLook(value: unknown): Look | null {
	if (!isRecord(value) || typeof value.dark !== "boolean") return null;
	const variables = parseVariables(value.variables);
	return variables && { dark: value.dark, variables };
}

function parseLoad(value: Record<string, unknown>): HostMessage | null {
	const { revision, text, name, hintSeen } = value;
	const isValid =
		typeof revision === "number" &&
		typeof text === "string" &&
		typeof name === "string" &&
		typeof hintSeen === "boolean";
	return isValid ? { type: "load", revision, text, name, hintSeen } : null;
}

export function parseHostMessage(value: unknown): HostMessage | null {
	if (!isRecord(value)) return null;
	switch (value.type) {
		case "load":
			return parseLoad(value);
		case "look": {
			const look = parseLook(value.look);
			return look && { type: "look", look };
		}
		case "language":
			return typeof value.code === "string" ? { type: "language", code: value.code } : null;
		case "active":
			return typeof value.active === "boolean" ? { type: "active", active: value.active } : null;
		case "read":
			return typeof value.id === "number" ? { type: "read", id: value.id } : null;
		case "dropNote": {
			const { path, x, y } = value;
			const isValid = typeof path === "string" && typeof x === "number" && typeof y === "number";
			return isValid ? { type: "dropNote", path, x, y } : null;
		}
		default:
			return null;
	}
}
