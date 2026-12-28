import { fireEvent, render, screen } from "@testing-library/svelte";
import { createRawSnippet } from "svelte";
import { describe, expect, it } from "vitest";
import { buttonNames } from "../../__tests__/helpers/ui/button-names.js";
import CancelConfirm from "./CancelConfirm.svelte";

const another = createRawSnippet(() => ({
	render: () => "<button>Force Push</button>",
}));

describe(CancelConfirm, () => {
	it("draws a plain Cancel first and the main action last, in the accent", () => {
		render(CancelConfirm, {
			props: {
				cancel: {},
				confirm: { label: "Save" },
			},
		});

		expect(buttonNames()).toEqual(["Cancel", "Save"]);
		expect(screen.getByRole("button", { name: "Cancel" })).toHaveClass(
			"border-border",
		);
		expect(screen.getByRole("button", { name: "Save" })).toHaveClass(
			"bg-accent",
		);
	});

	it("draws an action that destroys in the danger tone, still last", () => {
		render(CancelConfirm, {
			props: {
				cancel: {},
				confirm: { label: "Delete", tone: "danger" },
			},
		});

		expect(buttonNames()).toEqual(["Cancel", "Delete"]);
		expect(screen.getByRole("button", { name: "Delete" })).toHaveClass(
			"bg-danger-bg",
		);
	});

	it("places another way out between the two", () => {
		render(CancelConfirm, {
			props: {
				cancel: {},
				confirm: { label: "Pull" },
				children: another,
			},
		});

		expect(buttonNames()).toEqual(["Cancel", "Force Push", "Pull"]);
	});

	it("reports each press to its own handler", async () => {
		const pressed: string[] = [];
		render(CancelConfirm, {
			props: {
				cancel: { onclick: () => pressed.push("cancel") },
				confirm: { label: "Save", onclick: () => pressed.push("confirm") },
			},
		});

		await fireEvent.click(screen.getByText("Save"));
		await fireEvent.click(screen.getByText("Cancel"));

		expect(pressed).toEqual(["confirm", "cancel"]);
	});

	it("holds each button on its own terms", () => {
		render(CancelConfirm, {
			props: {
				cancel: { "aria-label": "Cancel rebase preview" },
				confirm: { label: "Start Rebase", disabled: true },
			},
		});

		expect(
			screen.getByRole("button", { name: "Cancel rebase preview" }),
		).not.toHaveAttribute("aria-disabled");
		expect(
			screen.getByRole("button", { name: "Start Rebase" }),
		).toHaveAttribute("aria-disabled", "true");
	});
});
