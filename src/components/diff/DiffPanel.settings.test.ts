import { fireEvent, render, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { clockContext } from "../../__tests__/helpers/clock-context.js";
import DiffPanel from "../../__tests__/helpers/controlled-diff-panel.svelte";
import { testDiff } from "../../__tests__/helpers/diff-panel-files.js";
import {
	chooseFromMore,
	diffPanelHost,
	menuOffers,
	openMore,
} from "../../__tests__/helpers/diff-panel-host.js";
import type { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { diffProps, showDiff } from "../../__tests__/helpers/shown-diff.js";
import { DiffPreferences } from "../../lib/diff/diff-preferences.svelte.js";
import { pathKey } from "../../lib/files/file-status.js";

let host: RepositoryReadHost;

beforeEach(() => {
	host = diffPanelHost();
});

describe("DiffPanel word wrap", () => {
	async function renderUnwrapped() {
		await showDiff();
	}

	it("saves word wrap once the reader turns it on", async () => {
		await renderUnwrapped();

		await chooseFromMore(host, "Wrap lines");

		expect(host.preferences.get("diff_word_wrap")).toBe(true);
	});

	it("shows word wrap checked once the reader turns it on", async () => {
		await renderUnwrapped();
		await openMore(host);
		await menuOffers(host, "Wrap lines");
		expect(host.contextMenu.checked("Wrap lines")).toBe(false);

		await chooseFromMore(host, "Wrap lines");

		await openMore(host);
		await menuOffers(host, "Wrap lines");
		expect(host.contextMenu.checked("Wrap lines")).toBe(true);
	});
});

describe("DiffPanel settings shared between open diffs", () => {
	function renderSharing(
		diffPreferences: DiffPreferences,
		path = testDiff.path,
	) {
		return render(DiffPanel, {
			props: diffProps({
				fileDiffs: [{ ...testDiff, path }],
				selectedPath: pathKey(path),
				diffPreferences,
			}),
			context: clockContext(),
		});
	}

	it.each([
		"Ignore whitespace changes",
		"Show invisible characters",
		"Wrap lines",
	])(
		"shows %s turned on in one open diff in every other diff open at once",
		async (toggle) => {
			const diffPreferences = DiffPreferences.defaults();
			const changed = renderSharing(diffPreferences);
			const other = renderSharing(diffPreferences);

			await chooseFromMore(host, toggle, changed.container);

			await openMore(host, other.container);
			await menuOffers(host, toggle);
			expect(host.contextMenu.checked(toggle)).toBe(true);
		},
	);

	it("shows the layout chosen in one open diff in every other diff open at once", async () => {
		const diffPreferences = DiffPreferences.defaults();
		const changed = renderSharing(diffPreferences);
		const other = renderSharing(diffPreferences);

		await fireEvent.click(
			within(changed.container).getByTitle("Side-by-side view"),
		);

		expect(within(other.container).getByTitle("Inline view")).toBeTruthy();
	});

	it("shows the markdown view chosen in one open diff in every other diff open at once", async () => {
		host.seedResponse("render_markdown_diff", {
			rows: [],
			whitespaceOnly: false,
			changedLines: [],
		});
		const diffPreferences = DiffPreferences.defaults();
		const changed = renderSharing(diffPreferences, "README.md");
		const other = renderSharing(diffPreferences, "README.md");

		await fireEvent.click(
			within(changed.container).getByTitle("Show rendered markdown"),
		);

		expect(within(other.container).getByTitle("Show source")).toBeTruthy();
	});
});
