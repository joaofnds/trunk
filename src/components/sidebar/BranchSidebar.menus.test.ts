import { fireEvent, screen, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	makeBranch,
	makeRef,
	makeRemoteBranch,
	makeStash,
	refsOf,
} from "../../__tests__/helpers/factories.js";
import { FakeMessageEditor } from "../../__tests__/helpers/fake-message-editor.js";
import { aBranchName } from "../../__tests__/helpers/git-names.js";
import { LANDED } from "../../__tests__/helpers/outcomes.js";
import { aPull } from "../../__tests__/helpers/pulled.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { toastsShown } from "../../__tests__/helpers/shown-toasts.js";
import { Sidebar } from "../../__tests__/helpers/sidebar/sidebar.js";
import { takeTheStash } from "../../__tests__/helpers/sidebar/taken-stash.js";
import BranchSidebar from "./BranchSidebar.svelte";

const branches = {
	local: [makeBranch("main", { is_head: true }), makeBranch("feature")],
};

let host: RepositoryReadHost;

beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
});

describe(BranchSidebar, () => {
	describe("a branch's menu", () => {
		it("offers a local branch what its pill in the graph offers", async () => {
			const sidebar = Sidebar.show(host, { refs: branches });
			const row = await screen.findByText("feature");

			expect(await sidebar.menuOf(row)).toEqual([
				"Checkout feature",
				"Merge feature into main",
				"Rebase main onto feature",
				"Interactive Rebase feature…",
				"Push feature",
				"Rename…",
				"Delete",
			]);
		});

		it("offers a remote branch what its pill in the graph offers", async () => {
			const sidebar = Sidebar.show(host, {
				refs: { ...branches, remote: [makeRemoteBranch("origin", "topic")] },
			});
			await sidebar.pressSection("Remote (1)");

			expect(await sidebar.menuOf(screen.getByText("topic"))).toEqual([
				"Checkout origin/topic",
				"Merge origin/topic into main",
				"Rebase main onto origin/topic",
				"Interactive Rebase origin/topic…",
				"Delete",
			]);
		});

		it("checks a remote branch out", async () => {
			host.seedResponse("checkout_remote_branch", aBranchName("topic"));
			const sidebar = Sidebar.show(host, {
				refs: { ...branches, remote: [makeRemoteBranch("origin", "topic")] },
			});
			await sidebar.pressSection("Remote (1)");

			await sidebar.choose("Checkout origin/topic", "topic");

			await waitFor(() =>
				expect(host.sent("checkout_remote_branch")).toEqual([
					{
						path: "/test/repo",
						remoteRef: "refs/remotes/origin/topic",
						editsInTheWay: "refuse",
					},
				]),
			);
		});

		it.each([
			{
				item: "Pull",
				command: "git_pull",
				sent: { path: "/test/repo", strategy: null },
			},
			{ item: "Push", command: "git_push", sent: { path: "/test/repo" } },
		] as const)(
			"runs $item on the checked-out branch",
			async ({ item, command, sent }) => {
				host.seedResponse("git_pull", aPull());
				host.accepts("git_push");
				const sidebar = Sidebar.show(host, { refs: branches });

				await sidebar.choose(item, "main");

				await waitFor(() => expect(host.sent(command)).toEqual([sent]));
			},
		);

		it("rebases onto the branch by its full name, which a tag of the same name cannot take", async () => {
			host.seedResponse("rebase_branch", LANDED);
			const sidebar = Sidebar.show(host, { refs: branches });

			await sidebar.choose("Rebase main onto feature", "feature");

			await waitFor(() =>
				expect(host.sent("rebase_branch")).toEqual([
					{ path: "/test/repo", ontoBranch: "refs/heads/feature" },
				]),
			);
		});

		it("renames the branch to the name typed", async () => {
			host.accepts("rename_branch");
			const sidebar = Sidebar.show(host, { refs: branches });

			await sidebar.choose("Rename…", "feature");
			await sidebar.renameTo("topic");

			await waitFor(() =>
				expect(host.sent("rename_branch")).toEqual([
					{ path: "/test/repo", oldName: "feature", newName: "topic" },
				]),
			);
		});

		it("pushes a branch that is not checked out", async () => {
			host.accepts("push_branch");
			const sidebar = Sidebar.show(host, { refs: branches });

			await sidebar.choose("Push feature", "feature");

			await waitFor(() =>
				expect(toastsShown()).toEqual([
					{ message: "Pushed feature", kind: "success" },
				]),
			);
			expect(host.sent("push_branch")).toEqual([
				{ path: "/test/repo", branch: "feature" },
			]);
		});

		it("says why the remote refused a branch push", async () => {
			host.refuses("push_branch", {
				code: "non_fast_forward",
				message: "rejected",
			});
			const sidebar = Sidebar.show(host, { refs: branches });

			await sidebar.choose("Push feature", "feature");

			await waitFor(() =>
				expect(toastsShown()).toEqual([
					{
						message: expect.stringContaining(
							"the remote has commits you don’t have locally",
						),
						kind: "error",
					},
				]),
			);
		});

		describe("merging into the checked-out branch", () => {
			const MERGE = "Merge feature into main";

			it("commits the message the user edited", async () => {
				host.seedResponse("merge_branch_begin", {
					kind: "ready",
					message: "Merge default",
				});
				host.accepts("merge_continue");
				const editor = new FakeMessageEditor("edited merge");
				const sidebar = Sidebar.show(host, {
					refs: branches,
					props: {
						onopenmessageeditor: editor.open,
					},
				});

				await sidebar.choose(MERGE, "feature");

				await waitFor(() =>
					expect(host.sent("merge_continue")).toEqual([
						{ path: "/test/repo", message: "edited merge" },
					]),
				);
				expect(editor.opened).toEqual([
					{ title: "Merge Commit Message", message: "Merge default" },
				]);
				expect(host.sent("merge_branch_begin")).toEqual([
					{ path: "/test/repo", branch: "refs/heads/feature" },
				]);
			});

			it("commits nothing when the user cancels the message", async () => {
				host.seedResponse("merge_branch_begin", {
					kind: "ready",
					message: "Merge default",
				});
				const editor = new FakeMessageEditor(null);
				const sidebar = Sidebar.show(host, {
					refs: branches,
					props: {
						onopenmessageeditor: editor.open,
					},
				});

				await sidebar.choose(MERGE, "feature");

				await waitFor(() =>
					expect(editor.opened).toEqual([
						{ title: "Merge Commit Message", message: "Merge default" },
					]),
				);
				await repliesShown();
				expect(host.count("merge_continue")).toBe(0);
			});

			it("asks for no message when the branch fast-forwards", async () => {
				host.seedResponse("merge_branch_begin", { kind: "fast_forwarded" });
				const editor = new FakeMessageEditor("unused");
				const sidebar = Sidebar.show(host, {
					refs: branches,
					props: {
						onopenmessageeditor: editor.open,
					},
				});

				await sidebar.choose(MERGE, "feature");
				await waitFor(() => expect(host.count("merge_branch_begin")).toBe(1));
				await repliesShown();

				expect(editor.opened).toEqual([]);
				expect(host.count("merge_continue")).toBe(0);
			});
		});
	});

	describe("a stash's menu", () => {
		let sidebar: Sidebar;

		beforeEach(async () => {
			sidebar = Sidebar.show(host, { refs: { stashes: [makeStash(0)] } });
			await sidebar.pressSection("Stashes (1)");
			await screen.findByText("stash@{0}");
		});

		it("opens from the row's toggle too", async () => {
			await fireEvent.contextMenu(
				await screen.findByLabelText("Hide stash@{0}"),
			);

			await waitFor(() =>
				expect(host.contextMenu.items().map(({ label }) => label)).toEqual([
					"Pop",
					"Apply",
					"Drop",
				]),
			);
		});

		it("takes a popped stash off the list", async () => {
			host.answers("stash_pop", async () => {
				await takeTheStash(host, sidebar);
				return LANDED;
			});

			await sidebar.choose("Pop", "stash@{0}");

			await waitFor(() =>
				expect(screen.queryByText("stash@{0}")).not.toBeInTheDocument(),
			);
			expect(toastsShown()).toEqual([
				{ message: "Stash popped", kind: "success" },
			]);
		});

		it("takes a dropped stash off the list once the user agrees", async () => {
			host.dialog.confirms();
			host.answers("stash_drop", () => takeTheStash(host, sidebar));

			await sidebar.choose("Drop", "stash@{0}");

			await waitFor(() =>
				expect(screen.queryByText("stash@{0}")).not.toBeInTheDocument(),
			);
			expect(host.dialog.questions).toEqual([
				'Drop stash "On main: wip"? This cannot be undone.',
			]);
		});

		it("keeps the stash listed when it cannot be popped, and says why", async () => {
			host.refuses("stash_pop", {
				code: "git_error",
				message: "The stash conflicts.",
			});

			await sidebar.choose("Pop", "stash@{0}");

			await waitFor(() =>
				expect(toastsShown()).toEqual([
					{
						message: "Could not pop the stash: The stash conflicts.",
						kind: "error",
					},
				]),
			);
			expect(screen.getByText("stash@{0}")).toBeInTheDocument();
		});
	});

	describe("a tag's menu", () => {
		const tags = [
			makeRef({ short_name: "v1.0", name: "refs/tags/v1.0", ref_type: "Tag" }),
		];
		let sidebar: Sidebar;

		beforeEach(async () => {
			sidebar = Sidebar.show(host, { refs: { tags } });
			await sidebar.pressSection("Tags (1)");
		});

		it("takes a deleted tag off the list", async () => {
			host.dialog.confirms();
			host.answers("delete_tag", async () => {
				host.seedResponse("list_refs", refsOf());
				await sidebar.changes.complete("refs");
			});

			await sidebar.choose("Delete v1.0 Locally", "v1.0");

			await waitFor(() =>
				expect(
					screen.queryByRole("button", { name: "Tags (1)" }),
				).not.toBeInTheDocument(),
			);
			expect(toastsShown()).toEqual([
				{ message: "Deleted tag v1.0", kind: "success" },
			]);
		});

		it("pushes a tag to a remote", async () => {
			host.accepts("push_tag");

			await sidebar.choose("Push v1.0 to origin", "v1.0");

			await waitFor(() =>
				expect(toastsShown()).toEqual([
					{ message: "Pushed tag v1.0 to origin", kind: "success" },
				]),
			);
			expect(host.sent("push_tag")).toEqual([
				{ path: "/test/repo", remote: "origin", tagName: "v1.0" },
			]);
		});
	});
});
