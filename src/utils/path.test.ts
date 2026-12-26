import { describe, expect, it } from "vite-plus/test";
import { validateRelFolderPath } from "./path";

describe("validateRelFolderPath", () => {
	it("rejects empty paths", () => {
		expect(validateRelFolderPath("")).toContain("empty");
		expect(validateRelFolderPath("   ")).toContain("empty");
	});

	it("rejects whitespace-only segments", () => {
		expect(validateRelFolderPath("assets/ /images")).toContain("empty");
	});
});
