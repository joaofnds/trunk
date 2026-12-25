import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { needlessExports } from "./needless-exports.js";
import { repositoryFiles } from "./repository-files.js";

/** A generated file, the text a fixture repository holds, and a configuration
 *  file, whose export its tool reads. */
const NOT_WRITTEN_TO_BE_IMPORTED =
	/^src\/lib\/(?:command-arguments|command-replies|event-payloads)\.ts |__fixtures__|^src-tauri\/fixtures\/content\/|^[\w.]+\.config\.ts /;

describe("needlessExports", () => {
	it.each([
		"export interface Kept {}",
		"export type Kept = string;",
		"export const Kept = 1;",
		"export class Kept {}",
		"export abstract class Kept {}",
		"export function Kept() {}",
		"export async function Kept() {}",
	])("names what no other file does in %s", (source) => {
		const sources = new Map([
			["kept.ts", source],
			["other.ts", "const other = 1;"],
		]);

		expect(needlessExports(sources)).toEqual(["kept.ts exports Kept"]);
	});

	it("leaves out what another file names", () => {
		const sources = new Map([
			["taken.ts", "export const taken = 1;"],
			["taker.ts", 'import { taken } from "./taken.js";'],
		]);

		expect(needlessExports(sources)).toEqual([]);
	});

	it("does not count a comment as naming it", () => {
		const sources = new Map([
			["kept.ts", "export const kept = 1;"],
			["other.ts", "/** Reads like kept. */\n// kept\nconst other = 1;"],
		]);

		expect(needlessExports(sources)).toEqual(["kept.ts exports kept"]);
	});

	it("reads a type exported from a component", () => {
		const sources = new Map([
			["Field.svelte", "<script module>\n\texport type Tone = string;\n"],
		]);

		expect(needlessExports(sources)).toEqual(["Field.svelte exports Tone"]);
	});
});

describe("the repository", () => {
	it("exports nothing that only its own file names", () => {
		const sources = new Map(
			repositoryFiles()
				.filter((path) => /\.(?:ts|js|svelte)$/.test(path))
				.map((path) => [path, readFileSync(path, "utf8")]),
		);

		const needless = needlessExports(sources).filter(
			(found) => !NOT_WRITTEN_TO_BE_IMPORTED.test(found),
		);

		expect(needless).toEqual([]);
	});
});
