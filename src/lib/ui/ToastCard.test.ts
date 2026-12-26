import { fireEvent, render, screen } from "@testing-library/svelte";
import { createRawSnippet } from "svelte";
import { describe, expect, it } from "vitest";
import ToastCard from "./ToastCard.svelte";

const message = createRawSnippet(() => ({
	render: () => "<span>Pushed main to origin</span>",
}));

describe("ToastCard", () => {
	it("is a button named by its message that submits nothing", () => {
		render(ToastCard, { props: { children: message } });

		expect(
			screen.getByRole("button", { name: "Pushed main to origin" }),
		).toHaveAttribute("type", "button");
	});

	it("casts the large shadow over the app", () => {
		render(ToastCard, { props: { children: message } });

		expect(screen.getByRole("button")).toHaveClass("shadow-lg");
	});

	it("keeps each line of its message and wraps a word too long for the card", () => {
		render(ToastCard, { props: { children: message } });

		expect(screen.getByRole("button")).toHaveClass(
			"whitespace-pre-line",
			"wrap-anywhere",
		);
	});

	it("scrolls a message taller than a dropdown list may grow", () => {
		render(ToastCard, { props: { children: message } });

		expect(screen.getByRole("button")).toHaveClass(
			"max-h-dropdown-max",
			"overflow-y-auto",
		);
	});

	it("paints as news on the raised surface unless a tone is named", () => {
		render(ToastCard, { props: { children: message } });

		expect(screen.getByRole("button")).toHaveClass(
			"bg-surface-raised",
			"text-text",
		);
	});

	it("shows a pointer and the shared focus ring", () => {
		render(ToastCard, { props: { children: message } });

		expect(screen.getByRole("button")).toHaveClass(
			"cursor-pointer",
			"focus-visible:outline-2",
			"focus-visible:outline-offset-1",
			"focus-visible:outline-accent",
		);
	});

	it("sets a failure in the danger color", () => {
		render(ToastCard, { props: { tone: "danger", children: message } });

		expect(screen.getByRole("button")).toHaveClass("text-danger");
	});

	it("reports a click to its caller", async () => {
		const clicks: MouseEvent[] = [];
		render(ToastCard, {
			props: { onclick: (event) => clicks.push(event), children: message },
		});

		await fireEvent.click(screen.getByRole("button"));

		expect(clicks).toHaveLength(1);
	});
});
