import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { graphOf } from "../../__tests__/helpers/graph-commits.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { RepoViewHost } from "../../__tests__/helpers/repo-view-host.js";
import RepoView from "./RepoView.svelte";

let host: RepoViewHost;

beforeEach(() => {
	host = RepoViewHost.untilTestEnds();
});

describe(RepoView, () => {
	describe("a change made before the view listens", () => {
		it("has the branches read again, as the first graph says one was made", async () => {
			await host.openRepository({ graphChecked: false });
			await repliesShown();

			expect(host.count("list_refs")).toBe(2);
		});
	});

	describe("a change nothing reported while the window was behind another", () => {
		it("is read once the window is back in front", async () => {
			const view = await host.openRepository();
			await view.rerender({ windowFocused: false });
			const read = host.count("get_status");

			await view.rerender({ windowFocused: true });
			await repliesShown();

			expect(host.count("get_status")).toBe(read + 1);
			expect(host.count("refresh_commit_graph")).toBe(1);
		});

		it("is read once the tab that shows its repository is", async () => {
			const view = await host.openRepository();
			await view.rerender({ tabActive: false });
			await view.rerender({ windowFocused: true });
			await repliesShown();
			const read = host.count("refresh_commit_graph");

			await view.rerender({ tabActive: true });
			await repliesShown();

			expect(host.count("refresh_commit_graph")).toBe(read + 1);
		});

		it("is not looked for again as the user moves between tabs", async () => {
			const view = await host.openRepository();
			await view.rerender({ windowFocused: true });
			await repliesShown();

			await view.rerender({ tabActive: false });
			await view.rerender({ tabActive: true });
			await repliesShown();

			expect(host.count("refresh_commit_graph")).toBe(1);
		});
	});

	describe("a branch checked out in the sidebar", () => {
		it("has the branches read once, and no graph the command already rebuilt", async () => {
			host.seedBranch();
			host.answers("checkout_branch", () =>
				host.emitRepoChanged("/repo", { kind: "command", revision: 2 }),
			);
			await host.openRepository();
			const read = host.count("list_refs");

			await fireEvent.dblClick(await screen.findByText("topic"));
			await repliesShown();

			expect(host.count("list_refs")).toBe(read + 1);
			expect(host.count("refresh_commit_graph")).toBe(0);
		});
	});

	describe("a command that finishes as something outside the app changes the repository", () => {
		it("has the graph read again as soon as the read under way ends", async () => {
			await host.openRepository();
			host.seedResponse("refresh_commit_graph", graphOf([], { revision: 3 }));
			const underWay = host.holdNextReply("refresh_commit_graph");
			await host.emitRepoChanged("/repo");
			await underWay.entered;

			await Promise.all([
				host.emitRepoChanged("/repo", { kind: "command", revision: null }),
				host.emitRepoChanged("/repo"),
			]);
			await repliesShown();
			underWay.release(graphOf([], { revision: 2 }));
			await repliesShown();

			expect(host.count("refresh_commit_graph")).toBe(2);
		});
	});
});
