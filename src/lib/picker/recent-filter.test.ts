import { describe, expect, it } from "vitest";
import { matchedPaths } from "../../__tests__/helpers/picker/matched-paths.js";
import { matchRecents } from "./recent-filter.js";

const lms = { path: "~/code/livefire/lms/api" };
const runsmith = { path: "~/code/runsmith/api" };
const astro = { path: "~/code/astro/api" };
const trunk = { path: "~/code/trunk" };

describe(matchRecents, () => {
	it("lists every repository in recency order, unmarked, for an empty search", () => {
		const matched = matchRecents([trunk, lms], (repo) => repo.path, "  ");

		expect(matched).toEqual([
			{ repo: trunk, marks: [] },
			{ repo: lms, marks: [] },
		]);
	});

	it("matches the letters of the search in order, with gaps between them", () => {
		expect(matchedPaths([trunk, lms, runsmith], "lvfapi")).toEqual([lms.path]);
	});

	it("matches each word of the search anywhere in the path", () => {
		expect(matchedPaths([runsmith, astro, lms], "livefire api")).toEqual([
			lms.path,
		]);
		expect(matchedPaths([runsmith, astro, lms], "api livefire")).toEqual([
			lms.path,
		]);
	});

	it("ignores case unless the search holds a capital", () => {
		const shouting = { path: "~/code/Trunk" };

		expect(matchedPaths([trunk, shouting], "trunk")).toEqual([
			trunk.path,
			shouting.path,
		]);
		expect(matchedPaths([trunk, shouting], "Trunk")).toEqual([shouting.path]);
	});

	it("ranks a match in the repository's own name above one in its folders", () => {
		const apiTools = { path: "~/api-tools/trunk" };

		expect(matchedPaths([apiTools, astro], "api")).toEqual([
			astro.path,
			apiTools.path,
		]);
	});

	it("ranks a tighter match above a scattered one", () => {
		const scattered = { path: "~/t/r/u/n/k" };

		expect(matchedPaths([scattered, trunk], "trunk")).toEqual([
			trunk.path,
			scattered.path,
		]);
	});

	it("keeps recency order among repositories that match alike", () => {
		expect(matchedPaths([runsmith, lms, astro], "api")).toEqual([
			runsmith.path,
			lms.path,
			astro.path,
		]);
	});

	it("marks where the search's letters are in the path it shows", () => {
		const [matched] = matchRecents([trunk], (repo) => repo.path, "trk");

		expect(matched.marks).toEqual([7, 8, 11]);
	});
});
