import type { RepoSpec } from "../app/harness/host-client.js";
import { BEFORE, FILE } from "./sample-diffs.js";

export const coveredLines = (lines: string[]) =>
	lines.map((line, index) => ({
		line,
		reachesEdge: index < lines.length - 1,
	}));

export const greeting = (body: string) => [
	"function greet() {",
	'    const name = "app";',
	body,
	"",
	"    return name;",
	"}",
];

export const addedLines = (lines: string[]): RepoSpec => ({
	steps: [
		{ step: "file", path: FILE, content: BEFORE },
		{ step: "commit", message: "base" },
		{
			step: "file",
			path: FILE,
			content: `${BEFORE}\n${lines.join("\n")}\n`,
		},
	],
});
