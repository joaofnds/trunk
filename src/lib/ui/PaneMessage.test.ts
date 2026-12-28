import { render, screen } from "@testing-library/svelte";
import { createRawSnippet } from "svelte";
import { describe, expect, it } from "vitest";
import PaneMessage from "./PaneMessage.svelte";

const SENTENCE = "The diff could not be read.";
const children = createRawSnippet(() => ({
	render: () => `<span>${SENTENCE}</span>`,
}));
const actions = createRawSnippet(() => ({
	render: () => "<button>Retry</button>",
}));

describe(PaneMessage, () => {
	it.each(["busy", "attention"] as const)(
		"says a pane that is %s as a status",
		(tone) => {
			render(PaneMessage, { props: { tone, children } });

			expect(screen.getByRole("status")).toHaveTextContent(SENTENCE);
		},
	);

	it("comes into sight late for a read that has only begun", () => {
		const { container } = render(PaneMessage, {
			props: { tone: "busy", children },
		});

		expect(container.firstElementChild).toHaveClass("animate-appear-late");
	});

	it("stays in sight when what it already says turns busy", async () => {
		const { container, rerender } = render(PaneMessage, {
			props: { tone: "attention", children },
		});

		await rerender({ tone: "busy" });

		expect(container.firstElementChild).not.toHaveClass("animate-appear-late");
	});

	it("stays in sight when it turns busy a second time", async () => {
		const { container, rerender } = render(PaneMessage, {
			props: { tone: "busy", children },
		});
		await rerender({ tone: "attention" });

		await rerender({ tone: "busy" });

		expect(container.firstElementChild).not.toHaveClass("animate-appear-late");
	});

	it("says a pane that failed as an alert", () => {
		render(PaneMessage, { props: { tone: "fault", children } });

		expect(screen.getByRole("alert")).toHaveTextContent(SENTENCE);
	});

	it("announces nothing for a pane that waits for the user", () => {
		render(PaneMessage, { props: { children } });

		expect(screen.getByText(SENTENCE)).toBeVisible();
		expect(screen.queryByRole("status")).toBeNull();
		expect(screen.queryByRole("alert")).toBeNull();
	});

	it("marks its sentence with its tone", () => {
		const { container } = render(PaneMessage, {
			props: { tone: "fault", children },
		});

		expect(container.querySelector('[aria-hidden="true"]')).toHaveClass(
			"bg-danger",
		);
	});

	it("draws no mark without a tone", () => {
		const { container } = render(PaneMessage, { props: { children } });

		expect(container.querySelector('[aria-hidden="true"]')).toBeNull();
	});

	it("says the cause with the failure", () => {
		render(PaneMessage, {
			props: { tone: "fault", children, cause: "object not found" },
		});

		expect(screen.getByRole("alert")).toHaveTextContent(
			/read\.\s*object not found/,
		);
	});

	it("sets a failure off from the muted cause under it", () => {
		render(PaneMessage, {
			props: { tone: "fault", children, cause: "object not found" },
		});

		expect(screen.getByText(SENTENCE).parentElement).toHaveClass("text-text");
		expect(screen.getByText("object not found")).not.toHaveClass("text-text");
	});

	it("keeps its actions out of what it announces", () => {
		render(PaneMessage, { props: { tone: "fault", children, actions } });

		expect(screen.getByRole("button", { name: "Retry" })).toBeVisible();
		expect(screen.getByRole("alert")).not.toHaveTextContent("Retry");
	});
});
