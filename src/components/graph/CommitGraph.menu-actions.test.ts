import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { GraphHost } from "../../__tests__/helpers/graph/graph-host.js";
import {
	FEATURE_TIP,
	MAIN_TIP,
} from "../../__tests__/helpers/graph-commits.js";
import { openGraph } from "../../__tests__/helpers/open-graph.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { FIXTURE_REVIEW_ID } from "../../__tests__/helpers/review-fixture.js";
import { errorsShown } from "../../__tests__/helpers/shown-toasts.js";
import CommitGraph from "./CommitGraph.svelte";

describe(CommitGraph, () => {
	describe("what a commit's menu does", () => {
		const REPO = "/test/repo";
		const MAIN = 0;
		const FEATURE = 1;

		let host: GraphHost;

		beforeEach(() => {
			host = GraphHost.untilTestEnds();
			host.seedCommits([MAIN_TIP, FEATURE_TIP]);
		});

		describe("with the review", () => {
			it("adds the commit to it", async () => {
				host.seedResponse("add_review_commit", undefined);
				openGraph();

				await host.chooseOnRow(FEATURE, "Add to review");

				expect(host.sent("add_review_commit")).toEqual([
					{ path: REPO, oid: FEATURE_TIP.oid },
				]);
			});

			it("takes a commit it holds out of it", async () => {
				host.seedResponse("remove_review_commit", undefined);
				openGraph({
					reviewComments: {
						oids: new Set([FEATURE_TIP.oid]),
						activeReviewId: null,
					},
				});

				await host.chooseOnRow(FEATURE, "Remove from review");

				expect(host.sent("remove_review_commit")).toEqual([
					{ path: REPO, oid: FEATURE_TIP.oid },
				]);
			});

			it("adds the commits from the base to this one, and is done with the base", async () => {
				host.seedResponse("seed_review_range", undefined);
				openGraph();
				await host.chooseOnRow(FEATURE, "Set as review base");

				await host.chooseOnRow(MAIN, "Add range to review");

				expect(host.sent("seed_review_range")).toEqual([
					{ path: REPO, baseOid: FEATURE_TIP.oid, tipOid: MAIN_TIP.oid },
				]);
				await host.openMenuOnRow(MAIN);
				expect(host.menuLabels).toContain("Set as review base");
			});

			it("says why the range was refused, and is done with the base", async () => {
				host.refuses("seed_review_range", {
					code: "git_error",
					message: "no path between them",
				});
				openGraph();
				await host.chooseOnRow(FEATURE, "Set as review base");

				await host.chooseOnRow(MAIN, "Add range to review");

				expect(errorsShown()).toEqual(["no path between them"]);
				await host.openMenuOnRow(MAIN);
				expect(host.menuLabels).toContain("Set as review base");
			});

			it("forgets the base when asked", async () => {
				openGraph();
				await host.chooseOnRow(FEATURE, "Set as review base");

				await host.chooseOnRow(MAIN, "Clear review base");

				await host.openMenuOnRow(MAIN);
				expect(host.menuLabels).toContain("Set as review base");
			});

			it("forgets the base when another review becomes the active one", async () => {
				const { props } = openGraph();
				await host.chooseOnRow(FEATURE, "Set as review base");

				props.reviewComments = {
					oids: new Set(),
					activeReviewId: FIXTURE_REVIEW_ID,
				};

				await host.openMenuOnRow(MAIN);
				expect(host.menuLabels).toContain("Set as review base");
			});
		});

		describe("Reset", () => {
			it.each([
				["Soft", "soft"],
				["Mixed", "mixed"],
				["Hard", "hard"],
			])(
				"moves the branch to the commit in %s mode once confirmed",
				async (entry, mode) => {
					host.dialog.confirms();
					host.seedResponse("reset_to_commit", undefined);
					openGraph();

					await host.chooseOnRow(FEATURE, entry);

					expect(host.sent("reset_to_commit")).toEqual([
						{ path: REPO, oid: FEATURE_TIP.oid, mode },
					]);
				},
			);

			it("moves nothing when the user declines", async () => {
				host.dialog.dismisses();
				openGraph();

				await host.chooseOnRow(FEATURE, "Hard");

				expect(host.commands).not.toContain("reset_to_commit");
			});
		});

		it("tags the commit with the name and the message typed", async () => {
			host.seedResponse("create_tag", undefined);
			openGraph();
			await host.chooseOnRow(FEATURE, "Create Tag...");

			await fireEvent.input(
				screen.getByRole("textbox", { name: /^Tag name/ }),
				{
					target: { value: "v1.0" },
				},
			);
			await fireEvent.input(
				screen.getByRole("textbox", { name: "Message (optional)" }),
				{
					target: { value: "First release" },
				},
			);
			await press("Create tag");

			expect(host.sent("create_tag")).toEqual([
				{
					path: REPO,
					oid: FEATURE_TIP.oid,
					tagName: "v1.0",
					message: "First release",
				},
			]);
		});

		describe("Fast-forward", () => {
			const AHEAD = { ...FEATURE_TIP, parent_oids: [MAIN_TIP.oid] };

			beforeEach(() => {
				host.seedCommits([AHEAD, MAIN_TIP]);
			});

			it("moves the branch to the commit", async () => {
				host.seedResponse("fast_forward_to", undefined);
				openGraph();

				await host.chooseOnRow(0, "Fast-forward main to here");

				expect(host.sent("fast_forward_to")).toEqual([
					{ path: REPO, targetOid: AHEAD.oid },
				]);
			});

			it("says why git refused", async () => {
				host.refuses("fast_forward_to", {
					code: "git_error",
					message: "Your local changes would be overwritten",
				});
				openGraph();

				await host.chooseOnRow(0, "Fast-forward main to here");

				expect(errorsShown()).toEqual([
					"Your local changes would be overwritten",
				]);
			});
		});
	});
});
