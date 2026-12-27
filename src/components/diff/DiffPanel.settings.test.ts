import { fireEvent, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	chooseFromMore,
	diffPanelHost,
	menuOffers,
	openMore,
} from "../../__tests__/helpers/diff/diff-panel-host.js";
import { showSharingPreferences } from "../../__tests__/helpers/diff/sharing-preferences.js";
import { showDiff } from "../../__tests__/helpers/diff/shown-diff.js";
import type { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { DiffPreferences } from "../../lib/diff/diff-preferences.svelte.js";
import DiffPanel from "./DiffPanel.svelte";

let host: RepositoryReadHost;

beforeEach(() => {
	host = diffPanelHost();
});

describe(DiffPanel, () => {
	describe("word wrap", () => {
		it("saves word wrap once the reader turns it on", async () => {
			await showDiff();

			await chooseFromMore(host, "Wrap Lines");

			expect(host.preferences.get("diff_word_wrap")).toBe(true);
		});

		it("shows word wrap checked once the reader turns it on", async () => {
			await showDiff();
			await openMore(host);
			await menuOffers(host, "Wrap Lines");
			expect(host.contextMenu.checked("Wrap Lines")).toBe(false);

			await chooseFromMore(host, "Wrap Lines");

			await openMore(host);
			await menuOffers(host, "Wrap Lines");
			expect(host.contextMenu.checked("Wrap Lines")).toBe(true);
		});
	});

	describe("settings shared between open diffs", () => {
		it.each([
			"Ignore Whitespace Changes",
			"Show Invisible Characters",
			"Wrap Lines",
		])(
			"shows %s turned on in one open diff in every other diff open at once",
			async (toggle) => {
				const diffPreferences = new DiffPreferences();
				const changed = showSharingPreferences(diffPreferences);
				const other = showSharingPreferences(diffPreferences);

				await chooseFromMore(host, toggle, changed.container);

				await openMore(host, other.container);
				await menuOffers(host, toggle);
				expect(host.contextMenu.checked(toggle)).toBe(true);
			},
		);

		it("shows the layout chosen in one open diff in every other diff open at once", async () => {
			const diffPreferences = new DiffPreferences();
			const changed = showSharingPreferences(diffPreferences);
			const other = showSharingPreferences(diffPreferences);

			await fireEvent.click(
				within(changed.container).getByRole("button", {
					name: "Side-by-side view",
				}),
			);

			expect(
				within(other.container).getByRole("button", { name: "Inline view" }),
			).toBeTruthy();
		});

		it("shows the markdown view chosen in one open diff in every other diff open at once", async () => {
			host.seedResponse("render_markdown_diff", {
				rows: [],
				whitespaceOnly: false,
				changedLines: [],
			});
			const diffPreferences = new DiffPreferences();
			const changed = showSharingPreferences(diffPreferences, "README.md");
			const other = showSharingPreferences(diffPreferences, "README.md");

			await fireEvent.click(
				within(changed.container).getByRole("button", {
					name: "Show rendered markdown",
				}),
			);

			expect(
				within(other.container).getByRole("button", { name: "Show source" }),
			).toBeTruthy();
		});
	});
});
