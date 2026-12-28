import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { GraphHost } from "../../__tests__/helpers/graph/graph-host.js";
import {
	FEATURE_TIP,
	MAIN_TIP,
} from "../../__tests__/helpers/graph-commits.js";
import { openGraph } from "../../__tests__/helpers/open-graph.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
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

				await host.chooseOnRow(FEATURE, "Add to Review");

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

				await host.chooseOnRow(FEATURE, "Remove from Review");

				expect(host.sent("remove_review_commit")).toEqual([
					{ path: REPO, oid: FEATURE_TIP.oid },
				]);
			});

			it("adds the commits from the base to this one, and is done with the base", async () => {
				host.seedResponse("seed_review_range", undefined);
				openGraph();
				await host.chooseOnRow(FEATURE, "Set as Review Base");

				await host.chooseOnRow(MAIN, "Add Range to Review");

				expect(host.sent("seed_review_range")).toEqual([
					{ path: REPO, baseOid: FEATURE_TIP.oid, tipOid: MAIN_TIP.oid },
				]);
				await host.openMenuOnRow(MAIN);
				expect(host.menuLabels).toContain("Set as Review Base");
			});

			it("says why the range was refused, and is done with the base", async () => {
				host.refuses("seed_review_range", {
					code: "git_error",
					message: "no path between them",
				});
				openGraph();
				await host.chooseOnRow(FEATURE, "Set as Review Base");

				await host.chooseOnRow(MAIN, "Add Range to Review");

				expect(errorsShown()).toEqual([
					"Could not add the range to the review: no path between them",
				]);
				await host.openMenuOnRow(MAIN);
				expect(host.menuLabels).toContain("Set as Review Base");
			});

			it("forgets the base when asked", async () => {
				openGraph();
				await host.chooseOnRow(FEATURE, "Set as Review Base");

				await host.chooseOnRow(MAIN, "Clear Review Base");

				await host.openMenuOnRow(MAIN);
				expect(host.menuLabels).toContain("Set as Review Base");
			});

			it("forgets the base when another review becomes the active one", async () => {
				const { props } = openGraph();
				await host.chooseOnRow(FEATURE, "Set as Review Base");

				props.reviewComments = {
					oids: new Set(),
					activeReviewId: FIXTURE_REVIEW_ID,
				};

				await host.openMenuOnRow(MAIN);
				expect(host.menuLabels).toContain("Set as Review Base");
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

		it.each(["Create Branch", "Create Tag"])(
			"says in the %s window which commit it is for",
			async (title) => {
				openGraph();

				await host.chooseOnRow(FEATURE, `${title}…`);

				expect(
					screen.getByRole("dialog", { name: title }),
				).toHaveAccessibleDescription(
					`At ${FEATURE_TIP.short_oid} ${FEATURE_TIP.summary}`,
				);
			},
		);

		it("tags the commit with the name and the message typed", async () => {
			host.seedResponse("create_tag", undefined);
			openGraph();
			await host.chooseOnRow(FEATURE, "Create Tag…");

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
			await press("Create Tag");

			expect(host.sent("create_tag")).toEqual([
				{
					path: REPO,
					oid: FEATURE_TIP.oid,
					tagName: "v1.0",
					message: "First release",
				},
			]);
		});

		it("says why a tag's name is refused in the form that asks for it", async () => {
			const message = "A tag named 'v1.0' already exists";
			host.refuses("create_tag", { code: "tag_exists", message });
			openGraph();
			await host.chooseOnRow(FEATURE, "Create Tag…");
			const name = screen.getByRole("textbox", { name: /^Tag name/ });
			await fireEvent.input(name, { target: { value: "v1.0" } });

			await press("Create Tag");
			await repliesShown();

			expect(name).toHaveAccessibleDescription(message);
			expect(errorsShown()).toEqual([]);
		});

		describe("Fast-forward", () => {
			const AHEAD = { ...FEATURE_TIP, parent_oids: [MAIN_TIP.oid] };

			beforeEach(() => {
				host.seedCommits([AHEAD, MAIN_TIP]);
			});

			it("moves the branch to the commit", async () => {
				host.seedResponse("fast_forward_to", undefined);
				openGraph();

				await host.chooseOnRow(0, "Fast-forward main to Here");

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

				await host.chooseOnRow(0, "Fast-forward main to Here");

				expect(errorsShown()).toEqual([
					"Could not fast-forward the branch: Your local changes would be overwritten",
				]);
			});
		});
	});
});
