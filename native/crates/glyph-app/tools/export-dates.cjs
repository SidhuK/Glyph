const fs = require("node:fs");
const path = require("node:path");

const LANGUAGES = ["en", "es", "ja", "de", "fr", "ko", "pt-BR", "pl"];
const STYLES = {
	monthYear: { month: "long", year: "numeric" },
	year: { year: "numeric" },
	weekday: { weekday: "long" },
	weekdayShort: { weekday: "short" },
	weekdayNarrow: { weekday: "narrow" },
	weekdayShortDay: { weekday: "short", month: "short", day: "numeric" },
	weekdayShortDayYear: { weekday: "short", month: "short", day: "numeric", year: "numeric" },
	weekdayLongDay: { weekday: "long", month: "long", day: "numeric" },
	monthDay: { month: "short", day: "numeric" },
	medium: { dateStyle: "medium" },
	full: { dateStyle: "full" },
};
const SINGLE_DIGIT_DAY = new Date(2026, 1, 3);

function partOf(formatter, date, type) {
	return formatter.formatToParts(date).find((part) => part.type === type)?.value;
}

function describe(language, options) {
	const formatter = new Intl.DateTimeFormat(language, options);
	const template = formatter
		.formatToParts(SINGLE_DIGIT_DAY)
		.map((part) => {
			if (part.type === "literal") return part.value;
			if (part.type === "day" && part.value.length === 2) return "{day2}";
			return `{${part.type}}`;
		})
		.join("");
	const months = Array.from({ length: 12 }, (_, month) =>
		partOf(formatter, new Date(2026, month, 10), "month"),
	);
	const weekdays = Array.from({ length: 7 }, (_, day) =>
		partOf(formatter, new Date(2026, 2, 1 + day), "weekday"),
	);
	return {
		template,
		months: months.filter((name) => name !== undefined),
		weekdays: weekdays.filter((name) => name !== undefined),
	};
}

const output = Object.fromEntries(
	LANGUAGES.map((language) => [
		language,
		Object.fromEntries(
			Object.entries(STYLES).map(([style, options]) => [style, describe(language, options)]),
		),
	]),
);
const target = path.join(__dirname, "..", "assets", "date-formats.json");
fs.writeFileSync(target, `${JSON.stringify(output, null, "\t")}\n`);
