import { fireEvent, screen, within } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import {
	showUncommittedSummary,
	summaryLabel,
} from "../../__tests__/helpers/graph/shown-uncommitted-summary.js";
import { NOTHING_CHANGED } from "../../__tests__/helpers/wip-stats.js";
import UncommittedSummary from "./UncommittedSummary.svelte";

describe(UncommittedSummary, () => {
	it("asks for the draft's summary when it is clicked", async () => {
		const asked = showUncommittedSummary();

		await fireEvent.click(summaryLabel());

		expect(asked).toEqual(["edit the draft"]);
	});

	it("draws no box behind its message", () => {
		showUncommittedSummary({ summary: "a draft" });

		const message = screen.getByTestId("commit-row-summary");
		expect(message.outerHTML).not.toMatch(/\bbg-/);
	});

	describe("while the draft has no subject", () => {
		it("reads // WIP in muted italics", () => {
			showUncommittedSummary({ summary: "" });

			expect(within(summaryLabel()).getByText("// WIP")).toHaveClass(
				"italic",
				"text-text-muted",
			);
		});
	});

	describe("while the draft has a subject", () => {
		it("draws it the way a committed row does", () => {
			showUncommittedSummary({ summary: "feat(ui): label the draft" });

			expect(summaryLabel()).toHaveTextContent("feat(ui): label the draft");
			expect(within(summaryLabel()).getByText("feat(ui)").style.color).toBe(
				"var(--color-success)",
			);
		});

		it("draws it upright", () => {
			showUncommittedSummary({ summary: "feat(ui): label the draft" });

			expect(screen.getByTestId("uncommitted-summary-text")).not.toHaveClass(
				"italic",
			);
		});

		it("is named by the text it shows", () => {
			showUncommittedSummary({ summary: "fix: draft" });

			expect(summaryLabel()).toHaveAccessibleName(
				"fix: draft, edit commit summary",
			);
		});
	});

	describe("its pencil", () => {
		it("shows only under the pointer while the draft's field is elsewhere", () => {
			showUncommittedSummary({ summaryFocused: false });

			expect(screen.getByTestId("wip-edit-mark")).toHaveClass(
				"invisible",
				"group-hover:visible",
			);
		});

		it("shows in the accent while the draft's field has the focus", () => {
			showUncommittedSummary({ summaryFocused: true });

			const pencil = screen.getByTestId("wip-edit-mark");
			expect(pencil).toHaveClass("text-accent");
			expect(pencil).not.toHaveClass("invisible");
		});
	});

	describe("its file counts", () => {
		it("count each kind of change that has files", () => {
			showUncommittedSummary({
				stats: { ...NOTHING_CHANGED, modified: 5, new: 1, deleted: 2 },
			});

			expect(
				screen.getAllByText(/^[A-Z!] \d+$/).map((count) => count.textContent),
			).toEqual(["M 5", "A 1", "D 2"]);
		});

		it("stay outside the label", () => {
			showUncommittedSummary({ stats: { ...NOTHING_CHANGED, modified: 2 } });

			expect(summaryLabel()).not.toHaveTextContent("M 2");
		});

		it("are absent while no file is counted", () => {
			showUncommittedSummary({ stats: NOTHING_CHANGED });

			expect(screen.queryAllByText(/^[A-Z!] \d+$/)).toEqual([]);
		});
	});
});
