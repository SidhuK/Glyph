import { readFileSync } from "node:fs";

const DOWNLOADS = "https://github.com/SidhuK/Glyph/releases/download";

const [version, signaturePath] = process.argv.slice(2);
if (!version || !signaturePath) {
	throw new Error("usage: manifest.mjs VERSION SIGNATURE_FILE");
}

const signature = readFileSync(signaturePath, "utf8").trim();
if (!Buffer.from(signature, "base64").toString("utf8").startsWith("untrusted comment:")) {
	throw new Error(`${signaturePath} is not an update signature`);
}

const build = {
	signature,
	url: `${DOWNLOADS}/v${version}/Glyph_aarch64.app.tar.gz`,
};

process.stdout.write(
	`${JSON.stringify(
		{
			version,
			notes: process.env.RELEASE_NOTES ?? "",
			pub_date: new Date().toISOString(),
			platforms: { "darwin-aarch64": build, "darwin-aarch64-app": build },
		},
		null,
		2,
	)}\n`,
);
