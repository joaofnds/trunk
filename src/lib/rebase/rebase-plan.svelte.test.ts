import { afterEach, beforeEach, describe, expect, it } from "vitest";
import type { RebaseAction } from "../command-arguments.js";
import { RebasePlan } from "./rebase-plan.svelte.js";

/** Oldest first, as git replays them. */
const COMMITS = ["oldest", "middle", "newest"].map((oid) => ({
	oid,
	short_oid: oid.slice(0, 7),
	summary: `the ${oid}`,
	author_name: "Ada",
	author_timestamp: 1_700_000_000,
}));

describe("RebasePlan", () => {
	let plan: RebasePlan;
	let dispose: () => void;

	beforeEach(() => {
		dispose = $effect.root(() => {
			plan = new RebasePlan({ commits: () => COMMITS, onfocus: () => {} });
		});
	});

	afterEach(() => dispose());

	/** Gives each commit its action, newest first as the plan lists them. */
	function decide(...actions: readonly RebaseAction[]) {
		for (const [index, action] of actions.entries()) {
			plan.act(plan.items[index].oid, action);
		}
	}

	it("hands git the commits oldest first", () => {
		plan.move(0, 2);

		expect(plan.steps.map(({ oid }) => oid)).toEqual([
			"newest",
			"oldest",
			"middle",
		]);
	});

	it.each<{ actions: readonly RebaseAction[]; problem: unknown }>([
		{ actions: ["pick", "pick", "pick"], problem: null },
		{ actions: ["squash", "drop", "pick"], problem: null },
		{
			actions: ["pick", "pick", "squash"],
			problem: { index: 2, message: "Cannot squash the first commit" },
		},
		{
			actions: ["pick", "squash", "drop"],
			problem: { index: 1, message: "Cannot squash the first commit" },
		},
		{
			actions: ["drop", "drop", "drop"],
			problem: { index: 2, message: "Cannot drop all commits" },
		},
	])("finds $problem in $actions", ({ actions, problem }) => {
		decide(...actions);

		expect(plan.problem).toEqual(problem);
	});

	describe("counts as changed", () => {
		it("while a commit's action differs from git's", () => {
			decide("drop");
			const dropped = plan.changed;
			decide("pick");

			expect(dropped).toBe(true);
			expect(plan.changed).toBe(false);
		});

		it("while a commit is out of its place", () => {
			plan.move(0, 1);
			const moved = plan.changed;
			plan.move(1, 0);

			expect(moved).toBe(true);
			expect(plan.changed).toBe(false);
		});

		it("until it is reset", () => {
			plan.write("middle", {
				message: "reworded\n\nbody",
				summary: "reworded",
			});

			plan.reset();

			expect(plan.changed).toBe(false);
			expect(plan.items[1].newMessage).toBeNull();
		});
	});

	it("keeps its order while only the actions change", () => {
		const { order } = plan;

		decide("drop", "squash");

		expect(plan.order).toBe(order);
	});

	it("stays as it is when a commit at either end is moved past it", () => {
		plan.move(0, -1);
		plan.move(2, 3);

		expect(plan.changed).toBe(false);
	});
});
