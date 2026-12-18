import { fireEvent, render, screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	aFileChange,
	FakeFileHistories,
} from "../__tests__/helpers/fake-file-histories.js";
import { FileHistoryVisit } from "../lib/file-history-visit.svelte.js";
import FileHistoryPanel from "./FileHistoryPanel.svelte";

const TIP = "c0ffee0000000000000000000000000000000000";
const RETRY = { commit: TIP, path: "src/retry.ts" };
const NEWEST = aFileChange(TIP, { summary: "Retry with jitter" });
const RENAME = aFileChange("5eed000000000000000000000000000000000000", {
	summary: "Name the module for what it does",
	authorName: "Bo Chen",
	change: { kind: "renamed", oldPath: "src/backoff.ts", edited: false },
});
const OLDEST = aFileChange("decade0000000000000000000000000000000000", {
	summary: "Back off before retrying",
	path: "src/backoff.ts",
	change: { kind: "added" },
});

describe("FileHistoryPanel", () => {
	const histories = new FakeFileHistories();

	beforeEach(() => {
		histories.reset();
		histories.seed(RETRY, [NEWEST, RENAME, OLDEST]);
	});

	async function opened(): Promise<FileHistoryVisit> {
		const visit = new FileHistoryVisit({ histories });
		await visit.open(RETRY);
		render(FileHistoryPanel, { visit });
		return visit;
	}

	function changes(): HTMLElement {
		return screen.getByRole("listbox", { name: "Changes to src/retry.ts" });
	}

	it("lists each change with its subject, author and commit", async () => {
		await opened();

		const newest = within(changes()).getAllByRole("option")[0];

		expect(newest).toHaveTextContent("Retry with jitter");
		expect(newest).toHaveTextContent("Ana Lima");
		expect(newest).toHaveTextContent("c0ffee0");
	});

	it("names where a renamed file came from", async () => {
		await opened();

		const rename = within(changes()).getAllByRole("option")[1];

		expect(rename).toHaveTextContent("Renamed from src/backoff.ts");
	});

	it("names the path the file had in a change before its rename", async () => {
		await opened();

		const oldest = within(changes()).getAllByRole("option")[2];

		expect(oldest).toHaveTextContent("src/backoff.ts");
	});

	it("shows the version of the change the reader presses", async () => {
		const visit = await opened();
		const rename = within(changes()).getAllByRole("option")[1];

		await fireEvent.click(rename);

		expect(visit.version?.commit).toBe(RENAME.commit);
		expect(rename).toHaveAttribute("aria-selected", "true");
	});

	it("steps to the older change with the down arrow", async () => {
		const visit = await opened();
		visit.show(NEWEST);

		await fireEvent.keyDown(changes(), { key: "ArrowDown" });

		expect(visit.version?.commit).toBe(RENAME.commit);
	});

	it("reads older changes on request", async () => {
		histories.pageSize = 2;
		await opened();

		await fireEvent.click(
			screen.getByRole("button", { name: "Show older changes" }),
		);

		expect(
			await within(changes()).findByText("Back off before retrying"),
		).toBeInTheDocument();
	});

	describe("Escape", () => {
		it("returns to the diff from the version the reader reads", async () => {
			const visit = await opened();
			visit.show(RENAME);

			await fireEvent.keyDown(changes(), { key: "Escape" });

			expect(visit.version).toBeNull();
		});

		it("closes the history while the reader reads the diff", async () => {
			const visit = await opened();

			await fireEvent.keyDown(changes(), { key: "Escape" });

			expect(visit.file).toBeNull();
		});
	});

	describe("when the history cannot be read", () => {
		it("says why, and reads it again on request", async () => {
			histories.failOn(RETRY, "git exited with status 128");
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			render(FileHistoryPanel, { visit });
			histories.reset();
			histories.seed(RETRY, [NEWEST]);

			expect(screen.getByRole("status")).toHaveTextContent(
				"git exited with status 128",
			);
			await fireEvent.click(screen.getByRole("button", { name: "Retry" }));

			expect(
				await within(changes()).findByText("Retry with jitter"),
			).toBeInTheDocument();
		});
	});
});
