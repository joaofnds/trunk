import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { repositoryFiles } from "./repository-files.js";

const MAP = readFileSync("docs/architecture/overview.md", "utf8");
const FILES = repositoryFiles();

function listedUnder(heading: string): string[] {
	const [, after = ""] = MAP.split(`\n## ${heading}\n`);
	const [section = ""] = after.split("\n## ");

	return section
		.split("\n")
		.filter((line) => line.startsWith("| `"))
		.flatMap((row) => row.split("|")[1]?.match(/[^`, ]+/g) ?? [])
		.map((name) => name.replace(/\/$/, ""))
		.toSorted();
}

function foldersOf(files: readonly string[], parent: string): string[] {
	const folders = files
		.filter((file) => file.startsWith(parent))
		.map((file) => file.slice(parent.length).split("/"))
		.flatMap(([folder = "", ...inside]) => (inside.length > 0 ? [folder] : []));

	return Array.from(new Set(folders)).toSorted();
}

describe("the map of the code", () => {
	it("lists every crate", () => {
		const crates = FILES.filter((file) =>
			/^src-tauri\/(?:[\w-]+\/)?Cargo\.toml$/.test(file),
		).map((file) => file.replace(/\/Cargo\.toml$/, ""));

		expect(listedUnder("The crates")).toEqual(crates.toSorted());
	});

	it("lists every folder of the application that holds more than tests", () => {
		const code = FILES.filter((file) => !/\/tests(?:\.rs$|\/)/.test(file));

		expect(listedUnder("The application")).toEqual(
			foldersOf(code, "src-tauri/src/"),
		);
	});

	it("lists every feature of the window", () => {
		const code = FILES.filter((file) => !file.includes("/__tests__/"));
		const features = [
			...foldersOf(code, "src/components/"),
			...foldersOf(code, "src/lib/"),
		];

		expect(listedUnder("The window")).toEqual(
			Array.from(new Set(features)).toSorted(),
		);
	});
});
