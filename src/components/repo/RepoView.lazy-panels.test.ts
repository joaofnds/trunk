import { fireEvent, screen, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { holdLazyModule } from "../../__tests__/helpers/repo/hold-lazy-module.js";
import {
	commitRow,
	RepoViewHost,
} from "../../__tests__/helpers/repo-view-host.js";
import { messagesShown } from "../../__tests__/helpers/shown-toasts.js";
import { COMMIT_READ_MOMENT_MS } from "../../lib/repo/commit-selection.svelte.js";
import RepoView from "./RepoView.svelte";

let host: RepoViewHost;

beforeEach(() => {
	host = RepoViewHost.untilTestEnds();
});

describe(RepoView, () => {
	describe("panel loading", () => {
		it("returns to staging when commit details are closed before the panel loads", async () => {
			const panel = holdLazyModule("CommitDetail", "commit details");
			const { scheduler } = await host.openRepository({ panels: panel.panels });
			await host.selectCommit("first");
			await panel.requested;
			scheduler.advanceBy(COMMIT_READ_MOMENT_MS);

			await fireEvent.click(
				await screen.findByLabelText("Close commit detail"),
			);

			expect(
				await screen.findByRole("button", { name: "Commit" }),
			).toBeVisible();
		});

		it("clears the selection and reports a failure to load the commit panel", async () => {
			const panel = holdLazyModule("CommitDetail", "commit details");
			await host.openRepository({ panels: panel.panels });
			await host.selectCommit("first");
			await panel.requested;

			panel.fails();

			await waitFor(() =>
				expect(messagesShown()).toEqual(["Could not load commit details"]),
			);
			expect(commitRow("first")).toHaveAttribute("aria-selected", "false");
		});

		it.each(["pending", "failed"] as const)(
			"returns to commit details when a %s comparison panel is cancelled",
			async (state) => {
				const panel = holdLazyModule("ComparePanel", "comparison");
				await host.openRepository({ panels: panel.panels });
				await host.selectCommit("first");
				await screen.findByText("first.txt");
				host.seedComparison();
				host.seedCommitDetails("first", "third");
				await fireEvent.click(commitRow("third"), { metaKey: true });
				await panel[state]();

				await fireEvent.click(screen.getByRole("button", { name: "Cancel" }));

				expect(await screen.findByText("first.txt")).toBeVisible();
				panel.expectCancelled();
			},
		);
	});
});
