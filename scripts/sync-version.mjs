import { readFileSync, writeFileSync } from "node:fs";

const read = (file) => readFileSync(file, "utf8");
const version = read("VERSION").trim();
if (!/^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/.test(version)) {
	throw new Error("Expected major.minor.patch in the root VERSION file");
}

const changes = new Map();
for (const file of ["package.json", "package-lock.json"]) {
	const data = JSON.parse(read(file));
	data.version = version;
	if (file === "package-lock.json") data.packages[""].version = version;
	changes.set(file, `${JSON.stringify(data, null, 2)}\n`);
}

function replaceVersion(text, pattern) {
	if (!pattern.test(text)) throw new Error(`Missing version for ${pattern}`);
	return text.replace(pattern, (_, prefix) => `${prefix}"${version}"`);
}

changes.set(
	"Cargo.toml",
	replaceVersion(
		read("Cargo.toml"),
		/(\[workspace\.package\]\nversion = )"[^"]+"/,
	),
);
let lock = read("Cargo.lock");
for (const name of ["koin", "koin-desktop"]) {
	lock = replaceVersion(
		lock,
		new RegExp(`(name = "${name}"\nversion = )"[^"]+"`),
	);
}
changes.set("Cargo.lock", lock);
for (const [file, contents] of changes) {
	if (read(file) !== contents) writeFileSync(file, contents);
}
