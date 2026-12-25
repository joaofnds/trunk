import { fireEvent, screen, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	makeCommit,
	makeRef,
	makeStash,
} from "../../__tests__/helpers/factories.js";
import { aBranchName, aRemoteName } from "../../__tests__/helpers/git-names.js";
import {
	FEATURE_TIP,
	MAIN_TIP,
	REMOTE_TIP,
} from "../../__tests__/helpers/graph-commits.js";
import { GraphHost } from "../../__tests__/helpers/graph-host.js";
import { openGraph } from "../../__tests__/helpers/open-graph.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import {
	errorsShown,
	toastsShown,
} from "../../__tests__/helpers/shown-toasts.js";
import type { GraphCommit } from "../../lib/command-replies.js";
import type { CommandName, TrunkError } from "../../lib/invoke.js";
import { CHECKOUT_CONFLICT_MESSAGE } from "../../lib/refs/checkout.js";

const FEATURE_ROW = 1;

let host: GraphHost;

beforeEach(() => {
	host = GraphHost.untilTestEnds();
});

describe("checking out or creating a branch", () => {
	const CONFLICT: TrunkError = {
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

	async function doubleClickPill(label: string): Promise<void> {
		await fireEvent.dblClick(
			await screen.findByRole("button", { name: label }),
		);
		await repliesShown();
	}

	async function checkOutFeatureCommit(): Promise<void> {
		await host.openMenuOnRow(FEATURE_ROW);
		host.contextMenu.choose("Checkout Commit...");
		await waitFor(() => expect(host.dialog.questions).toHaveLength(1));
		await repliesShown();
	}

	async function createBranchAtFeature(name: string): Promise<void> {
		await host.openMenuOnRow(FEATURE_ROW);
		host.contextMenu.choose("Create Branch...");
		await repliesShown();
		await fireEvent.input(screen.getByLabelText(/Branch name/), {
			target: { value: name },
		});
		await fireEvent.click(
			screen.getByRole("button", { name: "Create branch" }),
		);
		await repliesShown();
	}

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

		await createBranchAtFeature("fresh");

		expect(toastsShown()).toEqual([
			{ message: "Checked out fresh", kind: "success" },
		]);
	});

	it("toasts the commit it checked out", async () => {
		host.accepts("checkout_commit");

		await checkOutFeatureCommit();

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

			await checkOutFeatureCommit();

			expect(errorsShown()).toEqual([CHECKOUT_CONFLICT_MESSAGE]);
		});

		it("says so for a branch it was asked to create", async () => {
			host.refuses("create_branch", CONFLICT);

			await createBranchAtFeature("fresh");

			expect(errorsShown()).toEqual([CHECKOUT_CONFLICT_MESSAGE]);
		});
	});
});

// The graph runs the same ref and stash actions as the sidebar, so a failure
// reads the same wherever the user started it.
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

	async function openRefusing(
		command: CommandName,
		commit: GraphCommit,
	): Promise<void> {
		host.seedCommits([commit]);
		host.refuses(command, { code: "git_error", message: "it failed" });
		openGraph();
		await screen.findAllByTestId("commit-row");
		await repliesShown();
	}

	async function chooseOnPill(label: string, item: string): Promise<void> {
		await host.openMenuOnPill(label);
		host.contextMenu.choose(item);
		await repliesShown();
	}

	it("reports a failed remote branch delete in a toast", async () => {
		await openRefusing("delete_remote_branch", REMOTE_TIP);

		await chooseOnPill("origin/topic", "Delete");

		expect(errorsShown()).toEqual(["it failed"]);
	});

	it("reports a failed tag delete in a toast", async () => {
		await openRefusing("delete_tag", TAGGED);

		await chooseOnPill("v1.0", "Delete v1.0 locally");

		expect(errorsShown()).toEqual(["it failed"]);
	});

	it("reports a failed tag push in a toast", async () => {
		await openRefusing("push_tag", TAGGED);

		await chooseOnPill("v1.0", "Push v1.0 to origin");

		expect(errorsShown()).toEqual(["it failed"]);
	});

	it("reports a failed push of a branch that is not checked out", async () => {
		await openRefusing("push_branch", FEATURE_TIP);

		await chooseOnPill("feature", "Push feature");

		expect(errorsShown()).toEqual(["it failed"]);
		expect(host.sent("push_branch")).toEqual([
			{ path: "/test/repo", branch: "feature" },
		]);
	});

	it("reports a failed stash pop in a toast", async () => {
		host.seedResponse("list_stashes", [makeStash(0, { oid: STASH.oid })]);
		await openRefusing("stash_pop", STASH);
		await host.openMenuOnRow(0);

		host.contextMenu.choose("Pop");
		await repliesShown();

		expect(errorsShown()).toEqual(["it failed"]);
	});
});
