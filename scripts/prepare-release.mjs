import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import "./sync-version.mjs";

const git = (...args) => execFileSync("git", args, { encoding: "utf8" }).trim();
const tag = `v${readFileSync("VERSION", "utf8").trim()}`;
const releases = new Set(readFileSync(0, "utf8").split(/\r?\n/));

if (releases.has(tag)) {
	console.log("publish=false");
} else {
	const tags = git("tag", "--list", "v*").split("\n");
	if (
		tags.includes(tag) &&
		git("rev-list", "-1", tag) !== git("rev-parse", "HEAD")
	) {
		throw new Error(`${tag} already points to a different commit`);
	}
	const previous = git("tag", "--merged", "HEAD", "--sort=-version:refname")
		.split("\n")
		.find((name) => /^v\d+\.\d+\.\d+$/.test(name) && releases.has(name));
	const range = previous ? `${previous}..HEAD` : "HEAD";
	const sections = new Map(
		Object.entries({
			feat: "Features",
			fix: "Bug fixes",
			perf: "Performance",
			refactor: "Refactoring",
			docs: "Documentation",
			test: "Tests",
			build: "Build",
			ci: "CI",
			chore: "Maintenance",
		}),
	);
	const notes = new Map();
	for (const subject of git("log", range, "--no-merges", "--format=%s").split(
		"\n",
	)) {
		const match = /^([a-z]+)(?:\([^)]+\))?(!)?:\s+(.+)$/.exec(subject);
		if (!match) continue;
		const [, type, breaking, message] = match;
		const items = notes.get(type) ?? [];
		items.push(`- ${breaking ? "**Breaking change** " : ""}${message}`);
		notes.set(type, items);
	}
	const readme = readFileSync(new URL("../README.md", import.meta.url), "utf8");
	const install = readme
		.split(/(?=^## )/m)
		.find((section) => section.startsWith("## Install on macOS\n"));
	if (!install)
		throw new Error("Missing macOS installation instructions in README.md");
	const body = [install.trim()];
	for (const [type, title] of sections) {
		if (notes.has(type))
			body.push(`## ${title}\n\n${notes.get(type).join("\n")}`);
	}
	if (previous)
		body.push(
			`[Full changelog](https://github.com/${process.env.GITHUB_REPOSITORY}/compare/${previous}...${tag})`,
		);
	writeFileSync("release-notes.md", `${body.join("\n\n")}\n`);
	console.log(`tag=${tag}\npublish=true`);
}
