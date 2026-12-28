import { screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	makeCommit,
	makeRef,
	makeStash,
} from "../../__tests__/helpers/factories.js";
import { aBranchName, aRemoteName } from "../../__tests__/helpers/git-names.js";
import { GraphHost } from "../../__tests__/helpers/graph/graph-host.js";
import {
	checkOutFeatureCommit,
	chooseOnPill,
	createBranchAtFeature,
	doubleClickPill,
	openRefusing,
} from "../../__tests__/helpers/graph/row-actions.js";
import {
	FEATURE_TIP,
	MAIN_TIP,
	REMOTE_TIP,
} from "../../__tests__/helpers/graph-commits.js";
import { openGraph } from "../../__tests__/helpers/open-graph.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import {
	errorsShown,
	toastsShown,
} from "../../__tests__/helpers/shown-toasts.js";
import type { CommandError } from "../../lib/command-replies.js";
import { CHECKOUT_CONFLICT_MESSAGE } from "../../lib/refs/checkout.js";
import CommitGraph from "./CommitGraph.svelte";

let host: GraphHost;

beforeEach(() => {
	host = GraphHost.untilTestEnds();
});

describe(CommitGraph, () => {
	describe("checking out or creating a branch", () => {
		const CONFLICT: CommandError = {
			code: "dirty_workdir",
			message: "would overwrite",
		};

		beforeEach(async () => {
			host.seedCommits([MAIN_TIP, FEATURE_TIP, REMOTE_TIP]);
			host.dialog.confirms();
			openGraph();
			await screen.findAllByTestId("commit-row");
			await repliesShown();
		});

		it("toasts the local branch it checked out", async () => {
			host.accepts("checkout_branch");

			await doubleClickPill("feature");

			expect(toastsShown()).toEqual([
				{ message: "Checked out feature", kind: "success" },
			]);
		});

		it("toasts the local branch a remote checkout landed on", async () => {
			host.seedResponse("checkout_remote_branch", aBranchName("landed"));

			await doubleClickPill("origin/topic");

			expect(toastsShown()).toEqual([
				{ message: "Checked out landed", kind: "success" },
			]);
		});

		it("toasts the branch it created", async () => {
			host.accepts("create_branch");

			await createBranchAtFeature(host, "fresh");

			expect(toastsShown()).toEqual([
				{ message: "Checked out fresh", kind: "success" },
			]);
		});

		it("toasts the commit it checked out", async () => {
			host.accepts("checkout_commit");

			await checkOutFeatureCommit(host);

			expect(toastsShown()).toEqual([
				{ message: `Checked out ${FEATURE_TIP.short_oid}`, kind: "success" },
			]);
		});

		describe("when uncommitted changes conflict", () => {
			it("says so for a local checkout", async () => {
				host.refuses("checkout_branch", CONFLICT);

				await doubleClickPill("feature");

				expect(errorsShown()).toEqual([CHECKOUT_CONFLICT_MESSAGE]);
			});

			it("says so for a remote checkout", async () => {
				host.refuses("checkout_remote_branch", CONFLICT);

				await doubleClickPill("origin/topic");

				expect(errorsShown()).toEqual([CHECKOUT_CONFLICT_MESSAGE]);
			});

			it("says so for a commit checked out detached", async () => {
				host.refuses("checkout_commit", CONFLICT);

				await checkOutFeatureCommit(host);

				expect(errorsShown()).toEqual([CHECKOUT_CONFLICT_MESSAGE]);
			});

			it("says so for a branch it was asked to create", async () => {
				host.refuses("create_branch", CONFLICT);

				await createBranchAtFeature(host, "fresh");

				expect(errorsShown()).toEqual([CHECKOUT_CONFLICT_MESSAGE]);
			});
		});
	});

	describe("a ref or stash action that fails", () => {
		const TAGGED = makeCommit({
			oid: "e".repeat(40),
			refs: [
				makeRef({
					short_name: "v1.0",
					name: "refs/tags/v1.0",
					ref_type: "Tag",
				}),
			],
		});
		const STASH = makeCommit({
			oid: "f".repeat(40),
			summary: "On main: wip",
			is_stash: true,
		});

		beforeEach(() => {
			host.dialog.confirms();
			host.seedResponse("list_remotes", [aRemoteName("origin")]);
		});

		it("reports a failed remote branch delete in a toast", async () => {
			await openRefusing(host, "delete_remote_branch", REMOTE_TIP);

			await chooseOnPill(host, "origin/topic", "Delete");

			expect(errorsShown()).toEqual([
				"Could not delete origin/topic: it failed",
			]);
		});

		it("reports a failed tag delete in a toast", async () => {
			await openRefusing(host, "delete_tag", TAGGED);

			await chooseOnPill(host, "v1.0", "Delete v1.0 Locally");

			expect(errorsShown()).toEqual(["Could not delete the tag: it failed"]);
		});

		it("reports a failed tag push in a toast", async () => {
			await openRefusing(host, "push_tag", TAGGED);

			await chooseOnPill(host, "v1.0", "Push v1.0 to origin");

			expect(errorsShown()).toEqual(["Could not push tag v1.0: it failed"]);
		});

		it("reports a failed push of a branch that is not checked out", async () => {
			await openRefusing(host, "push_branch", FEATURE_TIP);

			await chooseOnPill(host, "feature", "Push feature");

			expect(errorsShown()).toEqual(["Could not push feature: it failed"]);
			expect(host.sent("push_branch")).toEqual([
				{ path: "/test/repo", branch: "feature" },
			]);
		});

		it("reports a failed stash pop in a toast", async () => {
			host.seedResponse("list_stashes", [makeStash(0, { oid: STASH.oid })]);
			await openRefusing(host, "stash_pop", STASH);
			await host.openMenuOnRow(0);

			host.contextMenu.choose("Pop");
			await repliesShown();

			expect(errorsShown()).toEqual(["Could not pop the stash: it failed"]);
		});
	});
});
