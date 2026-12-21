import { fireEvent, render, screen, within } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { restoreLayout, stubLayout } from "../__tests__/helpers/layout-stub.js";
import { RepositoryReadHost } from "../__tests__/helpers/repository-read-host.js";
import { pageFonts, setPageFonts } from "../lib/page-fonts.svelte.js";
import { _resetToasts, toasts } from "../lib/toast.svelte.js";
import FontsSection from "./FontsSection.svelte";

const ROW_HEIGHT = 30;

let host: RepositoryReadHost;

/** The control that shows the font in use and opens the list of them. */
function control(name: string): Promise<HTMLElement> {
	return screen.findByRole("button", { name });
}

async function openFrom(name: string): Promise<HTMLElement> {
	await fireEvent.click(await control(name));

	return screen.findByRole("dialog");
}

function listed(palette: HTMLElement): string[] {
	return within(palette)
		.getAllByRole("option")
		.map((option) => option.getAttribute("aria-label") ?? "");
}

async function type(palette: HTMLElement, name: string): Promise<HTMLElement> {
	const field = within(palette).getByRole("combobox");
	await fireEvent.input(field, { target: { value: name } });

	return field;
}

describe("FontsSection", () => {
	beforeEach(() => {
		host = new RepositoryReadHost();
		host.install();
		host.seedResponse("list_fonts", [
			{ name: "Charter", monospace: false },
			{ name: "Inter", monospace: false },
			{ name: "Menlo", monospace: true },
		]);
		stubLayout({
			height: 10 * ROW_HEIGHT,
			measure: (el) =>
				el.matches(".finder-row-probe") ? { height: ROW_HEIGHT } : undefined,
		});
	});

	afterEach(() => {
		restoreLayout();
		host.dispose();
		setPageFonts({});
		_resetToasts();
	});

	it("shows the font each kind of text is drawn in", async () => {
		setPageFonts({ interface: "Inter" });

		render(FontsSection);

		expect(await control("Interface font: Inter")).toBeVisible();
		expect(await control("Text font: Same as interface")).toBeVisible();
		expect(await control("Monospace font: Default")).toBeVisible();
	});

	it("draws in the font chosen from the list", async () => {
		render(FontsSection);
		const palette = await openFrom("Text font: Same as interface");

		await fireEvent.click(
			within(palette).getByRole("option", { name: "Charter" }),
		);

		expect(pageFonts()).toEqual({ text: "Charter" });
		expect(await control("Text font: Charter")).toBeVisible();
		expect(screen.queryByRole("dialog")).toBeNull();
	});

	it("goes back to the default from the same list", async () => {
		setPageFonts({ interface: "Inter", monospace: "Menlo" });
		render(FontsSection);
		const palette = await openFrom("Monospace font: Menlo");

		await fireEvent.click(
			within(palette).getByRole("option", { name: "Default" }),
		);

		expect(await control("Monospace font: Default")).toBeVisible();
		expect(pageFonts()).toEqual({ interface: "Inter" });
	});

	it("says which font on the list is in use", async () => {
		setPageFonts({ interface: "Inter" });
		render(FontsSection);

		const palette = await openFrom("Interface font: Inter");

		expect(listed(palette)).toEqual([
			"Inter, in use",
			"Default",
			"Charter",
			"Menlo",
		]);
	});

	it("keeps the font in use when the list is cancelled", async () => {
		setPageFonts({ interface: "Inter" });
		render(FontsSection);
		const palette = await openFrom("Interface font: Inter");

		await fireEvent.keyDown(await type(palette, "Charter"), { key: "Escape" });

		expect(screen.queryByRole("dialog")).toBeNull();
		expect(pageFonts()).toEqual({ interface: "Inter" });
	});

	it("takes a font by the name typed where the installed ones cannot be listed", async () => {
		host.seedResponse("list_fonts", []);
		render(FontsSection);
		const palette = await openFrom("Monospace font: Default");

		await fireEvent.keyDown(await type(palette, "Fira Code"), { key: "Enter" });

		expect(pageFonts()).toEqual({ monospace: "Fira Code" });
	});

	it("says the fonts could not be listed, and still takes one by name", async () => {
		const list = host.holdNextReply("list_fonts");
		render(FontsSection);
		await list.entered;
		list.reject({ code: "io", message: "the font server is gone" });
		const palette = await openFrom("Interface font: Default");

		await fireEvent.keyDown(await type(palette, "Inter"), { key: "Enter" });

		expect(toasts.items.map(({ message }) => message)).toEqual([
			"Could not list the installed fonts",
		]);
		expect(pageFonts()).toEqual({ interface: "Inter" });
	});
});
