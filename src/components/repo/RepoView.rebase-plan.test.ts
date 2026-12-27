import { fireEvent, screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { insideInert } from "../../__tests__/helpers/inert.js";
import { aStopOf, LANDED } from "../../__tests__/helpers/outcomes.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { holdLazyModule } from "../../__tests__/helpers/repo/hold-lazy-module.js";
import { openRebaseOverSelection } from "../../__tests__/helpers/repo/rebase-over-selection.js";
import {
	NEWEST,
	OLDEST,
	RebasePreview,
	SOURCE,
} from "../../__tests__/helpers/repo/rebase-preview.js";
import {
	commitRow,
	detailFor,
	RepoViewHost,
} from "../../__tests__/helpers/repo-view-host.js";
import { toastsShown } from "../../__tests__/helpers/shown-toasts.js";
import RepoView from "./RepoView.svelte";

let host: RepoViewHost;

beforeEach(() => {
	host = RepoViewHost.untilTestEnds();
});

describe(RepoView, () => {
	describe("the plan of an interactive rebase", () => {
		describe("opened over a selected commit", () => {
			it("gives back the same graph rows, unread, when cancelled", async () => {
				await openRebaseOverSelection(host);
				const row = commitRow(NEWEST.oid);
				const graphReads = host.count("get_commit_graph");

				await press("Cancel rebase preview");
				await repliesShown();

				expect(commitRow(NEWEST.oid)).toBe(row);
				expect(row).toHaveAttribute("aria-selected", "true");
				expect(host.count("get_commit_graph")).toBe(graphReads);
			});

			it("keeps J from moving the selection under it", async () => {
				await openRebaseOverSelection(host);

				await fireEvent.keyDown(window, { key: "j" });
				await repliesShown();
				await press("Cancel rebase preview");
				await repliesShown();

				expect(commitRow(NEWEST.oid)).toHaveAttribute("aria-selected", "true");
			});
		});

		it("takes the graph under it out of reach of focus and pointer", async () => {
			await new RebasePreview(host).open();

			expect(insideInert(commitRow(NEWEST.oid))).toBe(true);
		});

		it("collapses and restores its detail pane on Enter, keeping focus on the divider", async () => {
			const preview = new RebasePreview(host);
			const { panes } = await preview.openGraph();
			await preview.request();
			await preview.shown();
			const divider = () =>
				screen
					.getAllByRole("slider", { name: "Resize detail pane" })
					.find((slider) => !insideInert(slider)) as HTMLElement;
			divider().focus();

			await fireEvent.keyDown(divider(), { key: "Enter" });
			await fireEvent.keyDown(divider(), { key: "Enter" });

			expect(panes.changes).toEqual([
				"detail pane collapsed true",
				"detail pane collapsed false",
			]);
			expect(divider()).toHaveFocus();
		});

		it("stays when an earlier request for one fails after it", async () => {
			const earlier = host.holdNextReply("get_rebase_todo");
			const preview = new RebasePreview(host);
			await preview.openGraph();
			await preview.request();
			await earlier.entered;
			await preview.request();
			const plan = await preview.shown();

			earlier.reject({
				code: "fork_point_error",
				message: "Earlier preview failed",
			});
			await repliesShown();

			expect(plan).toBeVisible();
			expect(toastsShown()).toEqual([]);
		});

		it("copies the SHA of the parent named beside the commit it shows", async () => {
			const preview = new RebasePreview(host);
			host.seedResponse("get_commit_detail", {
				...detailFor(NEWEST.oid),
				parent_oids: ["parent1abc"],
			});
			await preview.open();
			await screen.findByTestId("commit-detail");
			const parent = screen.getByRole("button", { name: "parent1" });

			await fireEvent.click(parent);

			expect(parent).toHaveAttribute("data-tooltip", "Copy SHA");
			expect(host.clipboard.text).toBe("parent1abc");
		});

		describe("names its base", () => {
			it("root when the rebase starts at the first commit", async () => {
				await new RebasePreview(host, { baseOid: null }).open();

				expect(screen.getByText("root")).toBeVisible();
			});

			it("by the branch that points at it", async () => {
				await new RebasePreview(host, { baseBranch: "release" }).open();

				const preview = screen.getByRole("region", {
					name: "Interactive rebase",
				});
				expect(
					within(preview).getByRole("button", { name: "release" }),
				).toBeVisible();
			});

			it("by its short id when no branch points at it", async () => {
				await new RebasePreview(host, { baseOid: "ccc3333ccc3333" }).open();

				expect(screen.getByRole("button", { name: "ccc3333" })).toBeVisible();
			});
		});
	});

	describe("starting an interactive rebase", () => {
		it("starts from the base the backend resolved, not the commit it was asked on", async () => {
			await new RebasePreview(host, { baseOid: "parent" }).open();
			host.seedResponse("start_interactive_rebase", LANDED);

			await press("Start Rebase");

			expect(host.sent("start_interactive_rebase")).toEqual([
				{
					path: "/repo",
					source: SOURCE,
					baseOid: "parent",
					todoItems: [OLDEST, NEWEST].map(({ oid }) => ({
						oid,
						action: "pick",
						newMessage: null,
					})),
				},
			]);
		});

		it("starts once when Start is pressed again while it runs", async () => {
			await new RebasePreview(host).open();
			const run = host.holdNextReply("start_interactive_rebase");

			await press("Start Rebase");
			await run.entered;
			await fireEvent.click(screen.getByRole("button", { name: /^Start/ }));
			await repliesShown();

			expect(host.count("start_interactive_rebase")).toBe(1);
		});

		it("says where to resolve a rebase that stops", async () => {
			await new RebasePreview(host).open();
			host.seedResponse("start_interactive_rebase", aStopOf("rebase"));

			await press("Start Rebase");
			await repliesShown();

			expect(toastsShown()).toEqual([
				{
					message: "Rebase stopped. Resolve it in the staging panel",
					kind: "error",
				},
			]);
		});

		it("keeps the edited plan open when git refuses", async () => {
			const plan = await new RebasePreview(host).open();
			host.refuses("start_interactive_rebase", {
				code: "rebase_error",
				message: "cannot rebase: You have unstaged changes.",
			});
			await fireEvent.click(within(plan).getByText(NEWEST.summary));
			await fireEvent.keyDown(within(plan).getByText(NEWEST.summary), {
				key: "d",
			});

			await press("Start Rebase");
			await repliesShown();

			expect(
				screen
					.getAllByRole("button", { name: /^Action for / })
					.map((action) => action.textContent?.trim()),
			).toEqual(["Drop", "Pick"]);
			expect(
				screen.getByRole("button", { name: "Start Rebase" }),
			).toBeEnabled();
			expect(
				screen.getByRole("button", { name: "Cancel rebase preview" }),
			).toBeEnabled();
		});
	});

	describe.each(["pending", "failed"] as const)(
		"cancelling a panel whose load is %s",
		(state) => {
			it("returns to the graph from the rebase editor", async () => {
				const panel = holdLazyModule("RebaseEditor", "rebase editor");
				const preview = new RebasePreview(host);
				await preview.openGraph({ panels: panel.panels });
				await preview.request();
				await panel[state]();

				await press("Cancel");
				await repliesShown();

				expect(insideInert(commitRow(NEWEST.oid))).toBe(false);
				panel.expectCancelled();
			});

			it("returns to the plan from the commit's details", async () => {
				const panel = holdLazyModule("CommitDetail", "commit details");
				const preview = new RebasePreview(host);
				await preview.openGraph({ panels: panel.panels });
				await preview.request();
				await preview.shown();
				await panel[state]();

				await press("Cancel");

				expect(
					screen.getByRole("button", { name: "Start Rebase" }),
				).toBeVisible();
				panel.expectCancelled();
			});

			it("returns to the plan from a file's diff", async () => {
				const panel = holdLazyModule("DiffPanel", "diff");
				const preview = new RebasePreview(host);
				await preview.openGraph({ panels: panel.panels });
				await preview.request();
				await fireEvent.click(await screen.findByText("first.txt"));
				await panel[state]();

				await press("Cancel");

				expect(
					screen.getByRole("button", { name: "Start Rebase" }),
				).toBeVisible();
				panel.expectCancelled();
			});
		},
	);
});
