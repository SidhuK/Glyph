import { execFileSync } from "node:child_process";
import { cpSync, mkdirSync, readFileSync, rmSync } from "node:fs";
import path from "node:path";

const MARKER = "<!-- glyph-visual-changes -->";
const PUSH_ATTEMPTS = 4;
const { GITHUB_REPOSITORY, BRANCH, COMMIT, PR_NUMBER, RUN_ID, RUN_URL } = process.env;
const [resultDir, assetsDir] = process.argv.slice(2);

const run = (command, args, input) => execFileSync(command, args, { encoding: "utf8", input });
const git = (...args) => run("git", ["-C", assetsDir, ...args]);
const api = (method, endpoint, body) =>
	run("gh", ["api", "-X", method, endpoint, "--input", "-"], JSON.stringify(body));

const { total, changed } = JSON.parse(readFileSync(path.join(resultDir, "result.json"), "utf8"));
const invalidName = changed.find((name) => !/^[a-z]+(-[a-z]+)*$/.test(name));
if (invalidName !== undefined) throw new Error(`Unexpected screen name: ${invalidName}`);

const branchFolder = `${BRANCH}/visual-changes`;
const folder = `${branchFolder}/${COMMIT.slice(0, 8)}-${RUN_ID}`;

function publishImages() {
	rmSync(path.join(assetsDir, branchFolder), { recursive: true, force: true });
	if (changed.length > 0) mkdirSync(path.join(assetsDir, folder), { recursive: true });
	for (const name of changed) {
		for (const side of ["before", "after"]) {
			const file = `${name}-${side}.webp`;
			cpSync(path.join(resultDir, file), path.join(assetsDir, folder, file));
		}
	}
	git("add", "--all");
	if (!git("status", "--porcelain")) return;
	git("config", "user.name", "github-actions[bot]");
	git("config", "user.email", "41898282+github-actions[bot]@users.noreply.github.com");
	git("commit", "--quiet", "-m", `Update visual changes for #${PR_NUMBER}`);
	for (let attempt = 1; ; attempt += 1) {
		try {
			git("push", "--quiet", "origin", "HEAD:pr-assets");
			return;
		} catch (error) {
			if (attempt === PUSH_ATTEMPTS) throw error;
			git("fetch", "--quiet", "--depth=1", "origin", "pr-assets");
			git("rebase", "--quiet", "--onto", "FETCH_HEAD", "HEAD~1");
		}
	}
}

function commentBody() {
	const footer = `<sub>Commit ${COMMIT.slice(0, 8)} · Linux preview, so no macOS title bar or vibrancy · [Run](${RUN_URL})</sub>`;
	if (changed.length === 0) {
		return `${MARKER}\n### Visual changes\n\nNone of the ${total} screens changed.\n\n${footer}`;
	}
	const image = (name, side) => {
		const url = `https://raw.githubusercontent.com/${GITHUB_REPOSITORY}/pr-assets/${folder}/${name}-${side}.webp`;
		return `![${name} ${side}](${encodeURI(url)})`;
	};
	const pairs = changed.map(
		(name) =>
			`**${name.replaceAll("-", ", ")}**\n\n| Before | After |\n| --- | --- |\n| ${image(name, "before")} | ${image(name, "after")} |`,
	);
	return `${MARKER}\n### Visual changes\n\n${changed.length} of ${total} screens changed.\n\n${pairs.join("\n\n")}\n\n${footer}`;
}

function existingCommentId() {
	const ids = run("gh", [
		"api",
		"--paginate",
		`repos/${GITHUB_REPOSITORY}/issues/${PR_NUMBER}/comments`,
		"--jq",
		`.[] | select(.user.login == "github-actions[bot]" and (.body | startswith("${MARKER}"))) | .id`,
	]);
	return ids.split("\n")[0];
}

publishImages();
const commentId = existingCommentId();
if (commentId) {
	api("PATCH", `repos/${GITHUB_REPOSITORY}/issues/comments/${commentId}`, { body: commentBody() });
} else if (changed.length > 0) {
	api("POST", `repos/${GITHUB_REPOSITORY}/issues/${PR_NUMBER}/comments`, { body: commentBody() });
}
