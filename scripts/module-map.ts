import { readFileSync } from "node:fs";

const MAP = readFileSync("docs/architecture/overview.md", "utf8");

export function listedUnder(heading: string): string[] {
	const section = MAP.split("\n## ").find((part) =>
		part.startsWith(`${heading}\n`),
	);
	if (section === undefined) return [];

	return section
		.split("\n")
		.filter((line) => line.startsWith("| `"))
		.flatMap((row) => row.split("|")[1]?.match(/[^`, ]+/g) ?? [])
		.map((name) => name.replace(/\/$/, ""))
		.toSorted();
}

export function foldersOf(files: readonly string[], parent: string): string[] {
	const folders = files
		.filter((file) => file.startsWith(parent))
		.map((file) => file.slice(parent.length).split("/"))
		.flatMap(([folder = "", ...inside]) => (inside.length > 0 ? [folder] : []));

	return Array.from(new Set(folders)).toSorted();
}
