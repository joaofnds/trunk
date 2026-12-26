import { fireEvent, render, screen } from "@testing-library/svelte";
import { tick } from "svelte";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { clockContext } from "../../__tests__/helpers/clock-context.js";
import { aRebase } from "../../__tests__/helpers/operations.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import UpdateStagingHarness from "../../__tests__/helpers/staging/update-staging-harness.svelte";
import { anUpdatePermit } from "../../__tests__/helpers/update-permit.js";
import { setUpdateFrozen } from "../../lib/update-freeze.js";
import { UpdatePreparation } from "../../lib/updates/updates-lifecycle.js";

let host: RepositoryReadHost;
beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
});
afterEach(() => setUpdateFrozen(false));

async function openPausedRebase(message: string) {
	host.seedResponse("get_operation_state", aRebase({ message }));
	const installed: string[] = [];
	const preparation = new UpdatePreparation({
		prepare: async () => anUpdatePermit("permit"),
		drained: async () => {},
		install: async (version) => {
			installed.push(version);
		},
		abort: async () => {},
		freeze: setUpdateFrozen,
		settle: tick,
		waiting: () => {},
	});
	render(UpdateStagingHarness, {
		props: { preparation },
		context: clockContext(),
	});
	await screen.findByTestId("rebase-footer");
	await tick();
	return { preparation, installed };
}

describe("StagingPanel update preparation", () => {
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
			const view = await openPausedRebase(message);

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
		const view = await openPausedRebase("subject\n\nbody");

		await fireEvent.input(screen.getByRole("textbox", { name: field }), {
			target: { value },
		});
		await expect(view.preparation.install("2.0.0")).rejects.toThrow(
			"paused rebase message",
		);

		expect(view.installed).toEqual([]);
	});
});
