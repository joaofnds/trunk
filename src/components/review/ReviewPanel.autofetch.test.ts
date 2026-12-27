import { screen, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it, onTestFinished } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";

import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import {
	deliverRefs,
	mountPanel,
} from "../../__tests__/helpers/review/refreshed-panel.js";
import { aReviewId, aThreadId } from "../../__tests__/helpers/review-ids.js";
import { aSessionCommit } from "../../__tests__/helpers/session-commit-fixture.js";
import { messagesShown } from "../../__tests__/helpers/shown-toasts.js";
import { StoredReviews } from "../../__tests__/helpers/stored-reviews.js";
import { ThreadBuilder } from "../../__tests__/helpers/thread-builder.js";
import { stubVirtualListLayout } from "../../__tests__/helpers/virtual-list-layout.js";
import { REPO_CHANGE_DELAY_MS } from "../../lib/coalesced-task.js";
import type {
	CommandError,
	CommentResolution,
	Review,
} from "../../lib/command-replies.js";
import { invokesSettled } from "../../lib/invoke.js";
import { ReviewComments } from "../../lib/review/review-comments.svelte.js";
import { realScheduler } from "../../lib/scheduler.js";
import ReviewPanel from "./ReviewPanel.svelte";

const anchor = new ThreadBuilder({
	id: aThreadId("anchor"),
	text: "anchored comment",
	stale: true,
	commit_oid: "anchor-oid",
})
	.onLines({ commit_oid: "anchor-oid", file_path: "file.txt", start_line: 1 })
	.build();
const pin = {
	...new ThreadBuilder({ id: aThreadId("pin") })
		.pinnedTo({ file_path: "local.txt", start_line: 1 })
		.with({ resolved_start_line: null })
		.build(),
	stale: true,
};
const review: Review = {
	id: aReviewId("REVIEW01"),
	title: "Review",
	state: "settled",
	visible_to_agent: false,
	archived: false,
	thread_count: 2,
	unresolved_count: 2,
	pending_count: 0,
	created_at: 0,
};
const missing: CommentResolution[] = [
	{ id: aThreadId("anchor"), orphan_reason: "CommitGone" },
	{ id: aThreadId("pin"), orphan_reason: "ContentGone" },
];
const goneCommit = aSessionCommit({
	oid: "anchor-oid",
	summary: "anchor commit",
	exists: false,
});
let host: RepositoryReadHost;
let store: StoredReviews;
let clock: FakeScheduler;
let manager: ReviewComments;

beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
	clock = new FakeScheduler();
	stubVirtualListLayout();
	store = new StoredReviews(host);
	store.seed("/repo", {
		review,
		threads: [anchor, pin],
		commits: [goneCommit],
	});
	host.seedResponse("resolve_threads", missing);
	host.seedResponse("resolve_thread_refs", [
		{ id: aThreadId("anchor"), orphan_reason: null },
	]);
	manager = new ReviewComments("/repo", clock);
	onTestFinished(() => manager.destroy());
});

