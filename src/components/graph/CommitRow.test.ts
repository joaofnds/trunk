import { cleanup, fireEvent, screen, within } from "@testing-library/svelte";
import { tick } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
	holdTooltips,
	tooltipOver,
} from "../../__tests__/helpers/hovered-tooltip.js";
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

			expect(asked).toEqual(["select abc1234567"]);
		});

		it.each([
			{ key: "metaKey", asks: "compare" },
			{ key: "ctrlKey", asks: "compare" },
			{ key: "shiftKey", asks: "range" },
		])("asks to $asks while $key is held", async ({ key, asks }) => {
			const asked = showCommitRow();

			await fireEvent.click(screen.getByRole("option"), { [key]: true });

			expect(asked).toEqual([`select abc1234567 ${asks}`]);
		});
	});

	describe("a right-click", () => {
		it("asks for the commit's menu", async () => {
			const asked = showCommitRow();

			await fireEvent.contextMenu(screen.getByRole("option"));

			expect(asked).toEqual(["menu abc1234567"]);
		});

		it("asks for no menu on the uncommitted changes", async () => {
			const asked = showCommitRow({ oid: "__wip__" });

			await fireEvent.contextMenu(screen.getByRole("option"));

			expect(asked).toEqual([]);
		});
	});

	describe("a click on the short id", () => {
		let host: RepositoryReadHost;

		beforeEach(() => {
			host = RepositoryReadHost.untilTestEnds();
		});

		it("copies the full id", async () => {
			showCommitRow();

			await fireEvent.click(screen.getByTitle("Copy SHA"));

			expect(host.clipboard.text).toBe("abc1234567");
		});

		it("does not select the commit", async () => {
			const asked = showCommitRow();

			await fireEvent.click(screen.getByTitle("Copy SHA"));

			expect(asked).toEqual([]);
		});
	});

	describe("the uncommitted changes", () => {
		it("ask for the draft's summary on a click on the message, in place of selecting the row", async () => {
			const asked = showCommitRow({ oid: "__wip__", summary: "" });

			await fireEvent.click(
				screen.getByRole("button", { name: /edit commit summary/ }),
			);

			expect(asked).toEqual(["edit the draft"]);
		});

		it("let the message's pencil show under the pointer anywhere on the row", () => {
			showCommitRow({ oid: "__wip__" });
			expect(screen.getByRole("option")).toHaveClass("group");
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
			holdTooltips();
			showCommitRow({ summary, is_stash });
		});

		afterEach(() => {
			restoreTextLayout();
		});

		it("reads whole in a tooltip while its column cuts it", async () => {
			const cell = screen.getByTestId("commit-row-summary");
			layOutText(cell, 400, 150);

			expect(await tooltipOver(cell)).toBe(summary);
		});

		it("has no tooltip while it fits", async () => {
			const cell = screen.getByTestId("commit-row-summary");
			layOutText(cell, 150, 150);

			expect(await tooltipOver(cell)).toBeNull();
		});
	});

	describe("the author's name", () => {
		const name = "Maximiliana Wolkenstein-Hartmann";

		beforeEach(() => {
			holdTooltips();
			showCommitRow({ author_name: name });
		});

		afterEach(() => {
			restoreTextLayout();
		});

		it("reads whole in a tooltip while its column cuts it", async () => {
			const author = screen.getByTestId("commit-author");
			layOutText(author, 140, 26);

			expect(await tooltipOver(author)).toBe(name);
		});

		it("has no tooltip while it fits", async () => {
			const author = screen.getByTestId("commit-author");
			layOutText(author, 140, 140);

			expect(await tooltipOver(author)).toBeNull();
		});

		// The narrowest column has room for the avatar alone.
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

		beforeEach(() => {
			holdTooltips();
			vi.setSystemTime(now);
		});

		it("ages while the row stays up", async () => {
			showCommitRow({ author_timestamp });

			await vi.advanceTimersByTimeAsync(2 * HOUR_MS + 1_000);

			expect(screen.getByTestId("commit-date")).toHaveTextContent("2h ago");
		});

		it("is current in a row that mounts after none was up", async () => {
			showCommitRow({ author_timestamp });
			cleanup();
			await tick();
			vi.setSystemTime(now.getTime() + 3 * HOUR_MS);

			showCommitRow({ author_timestamp });

			expect(screen.getByTestId("commit-date")).toHaveTextContent("3h ago");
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

			const tooltip = await tooltipOver(screen.getByTestId("commit-date"));

			expect(tooltip).toBe(exactLabel(author_timestamp));
		});
	});
});
