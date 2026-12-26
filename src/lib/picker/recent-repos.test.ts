import { beforeEach, describe, expect, it } from "vitest";
import { FakePreferences } from "../../__tests__/helpers/fake-preferences.js";
import {
	addRecentRepo,
	getRecentRepos,
	removeRecentRepo,
} from "./recent-repos.js";

const atlas = { name: "atlas", path: "/atlas" };
const beta = { name: "beta", path: "/beta" };

let preferences: FakePreferences;
beforeEach(() => {
	preferences = FakePreferences.install();
});

describe("recent repositories", () => {
	it("start empty", async () => {
		expect(await getRecentRepos()).toEqual([]);
	});

	it.each([
		{ saved: {}, name: "a record where the list was" },
		{ saved: "atlas", name: "text where the list was" },
	])("start empty after $name", async ({ saved }) => {
		preferences.saved.set("recent_repos", saved);

		expect(await getRecentRepos()).toEqual([]);
	});

	it("list the last one opened first", async () => {
		await addRecentRepo(atlas);
		await addRecentRepo(beta);

		expect(await getRecentRepos()).toEqual([beta, atlas]);
	});

	it("keep both of two opened together", async () => {
		await Promise.all([addRecentRepo(atlas), addRecentRepo(beta)]);

		expect(await getRecentRepos()).toEqual([beta, atlas]);
	});

	it("move one opened again to the front", async () => {
		await addRecentRepo(atlas);
		await addRecentRepo(beta);

		await addRecentRepo(atlas);

		expect(await getRecentRepos()).toEqual([atlas, beta]);
	});

	it("keep every one opened, however many", async () => {
		const opened = Array.from({ length: 25 }, (_, index) => ({
			name: `repo ${index}`,
			path: `/repo/${index}`,
		}));
		preferences.saved.set("recent_repos", opened);

		await addRecentRepo(atlas);

		expect(await getRecentRepos()).toEqual([atlas, ...opened]);
	});

	it("forget the one removed", async () => {
		await addRecentRepo(atlas);
		await addRecentRepo(beta);

		await removeRecentRepo("/atlas");

		expect(await getRecentRepos()).toEqual([beta]);
	});

	it("leave out a saved entry that names no repository", async () => {
		preferences.saved.set("recent_repos", [{ name: "nameless" }, 7, atlas]);

		expect(await getRecentRepos()).toEqual([atlas]);
	});
});
