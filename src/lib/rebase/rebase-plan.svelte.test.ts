import { afterEach, beforeEach, describe, expect, it } from "vitest";
import {
	decideSteps,
	stepMessages,
} from "../../__tests__/helpers/rebase/planned-steps.js";
import type { RebaseAction } from "../command-arguments.js";
import { RebasePlan } from "./rebase-plan.svelte.js";

const COMMITS = ["oldest", "middle", "newest"].map((oid) => ({
	oid,
	short_oid: oid.slice(0, 7),
	summary: `the ${oid}`,
	message: `the ${oid}\n`,
	author_name: "Ada",
	author_timestamp: 1_700_000_000,
}));

describe(RebasePlan, () => {
	let commits = $state.raw(COMMITS);
	let plan: RebasePlan;
	let dispose: () => void;

	beforeEach(() => {
		commits = COMMITS;
		dispose = $effect.root(() => {
			plan = new RebasePlan({ commits: () => commits, onfocus: () => {} });
		});
	});

	afterEach(() => dispose());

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
		decideSteps(plan, ...actions);

		expect(plan.problem).toEqual(problem);
	});

	describe("counts as changed", () => {
		it("while a commit's action differs from git's", () => {
			decideSteps(plan, "drop");
			const dropped = plan.changed;
			decideSteps(plan, "pick");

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
			plan.write({ oid: "middle", message: "reworded\n\nbody" });

			plan.reset();

			expect(plan.changed).toBe(false);
			expect(plan.messageAt(1).shown).toBe("the middle");
		});
	});

	describe("the messages it hands git", () => {
		it("are git's own until one is written", () => {
			decideSteps(plan, "squash", "reword", "pick");

			expect(stepMessages(plan)).toEqual([null, null, null]);
		});

		it("make a pick whose message was written a reword", () => {
			plan.write({ oid: "middle", message: "Rewritten" });

			expect(plan.steps[1]).toEqual({
				oid: "middle",
				action: "reword",
				newMessage: "Rewritten",
			});
		});

		it("leave out one written for a commit that is a pick again", () => {
			plan.write({ oid: "newest", message: "Rewritten" });
			decideSteps(plan, "pick");

			expect(stepMessages(plan)).toEqual([null, null, null]);
			expect(plan.messageAt(0).shown).toBe("the newest");
		});

		describe("with a line git would take for a comment of its own", () => {
			beforeEach(() => {
				commits = COMMITS.map((commit) => ({
					...commit,
					summary: `#12 ${commit.oid}`,
					message: `#12 ${commit.oid}\n`,
				}));
			});

			it("are given whole, though none was written", () => {
				decideSteps(plan, "squash", "reword", "pick");

				expect(stepMessages(plan)).toEqual([
					null,
					"#12 middle",
					"#12 middle\n\n#12 newest",
				]);
			});

			it("stay git's own where git asks for none", () => {
				decideSteps(plan, "pick", "drop", "pick");

				expect(stepMessages(plan)).toEqual([null, null, null]);
			});
		});
	});

	describe("the message of a squash", () => {
		it("joins those of every commit it folds together", () => {
			decideSteps(plan, "squash", "squash", "pick");

			expect(plan.messageAt(0).text).toBe(
				"the oldest\n\nthe middle\n\nthe newest",
			);
		});

		it("keeps the lines right under a summary on their own", () => {
			commits = COMMITS.map((commit) => ({
				...commit,
				summary: `${commit.oid} - one`,
				message: `${commit.oid}\n- one\n`,
			}));
			decideSteps(plan, "squash", "squash", "pick");

			expect(plan.messageAt(0).text).toBe(
				"oldest\n- one\n\nmiddle\n- one\n\nnewest\n- one",
			);
		});

		it("leaves out a commit dropped between them", () => {
			decideSteps(plan, "squash", "drop", "pick");

			expect(plan.messageAt(0).text).toBe("the oldest\n\nthe newest");
		});

		it("takes the one written for the commit it folds into", () => {
			plan.write({ oid: "oldest", message: "Rewritten" });
			decideSteps(plan, "pick", "squash");

			expect(plan.messageAt(1).text).toBe("Rewritten\n\nthe middle");
		});

		it("keeps the one written for the squash before it", () => {
			decideSteps(plan, "squash", "squash", "pick");
			plan.write({ oid: "middle", message: "The first two" });

			expect(plan.steps[2].newMessage).toBe("The first two\n\nthe newest");
		});

		it("waits while it folds other commits, and is back with the same ones", () => {
			decideSteps(plan, "squash");
			plan.write({ oid: "newest", message: "The last two" });

			decideSteps(plan, "squash", "drop");
			const without = plan.messageAt(0);
			decideSteps(plan, "squash", "pick");

			expect(without).toMatchObject({
				shown: "the newest",
				text: "the oldest\n\nthe newest",
			});
			expect(plan.messageAt(0).text).toBe("The last two");
		});
	});

	it.each<{ actions: readonly RebaseAction[]; takes: boolean }>([
		{ actions: ["pick"], takes: true },
		{ actions: ["drop"], takes: false },
		{ actions: ["squash", "drop", "pick"], takes: true },
		{ actions: ["squash", "drop", "drop"], takes: false },
	])(
		"takes a message for the first of $actions: $takes",
		({ actions, takes }) => {
			decideSteps(plan, ...actions);

			expect(plan.takesMessage(0)).toBe(takes);
		},
	);

	it("keeps its order while only the actions change", () => {
		const { order } = plan;

		decideSteps(plan, "drop", "squash");

		expect(plan.order).toBe(order);
	});

	it("stays as it is when a commit at either end is moved past it", () => {
		plan.move(0, -1);
		plan.move(2, 3);

		expect(plan.changed).toBe(false);
	});
});
