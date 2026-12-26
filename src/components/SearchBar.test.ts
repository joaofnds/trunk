import { fireEvent, screen } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import {
	searchBar,
	searchField,
	showSearchBar,
} from "../__tests__/helpers/shown-search-bar.js";
import SearchBar from "./SearchBar.svelte";

describe(SearchBar, () => {
	it("asks for what is written in it", async () => {
		const asked = showSearchBar();

		await fireEvent.input(searchField(), { target: { value: "hello" } });

		expect(asked).toEqual(["search hello"]);
	});

	it.each([
		["Enter", {}, "next"],
		["Shift+Enter", { shiftKey: true }, "previous"],
	])("steps on %s to the %s match", async (_, modifiers, step) => {
		const asked = showSearchBar();

		await fireEvent.keyDown(searchField(), { key: "Enter", ...modifiers });

		expect(asked).toEqual([step]);
	});

	it.each([
		["Next match", "next"],
		["Previous match", "previous"],
	])("steps on a press of %s", async (name, step) => {
		const asked = showSearchBar({ text: "fix", total: 2 });

		await fireEvent.click(screen.getByRole("button", { name }));

		expect(asked).toEqual([step]);
	});

	it("closes on Escape", async () => {
		const asked = showSearchBar();

		await fireEvent.keyDown(searchField(), { key: "Escape" });

		expect(asked).toEqual(["close"]);
	});

	it("closes on Escape from one of its buttons, and keeps the key", async () => {
		const asked = showSearchBar();
		const close = screen.getByRole("button", { name: "Close search" });
		close.focus();

		const unhandled = await fireEvent.keyDown(close, { key: "Escape" });

		expect(asked).toEqual(["close"]);
		expect(unhandled).toBe(false);
	});

	it("keeps Close available with no match to step through", () => {
		showSearchBar();

		expect(
			screen.getByRole("button", { name: "Previous match" }),
		).toBeDisabled();
		expect(screen.getByRole("button", { name: "Next match" })).toBeDisabled();
		expect(screen.getByRole("button", { name: "Close search" })).toBeEnabled();
	});

	describe("the count", () => {
		it("places the match on show among the rest", () => {
			showSearchBar({ text: "fix", total: 5, index: 2 });

			expect(screen.getByText("3 of 5")).toBeInTheDocument();
		});

		it("says when nothing matches", () => {
			showSearchBar({ text: "xyz" });

			expect(screen.getByText("0 matches")).toBeInTheDocument();
		});

		it("has the region it is read from before there is one", () => {
			showSearchBar();

			const region = searchBar().querySelector("[aria-live=polite]");
			expect(region?.textContent).toBe("");
		});

		it("waits for the query's answer", () => {
			showSearchBar({ text: "xyz", searching: true });

			expect(screen.queryByText("0 matches")).toBeNull();
		});

		it("is absent with nothing written", () => {
			showSearchBar();

			expect(screen.queryByText("0 matches")).toBeNull();
			expect(screen.queryByText(/of/)).toBeNull();
		});
	});

	it("floats on a Popover bar, the frame of its field", () => {
		showSearchBar();

		expect(searchBar().firstElementChild).toHaveClass("popover-bar");
	});

	describe("inline, as the frame of its field", () => {
		beforeEach(() => {
			document.documentElement.style.setProperty(
				"--color-border-control",
				"rgb(4, 5, 6)",
			);
		});

		afterEach(() => {
			document.documentElement.style.removeProperty("--color-border-control");
		});

		it("steps its edge up to a control's while its field has the focus, and draws no ring", () => {
			showSearchBar({ placement: "inline" });

			searchField().focus();

			const bar = getComputedStyle(searchBar());
			expect(bar.borderColor).toBe("rgb(4, 5, 6)");
			expect(bar.outlineStyle).not.toBe("solid");
		});

		it("rests its edge once the focus leaves", () => {
			showSearchBar({ placement: "inline" });
			searchField().focus();

			searchField().blur();

			expect(getComputedStyle(searchBar()).borderColor).not.toBe(
				"rgb(4, 5, 6)",
			);
		});
	});
});
