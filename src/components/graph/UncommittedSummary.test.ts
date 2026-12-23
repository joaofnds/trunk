import { fireEvent, render, screen, within } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import { describe, expect, it } from "vitest";
import type { WipStats } from "../../lib/types.js";
import UncommittedSummary from "./UncommittedSummary.svelte";

describe(UncommittedSummary, () => {
	const nothingChanged: WipStats = {
		modified: 0,
		new: 0,
		deleted: 0,
		renamed: 0,
		typechange: 0,
		conflicted: 0,
	};

	function show(props: Partial<ComponentProps<typeof UncommittedSummary>>) {
		render(UncommittedSummary, {
			summary: "",
			draftFocused: false,
			onfocus: () => {},
			...props,
		});
	}

	function label(): HTMLElement {
		return screen.getByRole("button", { name: /edit commit summary/ });
	}

	it("asks for the draft's summary when it is clicked", async () => {
		const asked: string[] = [];
		show({ onedit: () => asked.push("edit") });

		await fireEvent.click(label());

		expect(asked).toEqual(["edit"]);
	});

	it("draws no box behind its message", () => {
		show({ summary: "a draft" });

		const message = screen.getByTestId("commit-row-summary");
		expect(message.outerHTML).not.toMatch(/\bbg-/);
	});

	describe("while the draft has no subject", () => {
		it("reads // WIP in muted italics", () => {
			show({ summary: "" });

			expect(within(label()).getByText("// WIP")).toHaveClass(
				"italic",
				"text-text-muted",
			);
		});
	});

	describe("while the draft has a subject", () => {
		it("draws it the way a committed row does", () => {
			show({ summary: "feat(ui): label the draft" });

			expect(label()).toHaveTextContent("feat(ui): label the draft");
			expect(within(label()).getByText("feat(ui)").style.color).toBe(
				"var(--color-success)",
			);
		});

		it("draws it upright", () => {
			show({ summary: "feat(ui): label the draft" });

			expect(label().querySelector(".italic")).toBeNull();
		});

		it("is named by the text it shows", () => {
			show({ summary: "fix: draft" });

			expect(label()).toHaveAccessibleName("fix: draft, edit commit summary");
		});
	});

	describe("its pencil", () => {
		it("shows only under the pointer while the draft's field is elsewhere", () => {
			show({ draftFocused: false });

			expect(screen.getByTestId("wip-edit-mark")).toHaveClass(
				"invisible",
				"group-hover:visible",
			);
		});

		it("shows in the accent while the draft's field has the focus", () => {
			show({ draftFocused: true });

			const pencil = screen.getByTestId("wip-edit-mark");
			expect(pencil).toHaveClass("text-accent");
			expect(pencil).not.toHaveClass("invisible");
		});
	});

	describe("its file counts", () => {
		it("count each kind of change that has files", () => {
			show({ stats: { ...nothingChanged, modified: 5, new: 1, deleted: 2 } });

			expect(
				screen.getAllByText(/^[A-Z!] \d+$/).map((count) => count.textContent),
			).toEqual(["M 5", "A 1", "D 2"]);
		});

		it("stay outside the label", () => {
			show({ stats: { ...nothingChanged, modified: 2 } });

			expect(label()).not.toHaveTextContent("M 2");
		});

		it("are absent until they are worked out", () => {
			show({ stats: undefined });

			expect(screen.queryAllByText(/^[A-Z!] \d+$/)).toEqual([]);
		});
	});
});
