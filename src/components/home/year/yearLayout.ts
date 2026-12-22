import type { CSSProperties } from "react";

export function columnStyle(column: number): CSSProperties & Record<"--column", number> {
	return { "--column": column };
}

export function rowStyle(row: number): CSSProperties & Record<"--row", number> {
	return { "--row": row };
}
