const fs = require("node:fs");
const path = require("node:path");

const LANGUAGES = ["en", "es", "ja", "de", "fr", "ko", "pt-BR", "pl"];
const UNITS = ["day", "hour", "minute"];
const NAMED_DISTANCE = 2;
const SAMPLES = [1, 2, 3, 5, 7, 21, 100, 1000000];

function describe(language, unit) {
	const named = new Intl.RelativeTimeFormat(language, { numeric: "auto" });
	const counted = new Intl.RelativeTimeFormat(language, { numeric: "always" });
	const plural = new Intl.PluralRules(language);
	const names = {};
	for (let offset = -NAMED_DISTANCE; offset <= NAMED_DISTANCE; offset += 1) {
		const text = named.format(offset, unit);
		if (offset === 0 || text !== counted.format(offset, unit)) names[offset] = text;
	}
	const forms = (sign) =>
		Object.fromEntries(
			SAMPLES.map((count) => [
				plural.select(count),
				counted
					.formatToParts(sign * count, unit)
					.map((piece) => (piece.type === "integer" ? "{n}" : piece.type === "group" ? "" : piece.value))
					.join("")
					.replace(/(\{n\})+/, "{n}"),
			]),
		);
	return { names, past: forms(-1), future: forms(1) };
}

const output = Object.fromEntries(
	LANGUAGES.map((language) => [
		language,
		Object.fromEntries(UNITS.map((unit) => [unit, describe(language, unit)])),
	]),
);
const target = path.join(__dirname, "..", "assets", "relative-times.json");
fs.writeFileSync(target, `${JSON.stringify(output, null, "\t")}\n`);
