import { describe, expect, it } from "vitest";
import { sourcesUnder } from "./frontend-sources.js";
import { sharedNames } from "./shared-names.js";

describe("the frontend's types", () => {
	it("have one name each within a feature", () => {
		expect(sharedNames(sourcesUnder("src"))).toEqual([]);
	});
});

describe(sharedNames, () => {
	it("names two types that files of one folder call the same", () => {
		const sources = new Map([
			["lib/repo/places.ts", "export interface Place { at: number }"],
			["lib/repo/tab.ts", "type Place = string;"],
		]);

		expect(sharedNames(sources)).toEqual([
			"repo calls both lib/repo/places and lib/repo/tab Place",
		]);
	});

	it.each([
		["an interface", "interface Place { at: number }"],
		["a class", "class Place {}"],
		["an abstract class", "abstract class Place {}"],
		["an enum", "enum Place { Top }"],
	])("reads %s", (_, declaration) => {
		const sources = new Map([
			["lib/repo/places.ts", "export type Place = string;"],
			["lib/repo/tab.ts", declaration],
		]);

		expect(sharedNames(sources)).toHaveLength(1);
	});

	it("counts a component with the modules of its feature", () => {
		const sources = new Map([
			["lib/repo/places.ts", "export type Place = string;"],
			[
				"components/repo/Tab.svelte",
				'<script lang="ts">type Place = number;</script>',
			],
		]);

		expect(sharedNames(sources)).toEqual([
			"repo calls both components/repo/Tab.svelte and lib/repo/places Place",
		]);
	});

	it("counts a type a file imports from another folder", () => {
		const sources = new Map([
			["lib/diff/rows.ts", "export type Row = string;"],
			["lib/diff/blocks.ts", 'import type { Row } from "../replies.js";'],
		]);

		expect(sharedNames(sources)).toEqual([
			"diff calls both lib/diff/rows and lib/replies Row",
		]);
	});

	it("passes an import that takes another name", () => {
		const sources = new Map([
			["lib/diff/rows.ts", "export type Row = string;"],
			[
				"lib/diff/blocks.ts",
				'import type { Row as Block } from "../replies.js";',
			],
		]);

		expect(sharedNames(sources)).toEqual([]);
	});

	it("passes one type that several files import", () => {
		const sources = new Map([
			["lib/repo/places.ts", "export type Place = string;"],
			["lib/repo/tab.ts", 'import type { Place } from "./places.js";'],
			[
				"components/repo/Tab.svelte",
				'<script lang="ts">import type { Place } from "../../lib/repo/places.js";</script>',
			],
		]);

		expect(sharedNames(sources)).toEqual([]);
	});

	it("names two exported functions", () => {
		const sources = new Map([
			["lib/history/credits.ts", "export function sameVersion() {}"],
			["lib/history/shown.ts", "export const sameVersion = () => {};"],
		]);

		expect(sharedNames(sources)).toEqual([
			"history calls both lib/history/credits and lib/history/shown sameVersion",
		]);
	});

	it("passes a function kept to its file and the methods a component offers", () => {
		const sources = new Map([
			["lib/diff/steps.ts", "export function step() {}"],
			["lib/diff/find.ts", "function step() {}"],
			[
				"components/diff/Find.svelte",
				'<script lang="ts">export function step() {}</script>',
			],
		]);

		expect(sharedNames(sources)).toEqual([]);
	});

	it("passes files that belong to no feature", () => {
		const sources = new Map([
			["lib/dialog.ts", "export const open = 1;"],
			["drive-dialog.ts", "export const open = 2;"],
		]);

		expect(sharedNames(sources)).toEqual([]);
	});

	it("passes types that each file keeps to itself", () => {
		const sources = new Map([
			[
				"components/repo/Tab.svelte",
				'<script lang="ts">interface Props {}</script>',
			],
			[
				"components/repo/Bar.svelte",
				'<script lang="ts">interface Props {}</script>',
			],
		]);

		expect(sharedNames(sources)).toEqual([]);
	});

	it("passes one name in two features", () => {
		const sources = new Map([
			["lib/repo/places.ts", "export type Place = string;"],
			["lib/tabs/slots.ts", "export type Place = number;"],
		]);

		expect(sharedNames(sources)).toEqual([]);
	});
});
