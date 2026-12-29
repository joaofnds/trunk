import { beforeEach, describe, expect, it } from "vitest";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { recordStatuses } from "../../__tests__/helpers/repo/recorded-statuses.js";
import {
	closeDetails,
	RepoViewSelection,
} from "../../__tests__/helpers/repo/repo-view-selection.js";
import { clickCommit } from "../../__tests__/helpers/repo-view-host.js";
import RepoView from "./RepoView.svelte";

let host: RepoViewSelection;

beforeEach(() => {
	host = RepoViewSelection.untilTestEnds();
});

describe(RepoView, () => {
	describe("pressing a commit", () => {
		it("selects its row over the details it had while the commit loads", async () => {
			await host.openOn("first");

			await host.pressPending("second");

			expect(host.selection).toEqual({ row: "second", details: "first" });
		});

		it("keeps the details it had until the commit's files are read too", async () => {
			await host.openOn("first");
			const files = host.holdNextReply("list_commit_files");

			await host.selectCommit("second");
			await files.entered;
			await repliesShown();

			expect(host.selection).toEqual({ row: "second", details: "first" });
		});

		it("selects its row over no details with none selected before", async () => {
			await host.openRepository();

			await host.pressPending("second");

			expect(host.selection).toEqual({ row: "second", details: null });
		});

		it("shows its details once they arrive", async () => {
			await host.openOn("first");
			const second = await host.pressPending("second");

			await second.arrives();

			expect(host.selection).toEqual({ row: "second", details: "second" });
		});

		it("says nothing of its own on the way to the first commit's details", async () => {
			await host.openRepository();
			const said = recordStatuses();

			await host.show("second");

			expect(said).toEqual([]);
		});

		it("takes the selection from the uncommitted changes", async () => {
			host.seedUncommittedChanges();
			await host.openRepository();

			await host.pressPending("second");

			expect(host.selection.row).toBe("second");
		});

		it("selects the commit pressed last while an earlier one loads", async () => {
			await host.openRepository();
			const second = await host.pressPending("second");
			await host.show("third");

			await second.arrives();

			expect(host.selection).toEqual({ row: "third", details: "third" });
		});

		describe("that is already selected", () => {
			it("keeps it selected", async () => {
				await host.openOn("first");

				await clickCommit("first");
				await repliesShown();

				expect(host.selection).toEqual({ row: "first", details: "first" });
			});

			it("keeps it selected while it loads", async () => {
				await host.openOn("first");
				const second = await host.pressPending("second");

				await clickCommit("second");
				await second.arrives();

				expect(host.selection).toEqual({ row: "second", details: "second" });
			});

			it("reads it once", async () => {
				await host.openRepository();
				const second = await host.pressPending("second");

				await clickCommit("second");
				await second.arrives();

				expect(host.count("get_commit_detail")).toBe(1);
			});

			it("opens a collapsed detail pane", async () => {
				const view = await host.openOn("first");
				view.panes.detailPane.setCollapsed(true);

				await clickCommit("first");
				await repliesShown();

				expect(view.panes.detailPane.collapsed).toBe(false);
			});
		});

		it("shows no details that arrive after they were closed", async () => {
			await host.openOn("first");
			const second = await host.pressPending("second");
			await closeDetails();

			await second.arrives();

			expect(host.selection).toEqual({ row: null, details: null });
		});

		it("returns to the uncommitted changes when their row is pressed", async () => {
			host.seedUncommittedChanges();
			await host.openOn("first");

			await host.pressUncommittedChanges();

			expect(host.selection).toEqual({ row: "uncommitted", details: null });
		});
	});
});
