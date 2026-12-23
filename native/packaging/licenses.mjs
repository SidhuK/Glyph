import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const NATIVE = join(dirname(fileURLToPath(import.meta.url)), "..");
const ALLOWED = new Set([
	"0BSD",
	"Apache-2.0",
	"Apache-2.0 WITH LLVM-exception",
	"BSD-2-Clause",
	"BSD-3-Clause",
	"BSL-1.0",
	"CC0-1.0",
	"CDLA-Permissive-2.0",
	"ISC",
	"MIT",
	"MIT-0",
	"MPL-2.0",
	"NCSA",
	"OFL-1.1",
	"Unicode-3.0",
	"Unicode-DFS-2016",
	"Unlicense",
	"Zlib",
	"bzip2-1.0.6",
]);
const NOTICE = /^(licen[cs]e|copying|notice|copyright|unlicense)/i;
const RULE = "=".repeat(78);
const VENDORED = join(NATIVE, "vendor/markraft");
const MIT = `Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.`;
const BSD = `Redistribution and use in source and binary forms, with or without modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright notice, this list of conditions and the following disclaimer in the documentation and/or other materials provided with the distribution.

3. Neither the name of the copyright holder nor the names of its contributors may be used to endorse or promote products derived from this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.`;
const MPL =
	"The source code of this package is available at the address above under the Mozilla Public License 2.0: https://mozilla.org/MPL/2.0/";

const [target] = process.argv.slice(2);
if (!target) throw new Error("usage: licenses.mjs TARGET");

function cargo(...args) {
	return execFileSync("cargo", args, {
		cwd: NATIVE,
		encoding: "utf8",
		maxBuffer: 256 * 1024 * 1024,
	});
}

function isAllowed(expression) {
	const terms = expression.replaceAll("/", " OR ").replace(/[()]/g, " ");
	return terms
		.split(/\s+AND\s+/)
		.every((group) => group.split(/\s+OR\s+/).some((term) => ALLOWED.has(term.trim())));
}

function shippedPackages() {
	const tree = cargo(
		"tree",
		"--locked",
		"-p",
		"glyph-app",
		"--target",
		target,
		"-e",
		"normal",
		"--prefix",
		"none",
		"-f",
		"{p}",
	);
	return new Set(
		tree
			.split("\n")
			.map((line) => /^(\S+) v(\S+)/.exec(line))
			.filter(Boolean)
			.map(([, name, version]) => `${name}@${version}`),
	);
}

function notices(folder) {
	return readdirSync(folder)
		.filter((name) => NOTICE.test(name))
		.map((name) => join(folder, name))
		.filter((path) => statSync(path).isFile())
		.map((path) => readFileSync(path, "utf8").trim());
}

function standardNotice({ name, version, license, authors }) {
	const holder = authors.length > 0 ? authors.join(", ") : `the ${name} authors`;
	if (/\bMIT\b/.test(license)) return `Copyright (c) ${holder}\n\n${MIT}`;
	if (license === "BSD-3-Clause") return `Copyright (c) ${holder}\n\n${BSD}`;
	if (license === "MPL-2.0") return MPL;
	throw new Error(`${name} ${version} (${license}) ships no licence text`);
}

function packageNotices(details) {
	const folder = dirname(details.manifest_path);
	if (folder.startsWith(VENDORED)) return notices(VENDORED);
	const found = notices(folder);
	return found.length > 0 ? found : [standardNotice(details)];
}

const shipped = shippedPackages();
const metadata = JSON.parse(
	cargo("metadata", "--locked", "--format-version", "1", "--filter-platform", target),
);
const own = new Set(["glyph-app", "glyph-core"]);
const packages = metadata.packages
	.filter(({ name, version }) => shipped.has(`${name}@${version}`) && !own.has(name))
	.sort((a, b) => a.name.localeCompare(b.name) || a.version.localeCompare(b.version));

const refused = packages.filter(({ license }) => !license || !isAllowed(license));
if (refused.length > 0) {
	const names = refused.map(({ name, version, license }) => `${name} ${version}: ${license}`);
	throw new Error(`these packages need a licence decision:\n${names.join("\n")}`);
}

const texts = new Map();
for (const details of packages) {
	const { name, version, license, repository } = details;
	const title = `${name} ${version} (${license})${repository ? `\n${repository}` : ""}`;
	for (const text of packageNotices(details)) {
		texts.set(text, [...(texts.get(text) ?? []), title]);
	}
}

const bundled = {
	"Excalidraw and the packages of the canvas page": "crates/glyph-app/assets/canvas/licenses.md",
	"Geist typeface": "crates/glyph-app/assets/fonts/Geist-OFL.txt",
	"JetBrains Mono typeface": "crates/glyph-app/assets/fonts/JetBrainsMono-OFL.txt",
	"Assistant animations": "crates/glyph-app/src/ai/orb/LICENSE.txt",
};
for (const [title, path] of Object.entries(bundled)) {
	texts.set(readFileSync(join(NATIVE, path), "utf8").trim(), [title]);
}
texts.set(`Copyright (c) Hugeicons\n\n${MIT}`, ["Hugeicons free icons (MIT)\nhttps://hugeicons.com"]);

const sections = [...texts].map(([text, titles]) => `${titles.join("\n")}\n\n${text}\n`);
process.stdout.write(
	`Glyph includes the software listed here.\n\n${sections.join(`\n${RULE}\n`)}`,
);
