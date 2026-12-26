import { fireEvent, screen, within } from "@testing-library/svelte";
import { tick } from "svelte";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import { getByTooltip } from "../../__tests__/helpers/by-tooltip.js";
import { tooltipOver } from "../../__tests__/helpers/hovered-tooltip.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { showCommitRow } from "../../__tests__/helpers/shown-commit-row.js";
import {
	layOutText,
	restoreTextLayout,
} from "../../__tests__/helpers/text-layout.js";
import { exactLabel } from "../../lib/relative-time.js";
import CommitRow from "./CommitRow.svelte";

describe(CommitRow, () => {
	it("shows the commit's summary", () => {
		showCommitRow({ summary: "fix: bug" });

		expect(screen.getByTestId("commit-row-summary")).toHaveTextContent(
			"fix: bug",
		);
	});

	it("shows the author's name", () => {
		showCommitRow({ author_name: "Alice" });
		expect(screen.getByText("Alice")).toBeInTheDocument();
	});

	it("shows the short id", () => {
		showCommitRow({ oid: "def5678901" });
		expect(screen.getByText("def5678")).toBeInTheDocument();
	});

	it("shows how much the commit changed", () => {
		showCommitRow(
			{},
			{ diffStat: { insertions: 12, deletions: 3, files_changed: 4 } },
		);

		expect(screen.getByRole("option")).toHaveAccessibleName(/4 files changed/);
	});

	it.each(["ref", "graph", "diff", "author", "date", "sha"] as const)(
		"leaves out the %s column while it is hidden",
		(column) => {
			showCommitRow({}, { hidden: column });

			expect(
				screen.getByRole("option").querySelector(`[data-column="${column}"]`),
			).toBeNull();
		},
	);

	describe("in its list", () => {
		it("leaves the tab stop to the list", () => {
			showCommitRow();
			expect(screen.getByRole("option")).toHaveAttribute("tabindex", "-1");
		});

		it.each([true, false])("says whether it is selected (%s)", (selected) => {
			showCommitRow({}, { selected });

			expect(screen.getByRole("option")).toHaveAttribute(
				"aria-selected",
				String(selected),
			);
		});

		it("reports the pointer entering and leaving it", async () => {
			const asked = showCommitRow();

			await fireEvent.mouseEnter(screen.getByRole("option"));
			await fireEvent.mouseLeave(screen.getByRole("option"));

			expect(asked).toEqual(["enter", "leave"]);
		});
	});

	describe("a click", () => {
		it("selects the commit", async () => {
			const asked = showCommitRow();

			await fireEvent.click(screen.getByTestId("commit-row-summary"));

			expect(asked).toEqual(["plain abc1234567"]);
		});

		it.each([
			{ key: "metaKey", asks: "compare" },
			{ key: "ctrlKey", asks: "compare" },
			{ key: "shiftKey", asks: "range" },
		])("asks to $asks while $key is held", async ({ key, asks }) => {
			const asked = showCommitRow();

			await fireEvent.click(screen.getByRole("option"), { [key]: true });

			expect(asked).toEqual([`${asks} abc1234567`]);
		});
	});

	describe("a right-click", () => {
		it("asks for the commit's menu", async () => {
			const asked = showCommitRow();

			await fireEvent.contextMenu(screen.getByRole("option"));

			expect(asked).toEqual(["menu abc1234567"]);
		});
	});

	describe("a click on the short id", () => {
		let host: RepositoryReadHost;

		beforeEach(() => {
			host = RepositoryReadHost.untilTestEnds();
		});

		it("copies the full id", async () => {
			showCommitRow();

			await fireEvent.click(getByTooltip(document.body, "Copy SHA"));

			expect(host.clipboard.text).toBe("abc1234567");
		});

		it("does not select the commit", async () => {
			const asked = showCommitRow();

			await fireEvent.click(getByTooltip(document.body, "Copy SHA"));

			expect(asked).toEqual([]);
		});
	});

	describe("its fill", () => {
		it("is the review's while the commit is in the review", () => {
			showCommitRow({}, { inSession: true });
			expect(screen.getByRole("option")).toHaveClass("bg-review-session");
		});

		it("is plain while the commit is in no review and no comparison", () => {
			showCommitRow();

			const { className } = screen.getByRole("option");
			expect(className).not.toMatch(/(?<!hover:)\bbg-|\bring-/);
		});

		it("is the warning color, ringed, while a range starts at the commit", () => {
			showCommitRow({}, { isPendingBase: true });

			expect(screen.getByRole("option")).toHaveClass(
				"bg-warning-bg",
				"ring-1",
				"ring-inset",
				"ring-warning",
			);
		});

		it("is the selection's over the review's", () => {
			showCommitRow({}, { inSession: true, selected: true });

			const row = screen.getByRole("option");
			expect(row).toHaveClass("bg-selected-row");
			expect(row).not.toHaveClass("bg-review-session");
		});

		it("is the selection's over a range's start, which keeps its ring", () => {
			showCommitRow({}, { isPendingBase: true, selected: true });

			const row = screen.getByRole("option");
			expect(row).toHaveClass("bg-selected-row", "ring-warning");
			expect(row).not.toHaveClass("bg-warning-bg");
		});

		it.each([
			{ standing: "current", fill: "bg-search-current" },
			{ standing: "match", fill: "bg-search-match" },
		] as const)(
			"is the search's over the selection's while it is the $standing",
			({ standing, fill }) => {
				showCommitRow({}, { standing, selected: true });

				const row = screen.getByRole("option");
				expect(row).toHaveClass(fill);
				expect(row).not.toHaveClass("bg-selected-row");
			},
		);
	});

	describe("while a search passes it by", () => {
		it("steps back", () => {
			showCommitRow({}, { standing: "passed-by" });
			expect(screen.getByRole("option")).toHaveClass("search-dim");
		});

		it("stays in full while it is selected", () => {
			showCommitRow({}, { standing: "passed-by", selected: true });
			expect(screen.getByRole("option")).not.toHaveClass("search-dim");
		});
	});

	it("marks a commit in the review that has no visible comments", () => {
		showCommitRow({}, { inSession: true });

		expect(
			within(screen.getByRole("option")).getByRole("img", {
				name: "In current review",
			}),
		).toBeVisible();
	});

	describe.each([
		{ kind: "a commit", is_stash: false },
		{ kind: "a stash", is_stash: true },
	])("the summary of $kind", ({ is_stash }) => {
		const summary = "feat(graph): a summary";

		beforeEach(() => {
			showCommitRow({ summary, is_stash });
		});

		afterEach(() => {
			restoreTextLayout();
		});

		it("reads whole in a tooltip while its column cuts it", async () => {
			const cell = screen.getByTestId("commit-row-summary");
			layOutText(cell, 400, 150);

			expect(tooltipOver(cell)).toBe(summary);
		});

		it("has no tooltip while it fits", async () => {
			const cell = screen.getByTestId("commit-row-summary");
			layOutText(cell, 150, 150);

			expect(tooltipOver(cell)).toBeNull();
		});
	});

	describe("the author's name", () => {
		const name = "Maximiliana Wolkenstein-Hartmann";

		beforeEach(() => {
			showCommitRow({ author_name: name });
		});

		afterEach(() => {
			restoreTextLayout();
		});

		it("reads whole in a tooltip while its column cuts it", async () => {
			const author = screen.getByTestId("commit-author");
			layOutText(author, 140, 26);

			expect(tooltipOver(author)).toBe(name);
		});

		it("has no tooltip while it fits", async () => {
			const author = screen.getByTestId("commit-author");
			layOutText(author, 140, 140);

			expect(tooltipOver(author)).toBeNull();
		});

		it("shares its tooltip with the avatar", () => {
			expect(screen.getByTestId("commit-author")).toContainElement(
				screen.getByText("MW"),
			);
		});
	});

	describe("the date", () => {
		const now = new Date("2026-07-28T10:29:00Z");
		const author_timestamp = now.getTime() / 1000;
		const HOUR_MS = 60 * 60 * 1000;

		it("ages while the row stays up", async () => {
			const clock = new FakeScheduler(now.getTime());
			showCommitRow({ author_timestamp }, {}, clock);

			clock.advanceBy(2 * HOUR_MS + 1_000);
			await tick();

			expect(screen.getByTestId("commit-date")).toHaveTextContent("2h ago");
		});

		it("is named by the exact date", () => {
			showCommitRow({ author_timestamp });

			expect(screen.getByTestId("commit-date")).toHaveAttribute(
				"aria-label",
				exactLabel(author_timestamp),
			);
		});

		it("shows the exact date in a tooltip", async () => {
			showCommitRow({ author_timestamp });

			const tooltip = tooltipOver(screen.getByTestId("commit-date"));

			expect(tooltip).toBe(exactLabel(author_timestamp));
		});
	});
});
