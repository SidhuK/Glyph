import { describe, expect, it } from "vite-plus/test";
import { buildTagTreeRows } from "./TagsPane";

describe("TagsPane helpers", () => {
	it("keeps parent above child even when child has a higher count", () => {
		expect(
			buildTagTreeRows([
				{
					tag: "work/backend",
					direct_count: 7,
					total_count: 7,
					depth: 1,
					is_explicit: true,
				},
				{
					tag: "work",
					direct_count: 0,
					total_count: 5,
					depth: 0,
					is_explicit: false,
				},
			]),
		).toEqual([
			{
				tag: "work",
				label: "work",
				totalCount: 5,
				depth: 0,
			},
			{
				tag: "work/backend",
				label: "backend",
				totalCount: 7,
				depth: 1,
			},
		]);
	});

	it("keeps children under their parent when an unrelated tag has a similar count", () => {
		const totalCounts: [string, number][] = [
			["french", 9],
			["rstats", 12],
			["rstats/ggplot", 8],
			["rstats/ggplot/themes", 2],
			["rstats/snippets", 9],
		];

		const rows = buildTagTreeRows(
			totalCounts.map(([tag, total_count]) => ({
				tag,
				direct_count: total_count,
				total_count,
				depth: tag.split("/").length - 1,
				is_explicit: true,
			})),
		);

		expect(rows.map((row) => row.tag)).toEqual([
			"rstats",
			"rstats/snippets",
			"rstats/ggplot",
			"rstats/ggplot/themes",
			"french",
		]);
	});
});
