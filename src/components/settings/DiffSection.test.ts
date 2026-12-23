import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { DiffPreferences } from "../../lib/diff/diff-preferences.svelte.js";
import DiffSection from "./DiffSection.svelte";

const LINE_CREDIT = "Show who changed the line you're on";

describe("DiffSection", () => {
	let host: RepositoryReadHost;
	beforeEach(() => {
		host = RepositoryReadHost.untilTestEnds();
	});

	it("shows whether a chosen line names who last changed it", () => {
		const preferences = DiffPreferences.defaults();
		preferences.changeLineCredit(false);

		render(DiffSection, { props: { preferences } });

		expect(screen.getByRole("switch", { name: LINE_CREDIT })).not.toBeChecked();
	});

	it("turns the line credit off for every diff, and keeps it for the next launch", async () => {
		const preferences = DiffPreferences.defaults();
		render(DiffSection, { props: { preferences } });

		await fireEvent.click(screen.getByRole("switch", { name: LINE_CREDIT }));

		expect(preferences.lineCredit).toBe(false);
		await waitFor(() =>
			expect(host.preferences.get("diff_line_credit")).toBe(false),
		);
	});
});
