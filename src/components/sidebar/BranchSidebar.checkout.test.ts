import { screen, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	makeBranch,
	makeRemoteBranch,
} from "../../__tests__/helpers/factories.js";
import { aBranchName } from "../../__tests__/helpers/git-names.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { toastsShown } from "../../__tests__/helpers/shown-toasts.js";
import { Sidebar } from "../../__tests__/helpers/sidebar/sidebar.js";
import BranchSidebar from "./BranchSidebar.svelte";

const IN_THE_WAY = {
	code: "untracked_in_the_way",
	message: "Checking this out would overwrite your uncommitted changes.",
} as const;
const HOOK_FAILED = {
	code: "post_checkout_failed",
	message: "no git-lfs here",
} as const;
const main = makeBranch("main", { is_head: true });
const refs = {
	local: [main, makeBranch("feature")],
	remote: [makeRemoteBranch("origin", "topic")],
};

let host: RepositoryReadHost;

beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
});

describe(BranchSidebar, () => {
	it("checks a local branch out on a double-click", async () => {
		host.accepts("checkout_branch");
		const sidebar = Sidebar.show(host, { refs });

		await sidebar.doubleClick("feature");

		await waitFor(() =>
			expect(toastsShown()).toEqual([
				{ message: "Checked out feature", kind: "success" },
			]),
		);
	});

	it("starts no second checkout until the first one ends", async () => {
		const first = host.holdNextReply("checkout_branch");
		host.seedResponse("checkout_remote_branch", aBranchName("topic"));
		const sidebar = Sidebar.show(host, { refs });
		await sidebar.pressSection("Remote (1)");
		await sidebar.doubleClick("feature");
		await first.entered;

		await sidebar.doubleClick("topic");
		await repliesShown();
		const whileRunning = host.count("checkout_remote_branch");
		first.release();
		await repliesShown();
		await sidebar.doubleClick("topic");
		await repliesShown();

		expect(whileRunning).toBe(0);
		expect(host.count("checkout_remote_branch")).toBe(1);
	});

	it("creates a branch and checks it out", async () => {
		host.accepts("create_branch");
		const sidebar = Sidebar.show(host, { refs });

		await sidebar.createBranch("fresh");

		await waitFor(() =>
			expect(toastsShown()).toEqual([
				{ message: "Checked out fresh", kind: "success" },
			]),
		);
	});

	it("says why a checkout failed", async () => {
		const held = "feature is checked out in the worktree at /wt/feature";
		host.refuses("checkout_branch", {
			code: "branch_in_worktree",
			message: held,
		});
		const sidebar = Sidebar.show(host, { refs });

		await sidebar.doubleClick("feature");

		await waitFor(() =>
			expect(toastsShown()).toEqual([{ message: held, kind: "error" }]),
		);
	});

	describe("checking a remote branch out", () => {
		it("names the local branch it landed on", async () => {
			host.seedResponse("checkout_remote_branch", aBranchName("landed"));
			const sidebar = Sidebar.show(host, { refs });
			await sidebar.pressSection("Remote (1)");

			await sidebar.doubleClick("topic");

			await waitFor(() =>
				expect(toastsShown()).toEqual([
					{ message: "Checked out landed", kind: "success" },
				]),
			);
		});

		// A remote's own name can hold a "/", so only the full ref says which branch
		// is meant.
		it.each(["origin", "my/fork", "__proto__", "constructor"])(
			"asks for a branch of %s by its full ref",
			async (remote) => {
				host.seedResponse("checkout_remote_branch", aBranchName("topic"));
				const sidebar = Sidebar.show(host, {
					refs: { local: [main], remote: [makeRemoteBranch(remote, "topic")] },
				});
				await sidebar.pressSection("Remote (1)");

				await sidebar.doubleClick("topic");

				await waitFor(() =>
					expect(host.sent("checkout_remote_branch")).toEqual([
						{
							path: "/test/repo",
							remoteRef: `refs/remotes/${remote}/topic`,
							editsInTheWay: "refuse",
						},
					]),
				);
			},
		);

		it("says why it failed", async () => {
			host.refuses("checkout_remote_branch", {
				code: "branch_exists",
				message: "branch 'topic' already exists",
			});
			const sidebar = Sidebar.show(host, { refs });
			await sidebar.pressSection("Remote (1)");

			await sidebar.doubleClick("topic");

			await waitFor(() =>
				expect(toastsShown()).toEqual([
					{ message: "branch 'topic' already exists", kind: "error" },
				]),
			);
		});
	});

	describe("when a file git does not track is in the way", () => {
		const refused = [{ message: IN_THE_WAY.message, kind: "error" }];

		beforeEach(() => {
			host.refuses("checkout_branch", IN_THE_WAY);
			host.refuses("checkout_remote_branch", IN_THE_WAY);
			host.refuses("create_branch", IN_THE_WAY);
		});

		it("explains the refused local checkout", async () => {
			const sidebar = Sidebar.show(host, { refs });

			await sidebar.doubleClick("feature");

			await waitFor(() => expect(toastsShown()).toEqual(refused));
		});

		it("explains the refused remote checkout", async () => {
			const sidebar = Sidebar.show(host, { refs });
			await sidebar.pressSection("Remote (1)");

			await sidebar.doubleClick("topic");

			await waitFor(() => expect(toastsShown()).toEqual(refused));
		});

		it("explains the refused creation and keeps the name to retry", async () => {
			const sidebar = Sidebar.show(host, { refs });

			await sidebar.createBranch("fresh");

			await waitFor(() => expect(toastsShown()).toEqual(refused));
			expect(sidebar.newBranchName()).toHaveValue("fresh");
		});
	});

	describe("when the post-checkout hook fails", () => {
		const told = [
			{
				message:
					"Checked out, but the repository's post-checkout hook failed. no git-lfs here",
				kind: "error",
			},
		];

		beforeEach(() => {
			host.refuses("checkout_branch", HOOK_FAILED);
			host.refuses("create_branch", HOOK_FAILED);
		});

		it("says the branch is checked out and what the hook printed", async () => {
			const sidebar = Sidebar.show(host, { refs });

			await sidebar.doubleClick("feature");

			await waitFor(() => expect(toastsShown()).toEqual(told));
		});

		it("closes the form of the branch it created", async () => {
			const sidebar = Sidebar.show(host, { refs });

			await sidebar.createBranch("fresh");

			await waitFor(() => expect(toastsShown()).toEqual(told));
			expect(
				screen.queryByRole("textbox", { name: "New branch name" }),
			).toBeNull();
		});
	});
});
