import { fireEvent, render, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	aFileChange,
	FakeFileHistories,
} from "../__tests__/helpers/fake-file-histories.js";
import { FileHistoryVisit } from "../lib/file-history-visit.svelte.js";
import HistoryReturn from "./HistoryReturn.svelte";

const TIP = "c0ffee0000000000000000000000000000000000";
const RETRY = { commit: TIP, path: "src/net/retry.ts" };
const NEWEST = aFileChange(TIP);
const OLDER = aFileChange("5eed000000000000000000000000000000000000");
const NOTHING_TO_REOPEN = () => Promise.resolve();

describe("HistoryReturn", () => {
	const histories = new FakeFileHistories();

	beforeEach(() => {
		histories.reset();
		histories.seed(RETRY, [NEWEST, OLDER]);
	});

	async function leftAtOlder() {
		const visit = new FileHistoryVisit({ histories });
		await visit.open(RETRY);
		visit.show(OLDER);
		visit.leave(NOTHING_TO_REOPEN);
		render(HistoryReturn, { visit });
		return visit;
	}

	it("offers the way back to the history the reader left, by its file", async () => {
		await leftAtOlder();

		expect(
			screen.getByRole("button", { name: "Back to history" }),
		).toBeInTheDocument();
		expect(screen.getByText("retry.ts")).toBeInTheDocument();
	});

	it("brings back the history at the version the reader left", async () => {
		const visit = await leftAtOlder();

		await fireEvent.click(
			screen.getByRole("button", { name: "Back to history" }),
		);

		expect(visit.file).toEqual(RETRY);
		expect(visit.version?.commit).toBe(OLDER.commit);
		expect(screen.queryByRole("button", { name: "Back to history" })).toBe(
			null,
		);
	});

	it("goes away when dismissed, leaving the history closed", async () => {
		const visit = await leftAtOlder();

		await fireEvent.click(screen.getByRole("button", { name: "Dismiss" }));

		expect(visit.file).toBeNull();
		expect(screen.queryByRole("button", { name: "Back to history" })).toBe(
			null,
		);
	});

	it("shows nothing while no history was left", () => {
		render(HistoryReturn, { visit: new FileHistoryVisit({ histories }) });

		expect(screen.queryByRole("button", { name: "Back to history" })).toBe(
			null,
		);
	});
});
