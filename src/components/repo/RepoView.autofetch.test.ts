import { screen, waitFor, within } from "@testing-library/svelte";
import { tick } from "svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import { makeCommit } from "../../__tests__/helpers/factories.js";
import { graphOf } from "../../__tests__/helpers/graph-commits.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import {
	headStatus,
	mountRepo,
	refsWith,
} from "../../__tests__/helpers/repo/fetched-repository.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { stubVirtualListLayout } from "../../__tests__/helpers/virtual-list-layout.js";
import RepoView from "./RepoView.svelte";

let host: RepositoryReadHost;
let clock: FakeScheduler;

beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
	clock = new FakeScheduler();
	stubVirtualListLayout();
	host.seedGraph(
		graphOf([
			makeCommit({
				oid: "head-oid",
				summary: "initial commit",
				in_head_chain: true,
			}),
		]),
	);
	host.seedResponse("list_refs", refsWith("main", ["main", "develop"]));
});

describe(RepoView, () => {
	describe("automatic ref updates", () => {
		it("refreshes branch names and HEAD for the active tab without a worktree scan", async () => {
			await mountRepo(clock, { tabActive: true });
			const before = host.count("get_status");
			host.seedResponse(
				"list_refs",
				refsWith("develop", ["main", "develop", "fetched-topic"]),
			);

			await host.emitRepoChanged("/repo", {
				kind: "refs",
				revision: 2,
				worktree_context_changed: false,
			});
			await tick();
			clock.advanceBy(200);
			await screen.findByText("fetched-topic");
			await waitFor(() =>
				expect(within(headStatus()).getByText("develop")).toBeTruthy(),
			);

			expect(host.count("get_status")).toBe(before);
		});

		it("keeps an inactive tab's branch list and HEAD until activation", async () => {
			const view = await mountRepo(clock, { tabActive: false });
			const before = host.count("list_refs");
			host.seedResponse(
				"list_refs",
				refsWith("develop", ["main", "develop", "fetched-topic"]),
			);

			await host.emitRepoChanged("/repo", {
				kind: "refs",
				revision: 2,
				worktree_context_changed: false,
			});
			await tick();
			clock.advanceBy(200);
			await repliesShown();

			expect(host.count("list_refs")).toBe(before);
			expect(screen.queryByText("fetched-topic")).toBeNull();
			expect(within(headStatus()).getByText("main")).toBeTruthy();

			await view.rerender({ tabActive: true });
			clock.advanceBy(200);
			await screen.findByText("fetched-topic");
			await waitFor(() =>
				expect(within(headStatus()).getByText("develop")).toBeTruthy(),
			);
		});

		it("starts no fetch of its own", async () => {
			await mountRepo(clock, { tabActive: true });

			clock.advanceBy(600_000);
			await repliesShown();

			expect(host.count("git_fetch_background")).toBe(0);
		});
	});
});
