import { beforeEach, describe, expect, it } from "vitest";
import { FakePreferences } from "../../__tests__/helpers/fake-preferences.js";
import { type MachineMemory, NO_MACHINES } from "./machine-groups.js";
import { openTabSession } from "./tab-session.js";
import type { ClosedGroup, TabGroup } from "./tab-strip.js";
import type { PersistedTab } from "./tab-types.js";

let preferences: FakePreferences;
beforeEach(() => {
	preferences = FakePreferences.install();
});

describe("openTabSession", () => {
	const atlas = { id: "atlas", repoPath: "/atlas", repoName: "atlas" };
	const work: TabGroup = {
		id: "work",
		name: "Work",
		color: 3,
		folded: true,
		members: ["atlas"],
	};

	const delta: MachineMemory = {
		groups: [{ machine: "delta", group: "work", color: 3 }],
		ungrouped: ["echo"],
		placed: ["tailnet://delta/home/me/api"],
	};

	const beta = { id: "beta", repoPath: "/beta", repoName: "beta" };
	const done: ClosedGroup<PersistedTab> = {
		id: "done",
		name: "Done",
		color: 5,
		after: "atlas",
		tabs: [beta],
	};

	it("restores the groups saved with the tabs", async () => {
		const saved = await openTabSession();
		await saved.save({
			tabs: [atlas],
			groups: [work],
			closed: [done],
			machines: delta,
			activeTabId: "atlas",
		});

		const session = await openTabSession();

		expect(session).toMatchObject({
			groups: [work],
			closed: [done],
			machines: delta,
		});
	});

	describe("when a newer version saved more beside the groups", () => {
		it("keeps it through a save", async () => {
			preferences.saved.set("open_tabs", [atlas]);
			preferences.saved.set("tab_groups", { groups: [work], byMachine: true });

			const session = await openTabSession();
			await session.save({
				tabs: [atlas],
				groups: [],
				closed: [],
				machines: NO_MACHINES,
				activeTabId: "atlas",
			});

			expect(preferences.saved.get("tab_groups")).toEqual({
				groups: [],
				closed: [],
				machines: NO_MACHINES,
				byMachine: true,
			});
		});
	});

	it("saves the closed groups it is given over the ones it read", async () => {
		preferences.saved.set("open_tabs", [atlas]);
		preferences.saved.set("tab_groups", { groups: [], closed: [done] });

		const session = await openTabSession();
		await session.save({
			tabs: [atlas],
			groups: [],
			closed: [],
			machines: NO_MACHINES,
			activeTabId: "atlas",
		});

		expect(preferences.saved.get("tab_groups")).toEqual({
			groups: [],
			closed: [],
			machines: NO_MACHINES,
		});
	});

	describe("when the file was written before groups", () => {
		it("restores every tab ungrouped", async () => {
			preferences.saved.set("open_tabs", [atlas]);

			const session = await openTabSession();

			expect(session).toMatchObject({ tabs: [atlas], groups: [], closed: [] });
		});
	});

	describe("when the file was written before machine groups", () => {
		it("says no machine was remembered, so the tabs gather", async () => {
			preferences.saved.set("open_tabs", [atlas]);
			preferences.saved.set("tab_groups", { groups: [work], closed: [] });

			const session = await openTabSession();

			expect(session.machines).toBeUndefined();
		});
	});

	describe("when a remembered machine will not read", () => {
		const [kept] = delta.groups;

		it.each([
			{ flaw: "a color past the eight lanes", entry: { ...kept, color: 8 } },
			{ flaw: "no machine", entry: { ...kept, machine: undefined } },
			{ flaw: "an empty machine", entry: { ...kept, machine: "" } },
			{ flaw: "a group that is not an id", entry: { ...kept, group: 1 } },
		])("forgets the machine with $flaw", async ({ entry }) => {
			preferences.saved.set("tab_groups", {
				machines: { ...delta, groups: [entry] },
			});

			const session = await openTabSession();

			expect(session.machines).toEqual({ ...delta, groups: [] });
		});

		it("forgets a machine an earlier entry named", async () => {
			const again = { ...kept, group: "other", color: 6 };
			preferences.saved.set("tab_groups", {
				machines: { ...delta, groups: [kept, again] },
			});

			const session = await openTabSession();

			expect(session.machines?.groups).toEqual([kept]);
		});

		it("keeps only the machines and repositories that are names", async () => {
			preferences.saved.set("tab_groups", {
				machines: { groups: [], ungrouped: ["echo", 2], placed: [null, "/a"] },
			});

			const session = await openTabSession();

			expect(session.machines).toEqual({
				groups: [],
				ungrouped: ["echo"],
				placed: ["/a"],
			});
		});

		it("remembers no machine when the memory is not a record", async () => {
			preferences.saved.set("tab_groups", { machines: "delta" });

			const session = await openTabSession();

			expect(session.machines).toEqual(NO_MACHINES);
		});
	});

	describe("when a saved group will not read", () => {
		it.each([
			{ flaw: "a color past the eight lanes", group: { ...work, color: 8 } },
			{ flaw: "no name", group: { ...work, name: undefined } },
			{ flaw: "a member that is not an id", group: { ...work, members: [1] } },
			{ flaw: "an empty id", group: { ...work, id: "" } },
		])("drops the group with $flaw", async ({ group }) => {
			preferences.saved.set("open_tabs", [atlas]);
			preferences.saved.set("tab_groups", { groups: [group] });

			const session = await openTabSession();

			expect(session.groups).toEqual([]);
		});

		it("drops a group whose id an earlier group took", async () => {
			const copy = { ...work, name: "Copy", members: ["other"] };
			preferences.saved.set("open_tabs", [atlas]);
			preferences.saved.set("tab_groups", { groups: [work, copy] });

			const session = await openTabSession();

			expect(session.groups).toEqual([work]);
		});
	});

	describe("when a saved closed group will not read", () => {
		it.each([
			{ flaw: "a color past the eight lanes", group: { ...done, color: 8 } },
			{ flaw: "no name", group: { ...done, name: undefined } },
			{ flaw: "an anchor that is not an id", group: { ...done, after: 1 } },
			{ flaw: "no anchor", group: { ...done, after: undefined } },
			{ flaw: "tabs that are not a list", group: { ...done, tabs: beta } },
			{ flaw: "no tab that reads", group: { ...done, tabs: [{ id: 1 }] } },
			{ flaw: "an empty id", group: { ...done, id: "" } },
			{ flaw: "the id of an open group", group: { ...done, id: "work" } },
		])("drops the closed group with $flaw", async ({ group }) => {
			preferences.saved.set("open_tabs", [atlas]);
			preferences.saved.set("tab_groups", { groups: [work], closed: [group] });

			const session = await openTabSession();

			expect(session.closed).toEqual([]);
		});

		it("drops a closed group whose id an earlier closed group took", async () => {
			const copy = { ...done, name: "Copy" };
			preferences.saved.set("open_tabs", [atlas]);
			preferences.saved.set("tab_groups", { groups: [], closed: [done, copy] });

			const session = await openTabSession();

			expect(session.closed).toEqual([done]);
		});

		it("keeps the group without a tab that will not read", async () => {
			const flawed = { ...done, tabs: [{ id: "gone" }, beta] };
			preferences.saved.set("open_tabs", [atlas]);
			preferences.saved.set("tab_groups", { groups: [], closed: [flawed] });

			const session = await openTabSession();

			expect(session.closed).toEqual([done]);
		});
	});
});
