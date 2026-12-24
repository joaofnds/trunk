import { describe, expect, it } from "vitest";
import {
	importsIn,
	importsUnder,
	ringsBetweenFolders,
} from "./folder-rings.js";

describe("the frontend's folders", () => {
	it.each(["src/lib", "src/components"])(
		"import each other one way in %s",
		(root) => {
			expect(ringsBetweenFolders(importsUnder(root))).toEqual([]);
		},
	);
});

describe(ringsBetweenFolders, () => {
	it("passes imports that all point one way", () => {
		const imports = [
			{ importer: "repo/view.ts", imported: "diff/rows.js" },
			{ importer: "repo/view.ts", imported: "invoke.js" },
			{ importer: "diff/rows.ts", imported: "diff/line.js" },
			{ importer: "diff/rows.ts", imported: "invoke.js" },
		];

		expect(ringsBetweenFolders(imports)).toEqual([]);
	});

	it("names every pair of a ring, however many folders it passes", () => {
		const imports = [
			{ importer: "repo/view.ts", imported: "diff/rows.js" },
			{ importer: "diff/rows.ts", imported: "review/thread.js" },
			{ importer: "review/thread.ts", imported: "repo/tab.js" },
		];

		expect(ringsBetweenFolders(imports)).toEqual([
			"repo -> diff in repo/view.ts",
			"diff -> review in diff/rows.ts",
			"review -> repo in review/thread.ts",
		]);
	});

	it("starts with the pair the fewest files import across", () => {
		const imports = [
			{ importer: "repo/tab.ts", imported: "diff/rows.js" },
			{ importer: "repo/view.ts", imported: "diff/line.js" },
			{ importer: "repo/view.ts", imported: "diff/rows.js" },
			{ importer: "diff/rows.ts", imported: "repo/tab.js" },
		];

		expect(ringsBetweenFolders(imports)).toEqual([
			"diff -> repo in diff/rows.ts",
			"repo -> diff in repo/tab.ts, repo/view.ts",
		]);
	});

	it("leaves out an import that leads into a ring from outside it", () => {
		const imports = [
			{ importer: "tabs/bar.ts", imported: "repo/view.js" },
			{ importer: "repo/view.ts", imported: "diff/rows.js" },
			{ importer: "diff/rows.ts", imported: "repo/tab.js" },
		];

		expect(ringsBetweenFolders(imports)).toEqual([
			"repo -> diff in repo/view.ts",
			"diff -> repo in diff/rows.ts",
		]);
	});

	it("counts a file at the root as a folder of its own", () => {
		const imports = [
			{ importer: "invoke.ts", imported: "updates/freeze.js" },
			{ importer: "updates/install.ts", imported: "invoke.js" },
		];

		expect(ringsBetweenFolders(imports)).toEqual([
			"invoke.ts -> updates in invoke.ts",
			"updates -> invoke.ts in updates/install.ts",
		]);
	});
});

describe(importsIn, () => {
	it.each([
		["a named import", `import { rows } from "../diff/rows.js";`],
		["a type import", `import type { Row } from "../diff/rows.js";`],
		["an import for its effects", `import "../diff/rows.js";`],
		[
			"an export of another file's names",
			`export { rows } from "../diff/rows.js";`,
		],
		[
			"an import as the code runs",
			`const load = () => import("../diff/rows.js");`,
		],
		["a type read from an import", `let rows: import("../diff/rows.js").Rows;`],
	])("reads %s", (_, source) => {
		expect(importsIn("repo/view.ts", { source })).toEqual([
			{ importer: "repo/view.ts", imported: "diff/rows.js" },
		]);
	});

	it("reads both scripts of a component and not its markup", () => {
		const source = `
			<script module lang="ts">import { rows } from "../diff/rows.js";</script>
			<script lang="ts">import Line from "./Line.svelte";</script>
			<p>import { hidden } from "../review/hidden.js";</p>
		`;

		expect(importsIn("repo/View.svelte", { source })).toEqual([
			{ importer: "repo/View.svelte", imported: "diff/rows.js" },
			{ importer: "repo/View.svelte", imported: "repo/Line.svelte" },
		]);
	});

	it("leaves out packages and files outside the tree", () => {
		const source = `
			import { onDestroy } from "svelte";
			import { invoke } from "../../lib/invoke.js";
		`;

		expect(importsIn("repo/view.ts", { source })).toEqual([]);
	});
});
