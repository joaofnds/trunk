import { render, screen } from "@testing-library/svelte";
import { createRawSnippet } from "svelte";
import { describe, expect, it } from "vitest";
import Callout from "./Callout.svelte";

const text = createRawSnippet(() => ({ render: () => "<span>Note</span>" }));
const action = createRawSnippet(() => ({
	render: () => "<span>Do it</span>",
}));

/** The note, by the role its tone gives it. */
function frame(role: "note" | "alert" = "note"): HTMLElement {
	return screen.getByRole(role);
}

describe("Callout", () => {
	it("frames a note in the neutral tint unless a tone is named", () => {
		render(Callout, { props: { children: text } });

		expect(frame()).toHaveClass("border-border", "bg-muted-bg");
	});

	it.each([
		["warning", "border-warning-border"],
		["danger", "border-danger-border"],
	] as const)("frames the %s tone", (tone, paint) => {
		render(Callout, { props: { tone, children: text } });

		expect(frame(tone === "danger" ? "alert" : "note")).toHaveClass(paint);
	});

	it("announces a failure as an alert", () => {
		render(Callout, { props: { tone: "danger", children: text } });

		expect(screen.getByRole("alert")).toHaveTextContent("Note");
	});

	it("leaves a warning to be read in its place, as a note", () => {
		render(Callout, { props: { tone: "warning", children: text } });

		expect(screen.queryByRole("alert")).toBeNull();
		expect(frame()).toHaveTextContent("Note");
	});

	it("reads its actions after its text", () => {
		render(Callout, { props: { children: text, action } });

		expect(frame()).toHaveTextContent(/Note\s*Do it/);
	});
});
