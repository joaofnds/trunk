import { fireEvent, screen } from "@testing-library/svelte";

import { afterEach, beforeEach, describe, expect, it } from "vitest";

import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { openPausedRebase } from "../../__tests__/helpers/staging/paused-rebase.js";
import { setUpdateFrozen } from "../../lib/update-freeze.js";
import StagingPanel from "./StagingPanel.svelte";

let host: RepositoryReadHost;
beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
});
afterEach(() => setUpdateFrozen(false));

describe(StagingPanel, () => {
	describe("update preparation", () => {
		it.each([
			{ name: "one newline", message: "subject\nbody" },
			{ name: "standard separator", message: "subject\n\nbody" },
			{ name: "comment lines", message: "subject\n# comment\n\nbody\n" },
			{
				name: "body whitespace",
				message: "subject\n\n  indented body\n\nsecond paragraph",
			},
		])(
			"accepts an unchanged paused rebase message with $name",
			async ({ message }) => {
				const view = await openPausedRebase(host, message);

				await view.preparation.install("2.0.0");

				expect(view.installed).toEqual(["2.0.0"]);
			},
		);
		it.each([
			{ field: "Summary", value: "edited subject" },
			{ field: "Description", value: "edited body" },
			{ field: "Summary", value: "subject " },
			{ field: "Description", value: "body\n" },
		])("blocks the authored $field edit '$value'", async ({ field, value }) => {
			const view = await openPausedRebase(host, "subject\n\nbody");

			await fireEvent.input(screen.getByRole("textbox", { name: field }), {
				target: { value },
			});
			await expect(view.preparation.install("2.0.0")).rejects.toThrow(
				"paused rebase message",
			);

			expect(view.installed).toEqual([]);
		});
	});
});