describe(ReviewPanel, () => {
	describe("refs-only review refresh", () => {
		it("defers panel-only anchor reads while a diff covers the review", async () => {
			const { props, view } = await mountPanel(host, clock, manager);
			const resolutions = host.count("resolve_threads");
			await view.rerender({ shown: false, keysActive: false });
			host.seedResponse("resolve_threads", [missing[0]]);

			await manager.refresh();
			await repliesShown();
			expect(host.count("resolve_threads")).toBe(resolutions);
			await view.rerender(props);

			await waitFor(() => {
				expect(screen.queryByText("Code gone")).toBeNull();
			});
			expect(host.count("resolve_threads")).toBe(resolutions + 1);
		});

		it("retries an anchor lookup that failed after its tab was hidden", async () => {
			const { props, view } = await mountPanel(host, clock, manager);
			const failed = host.holdNextReply("resolve_threads");
			await manager.refresh();
			await failed.entered;
			await view.rerender({ tabActive: false, keysActive: false });
			host.seedResponse("resolve_threads", [missing[0]]);

			failed.reject({ code: "store", message: "anchor lookup failed" });
			await invokesSettled(realScheduler);
			await view.rerender(props);

			await waitFor(() => {
				expect(screen.queryByText("Code gone")).toBeNull();
			});
		});

		it("retries a failed refs lookup when the review returns and keeps file-pin results", async () => {
			const { props, view } = await mountPanel(host, clock, manager);
			const fullReads = host.count("resolve_threads");
			const failed = host.holdNextReply("resolve_thread_refs");
			await deliverRefs(host, clock);
			await failed.entered;
			await view.rerender({ shown: false, keysActive: false });

			failed.reject({ code: "store", message: "anchor lookup failed" });
			await invokesSettled(realScheduler);
			await view.rerender(props);

			await waitFor(() => {
				expect(screen.queryByText("Commit gone")).toBeNull();
			});
			expect(screen.getByText("Code gone")).toBeVisible();
			expect(host.count("resolve_threads")).toBe(fullReads);
		});

		it("looks up the anchors alone after several refs-only refreshes under a diff", async () => {
			const { props, view } = await mountPanel(host, clock, manager);
			const fullReads = host.count("resolve_threads");
			const { revision } = manager;
			await view.rerender({ shown: false, keysActive: false });
			await deliverRefs(host, clock);
			await waitFor(() => expect(manager.revision).toBe(revision + 1));
			await deliverRefs(host, clock);
			clock.advanceBy(REPO_CHANGE_DELAY_MS);
			await waitFor(() => expect(manager.revision).toBe(revision + 2));

			await view.rerender(props);

			await waitFor(() => expect(screen.queryByText("Commit gone")).toBeNull());
			expect(host.count("resolve_threads")).toBe(fullReads);
		});

		it("resolves changed thread anchors only when their repository tab returns", async () => {
			const { props, view } = await mountPanel(host, clock, manager);
			const resolutions = host.count("resolve_threads");
			const revision = manager.revision;
			await view.rerender({ keysActive: false, tabActive: false });
			host.seedResponse("resolve_threads", [missing[0]]);

			await host.emit("reviews-changed", "/repo");
			clock.advanceBy(REPO_CHANGE_DELAY_MS);
			await waitFor(() => expect(manager.revision).toBeGreaterThan(revision));
			expect(host.count("resolve_threads")).toBe(resolutions);

			await view.rerender({ ...props, tabActive: true });

			await waitFor(() => {
				expect(screen.queryByText("Code gone")).toBeNull();
			});
			expect(host.count("resolve_threads")).toBe(resolutions + 1);
		});

		it("defers inactive publications, recovers a missing anchor on activation, and preserves file-pin state", async () => {
			await mountPanel(host, clock, manager);
			manager.setActive(false);
			const reads = host.count("read_reviews");
			const fullResolutions = host.count("resolve_threads");
			const stalenessPasses = host.count("refresh_thread_staleness");
			store.seed("/repo", {
				review,
				threads: [{ ...anchor, stale: false }, pin],
				commits: [{ ...goneCommit, exists: true }],
			});

			await host.emitRepoChanged("/repo", {
				kind: "refs",
				revision: 2,
				worktree_context_changed: false,
			});
			await host.emitRepoChanged("/repo", {
				kind: "refs",
				revision: 3,
				worktree_context_changed: false,
			});
			clock.advanceBy(400);
			await repliesShown();
			expect(host.count("refresh_thread_ref_staleness")).toBe(0);
			expect(host.count("read_reviews")).toBe(reads);

			manager.setActive(true);
			await waitFor(() =>
				expect(host.count("refresh_thread_ref_staleness")).toBe(1),
			);
			await waitFor(() => expect(screen.queryByText("Commit gone")).toBeNull());

			expect(screen.getByText("Code gone")).toBeInTheDocument();
			expect(manager.threads.find(({ id }) => id === "pin")?.stale).toBe(true);
			expect(host.count("resolve_threads")).toBe(fullResolutions);
			expect(host.count("resolve_thread_refs")).toBe(1);
			expect(host.count("refresh_thread_staleness")).toBe(stalenessPasses);
			expect(host.count("open_current_file")).toBe(0);
		});

		it("keeps local file staleness checks immediate while the tab is inactive", async () => {
			await mountPanel(host, clock, manager);
			manager.setActive(false);
			clock.advanceBy(REPO_CHANGE_DELAY_MS);
			const local = host.holdNextReply("refresh_thread_staleness");

			await host.emitRepoChanged("/repo", {
				kind: "files",
				paths: ["local.txt"],
			});
			expect(await local.entered).toEqual({ path: "/repo" });
			local.release(0);

			expect(host.count("refresh_thread_ref_staleness")).toBe(0);
		});

		it("does not replace a pending full resolution with a refs-only answer", async () => {
			await mountPanel(host, clock, manager);
			const { revision } = manager;
			const full = host.holdNextReply("resolve_threads");
			await host.emit("reviews-changed", "/repo");
			clock.advanceBy(200);
			await full.entered;

			await deliverRefs(host, clock);
			await waitFor(() => expect(manager.revision).toBe(revision + 2));
			expect(host.count("resolve_thread_refs")).toBe(0);
			full.release([
				{ id: aThreadId("anchor"), orphan_reason: "CommitGone" },
				{ id: aThreadId("pin"), orphan_reason: null },
			]);
			await waitFor(() => expect(host.count("resolve_thread_refs")).toBe(1));
			await waitFor(() => expect(screen.queryByText("Code gone")).toBeNull());
			await waitFor(() => expect(screen.queryByText("Commit gone")).toBeNull());
		});
	});

	describe("an anchor lookup the review panel makes by itself", () => {
		const CONNECTION_ENDED: CommandError = {
			code: "connection_ended",
			message: "The connection to delta ended before it answered.",
		};

		it("is reported when it fails", async () => {
			await mountPanel(host, clock, manager);
			const failed = host.holdNextReply("resolve_threads");
			await manager.refresh();
			await failed.entered;

			failed.reject({ code: "store", message: "anchor lookup failed" });
			await invokesSettled(realScheduler);

			expect(messagesShown()).toEqual([
				"Could not load the review comments: anchor lookup failed.",
			]);
		});

		it("says nothing when it is rejected for want of a connection", async () => {
			await mountPanel(host, clock, manager);
			const failed = host.holdNextReply("resolve_threads");
			await manager.refresh();
			await failed.entered;

			failed.reject(CONNECTION_ENDED);
			await invokesSettled(realScheduler);

			expect(messagesShown()).toEqual([]);
		});

		it("says nothing when the lookup after a change of refs is rejected for want of a connection", async () => {
			await mountPanel(host, clock, manager);
			const failed = host.holdNextReply("resolve_thread_refs");
			await deliverRefs(host, clock);
			await failed.entered;

			failed.reject(CONNECTION_ENDED);
			await invokesSettled(realScheduler);

			expect(messagesShown()).toEqual([]);
		});
	});
});
