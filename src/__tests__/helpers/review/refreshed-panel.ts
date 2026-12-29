import { render, screen, waitFor } from "@testing-library/svelte";
import { tick } from "svelte";
import { expect } from "vitest";
import type { FakeScheduler } from "../../../../tests/app/fakes/scheduler.js";
import ReviewPanel from "../../../components/review/ReviewPanel.svelte";
import type { ReviewComments } from "../../../lib/review/review-comments.svelte.js";
import { clockContext } from "../clock-context.js";
import type { RepositoryReadHost } from "../repository-read-host.js";
import { reviewPanelProps } from "../review-props.js";

export async function mountPanel(
	host: RepositoryReadHost,
	clock: FakeScheduler,
	manager: ReviewComments,
) {
	const props = reviewPanelProps({ reviewComments: manager });
	const view = render(ReviewPanel, {
		props,
		context: clockContext(clock),
	});
	await screen.findByText("Commit gone");
	await screen.findByText("Code gone");
	await waitFor(() => expect(host.count("refresh_thread_staleness")).toBe(1));
	await manager.refresh();
	await tick();

	return { props, view };
}

export async function deliverRefs(
	host: RepositoryReadHost,
	clock: FakeScheduler,
): Promise<void> {
	const checks = host.count("refresh_thread_ref_staleness");
	await host.emitRepoChanged("/repo", {
		kind: "refs",
		revision: 2,
		worktree_context_changed: false,
	});
	clock.advanceBy(200);
	await waitFor(() =>
		expect(host.count("refresh_thread_ref_staleness")).toBe(checks + 1),
	);
}
