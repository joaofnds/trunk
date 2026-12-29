import { fireEvent, render, screen, within } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { findButton } from "../../__tests__/helpers/button-named.js";
import { stubLayout } from "../../__tests__/helpers/layout-stub.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import {
	fontsListed,
	openPalette,
	typeFont,
} from "../../__tests__/helpers/settings/font-palette.js";
import { messagesShown } from "../../__tests__/helpers/shown-toasts.js";
import {
	pageFonts,
	setPageFonts,
} from "../../lib/settings/page-fonts.svelte.js";
import FontsSection from "./FontsSection.svelte";

const ROW_HEIGHT = 30;

let host: RepositoryReadHost;

describe(FontsSection, () => {
	beforeEach(() => {
		host = RepositoryReadHost.untilTestEnds();
		host.seedResponse("list_fonts", [
			{ name: "Charter", monospace: false },
			{ name: "Inter", monospace: false },
			{ name: "Menlo", monospace: true },
		]);
		stubLayout({
			height: 10 * ROW_HEIGHT,
			measure: (element) =>
				element.matches('[data-testid="row-probe"]')
					? { height: ROW_HEIGHT }
					: undefined,
		});
	});

	afterEach(() => {
		setPageFonts({});
	});

	it("shows the font each kind of text is drawn in", async () => {
		setPageFonts({ interface: "Inter" });

		render(FontsSection);

		expect(await findButton("Interface font: Inter")).toBeVisible();
		expect(await findButton("Text font: Same as interface")).toBeVisible();
		expect(await findButton("Monospace font: Default")).toBeVisible();
	});

	it("draws in the font chosen from the list", async () => {
		render(FontsSection);
		const palette = await openPalette("Text font: Same as interface");

		await fireEvent.click(
			within(palette).getByRole("option", { name: "Charter" }),
		);

		expect(pageFonts()).toEqual({ text: "Charter" });
		expect(await findButton("Text font: Charter")).toBeVisible();
		expect(screen.queryByRole("dialog")).toBeNull();
	});

	it("goes back to the default from the same list", async () => {
		setPageFonts({ interface: "Inter", monospace: "Menlo" });
		render(FontsSection);
		const palette = await openPalette("Monospace font: Menlo");

		await fireEvent.click(
			within(palette).getByRole("option", { name: "Default" }),
		);

		expect(await findButton("Monospace font: Default")).toBeVisible();
		expect(pageFonts()).toEqual({ interface: "Inter" });
	});

	it("says which font on the list is in use", async () => {
		setPageFonts({ interface: "Inter" });
		render(FontsSection);

		const palette = await openPalette("Interface font: Inter");

		expect(fontsListed(palette)).toEqual([
			"Inter, in use",
			"Default",
			"Charter",
			"Menlo",
		]);
	});

	it("keeps the font in use when the list is cancelled", async () => {
		setPageFonts({ interface: "Inter" });
		render(FontsSection);
		const palette = await openPalette("Interface font: Inter");

		await fireEvent.keyDown(await typeFont(palette, "Charter"), {
			key: "Escape",
		});

		expect(screen.queryByRole("dialog")).toBeNull();
		expect(pageFonts()).toEqual({ interface: "Inter" });
	});

	it("takes a font by the name typed where the installed ones cannot be listed", async () => {
		host.seedResponse("list_fonts", []);
		render(FontsSection);
		const palette = await openPalette("Monospace font: Default");

		await fireEvent.keyDown(await typeFont(palette, "Fira Code"), {
			key: "Enter",
		});

		expect(pageFonts()).toEqual({ monospace: "Fira Code" });
	});

	it("says the fonts could not be listed, and still takes one by name", async () => {
		const list = host.holdNextReply("list_fonts");
		render(FontsSection);
		await list.entered;
		list.reject({ code: "io_error", message: "the font server is gone" });
		const palette = await openPalette("Interface font: Default");

		await fireEvent.keyDown(await typeFont(palette, "Inter"), { key: "Enter" });

		expect(messagesShown()).toEqual([
			"Could not list the installed fonts: the font server is gone",
		]);
		expect(pageFonts()).toEqual({ interface: "Inter" });
	});
});
