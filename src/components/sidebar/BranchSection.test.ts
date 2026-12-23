import { screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { press } from "../../__tests__/helpers/press-button.js";
import { showBranchSection } from "../../__tests__/helpers/shown-branch-section.js";
import BranchSection from "./BranchSection.svelte";

describe(BranchSection, () => {
	it("names itself with its count", () => {
		showBranchSection({ count: 5 });

		expect(screen.getByText("Branches (5)")).toBeInTheDocument();
	});

	it("folds from its header", async () => {
		const asked = showBranchSection();

		await press("Branches (3)");

		expect(asked).toEqual(["fold"]);
	});

	it("draws its header as a section header row", () => {
		showBranchSection();

		expect(
			screen.getByTestId("branch-section-header").parentElement,
		).toHaveClass("h-bar");
	});

	describe("creating", () => {
		it("is not offered by default", () => {
			showBranchSection();

			expect(screen.queryByLabelText("Create new branch")).toBeNull();
		});

		it("asks for a new branch", async () => {
			const asked = showBranchSection({ showCreateButton: true });

			await press("Create new branch");

			expect(asked).toEqual(["create"]);
		});

		it("is named after what the section creates", () => {
			showBranchSection({
				label: "Stashes",
				showCreateButton: true,
				createLabel: "Create new stash",
			});

			expect(screen.getByLabelText("Create new stash")).toBeInTheDocument();
		});
	});

	describe("hiding its refs", () => {
		it("is not offered by a section whose refs cannot be hidden", () => {
			showBranchSection();

			expect(screen.queryByLabelText("Hide all Branches refs")).toBeNull();
		});

		it("asks to hide every ref of a visible section, and leaves it folded", async () => {
			const asked = showBranchSection({ groupState: "none" });

			await press("Hide all Branches refs");

			expect(asked).toEqual(["visibility"]);
		});

		it("offers to show a hidden section", () => {
			showBranchSection({ groupState: "all" });

			expect(
				screen.getByLabelText("Show all Branches refs"),
			).toBeInTheDocument();
		});

		// WCAG 2.2 SC 2.5.8. jsdom lays nothing out, so this reads the declared
		// minimum and not a measured box.
		it("declares a 24x24 minimum on its button", () => {
			showBranchSection({ groupState: "none" });

			expect(screen.getByLabelText("Hide all Branches refs")).toHaveClass(
				"min-w-target",
				"min-h-target",
			);
		});

		// The header's inset is what puts the eye in the column every row's eye is
		// in.
		it("insets its button from the edge the header runs to", () => {
			showBranchSection({ groupState: "none" });

			expect(
				screen.getByLabelText("Hide all Branches refs").closest(".pr-2"),
			).toBeInTheDocument();
		});

		it("keeps its button to the right of the one that creates", () => {
			showBranchSection({ groupState: "none", showCreateButton: true });

			expect(
				screen
					.getByLabelText("Create new branch")
					.compareDocumentPosition(
						screen.getByLabelText("Hide all Branches refs"),
					),
			).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
		});
	});
});
