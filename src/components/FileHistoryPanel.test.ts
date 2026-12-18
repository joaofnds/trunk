import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { fireEvent, render, screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it, vi } from "vitest";
import {
	aChangedFile,
	aFileChange,
	FakeFileHistories,
} from "../__tests__/helpers/fake-file-histories.js";
import { FileHistoryVisit } from "../lib/file-history-visit.svelte.js";
import FileHistoryPanel from "./FileHistoryPanel.svelte";

vi.mock("@tauri-apps/plugin-clipboard-manager", () => ({
	writeText: vi.fn().mockResolvedValue(undefined),
}));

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
		vi.mocked(writeText).mockClear();
		onshowcommit.mockClear();
		histories.reset();
		histories.seed(RETRY, [NEWEST, RENAME, OLDEST]);
	});

	const onshowcommit = vi.fn();

	async function opened(): Promise<FileHistoryVisit> {
		const visit = new FileHistoryVisit({ histories });
		await visit.open(RETRY);
		render(FileHistoryPanel, { visit, onshowcommit });
		return visit;
	}

	function changes(): HTMLElement {
		return screen.getByRole("listbox", { name: "Versions of src/retry.ts" });
	}

	it("lists each change with its subject and author", async () => {
		await opened();

		const newest = within(changes()).getAllByRole("option")[0];

		expect(newest).toHaveTextContent("Retry with jitter");
		expect(newest).toHaveTextContent("Ana Lima");
	});

	it("copies a change's full SHA without choosing its version", async () => {
		const visit = await opened();

		await fireEvent.click(
			screen.getByRole("button", { name: "Copy SHA 5eed000" }),
		);

		expect(vi.mocked(writeText)).toHaveBeenCalledWith(RENAME.commit);
		expect(visit.version).toBeNull();
	});

	it("copies the full SHA of the commit the history starts from", async () => {
		await opened();

		await fireEvent.click(
			screen.getByRole("button", {
				name: "Copy SHA c0ffee0, where the history starts",
			}),
		);

		expect(vi.mocked(writeText)).toHaveBeenCalledWith(TIP);
	});

	it("counts the version the reader reads among those listed", async () => {
		const visit = await opened();

		visit.show(RENAME);

		expect(await screen.findByText("Version 2 of 3")).toBeInTheDocument();
	});

	it("announces the version the reader steps to", async () => {
		const visit = await opened();
		visit.show(NEWEST);

		await fireEvent.keyDown(changes(), { key: "ArrowDown" });

		expect(
			await screen.findByText(
				"Name the module for what it does. src/retry.ts. Version 2 of 3.",
			),
		).toBeInTheDocument();
	});

	it("marks where the file's history begins once every change is read", async () => {
		await opened();

		expect(screen.getByText("Beginning of file history")).toBeInTheDocument();
	});

	it("leaves the beginning unmarked while older changes remain", async () => {
		histories.pageSize = 2;
		await opened();

		expect(screen.queryByText("Beginning of file history")).toBeNull();
	});

	it("names where a renamed file came from", async () => {
		await opened();

		const rename = within(changes()).getAllByRole("option")[1];

		expect(rename).toHaveTextContent("Renamed from src/backoff.ts");
	});

	it("names the path the file had before its rename only on the rename", async () => {
		await opened();

		const oldest = within(changes()).getAllByRole("option")[2];

		expect(oldest).not.toHaveTextContent("src/backoff.ts");
		expect(oldest).toHaveAttribute(
			"title",
			expect.stringMatching(/\nsrc\/backoff\.ts$/),
		);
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

	describe("left and right arrows", () => {
		beforeEach(() => {
			histories.seedFiles(TIP, [
				aChangedFile("src/retry.test.ts"),
				aChangedFile("src/retry.ts"),
				aChangedFile("src/timer.ts"),
			]);
		});

		it("step to the next file the chosen version's commit changed", async () => {
			const visit = await opened();
			await visit.show(NEWEST);

			await fireEvent.keyDown(changes(), { key: "ArrowRight" });

			expect(visit.version?.path).toBe("src/timer.ts");
		});

		it("step to the previous one", async () => {
			const visit = await opened();
			await visit.show(NEWEST);

			await fireEvent.keyDown(changes(), { key: "ArrowLeft" });

			expect(visit.version?.path).toBe("src/retry.test.ts");
		});

		it("keep the version chosen in the list", async () => {
			const visit = await opened();
			await visit.show(NEWEST);

			await fireEvent.keyDown(changes(), { key: "ArrowRight" });

			expect(within(changes()).getAllByRole("option")[0]).toHaveAttribute(
				"aria-selected",
				"true",
			);
		});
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

	describe("show in graph", () => {
		it("shows the chosen version's commit on Enter", async () => {
			const visit = await opened();
			visit.show(RENAME);

			await fireEvent.keyDown(changes(), { key: "Enter" });

			expect(onshowcommit).toHaveBeenCalledWith(RENAME.commit);
		});

		it("shows nothing on Enter before a version is chosen", async () => {
			await opened();

			await fireEvent.keyDown(changes(), { key: "Enter" });

			expect(onshowcommit).not.toHaveBeenCalled();
		});

		it("shows a version's commit on a double-click", async () => {
			await opened();

			await fireEvent.dblClick(within(changes()).getAllByRole("option")[2]);

			expect(onshowcommit).toHaveBeenCalledWith(OLDEST.commit);
		});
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

	describe("a history followed from another file", () => {
		const RETRY_TEST = { commit: TIP, path: "src/retry.test.ts" };

		beforeEach(() => {
			histories.seed(RETRY_TEST, [aFileChange(TIP, { path: RETRY_TEST.path })]);
			histories.seedFiles(TIP, [
				aChangedFile(RETRY.path),
				aChangedFile(RETRY_TEST.path),
			]);
		});

		async function followed(): Promise<FileHistoryVisit> {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			await visit.show(NEWEST);
			await visit.showFile(RETRY_TEST.path);
			await visit.follow();
			render(FileHistoryPanel, { visit, onshowcommit });
			return visit;
		}

		it("leads back to the file it was followed from", async () => {
			const visit = await followed();

			await fireEvent.click(
				screen.getByRole("button", { name: "Back to retry.ts c0ffee0" }),
			);

			expect(visit.file).toEqual(RETRY);
			expect(visit.version).toEqual({ ...RETRY, line: null });
		});

		it("offers no way back from a history opened on its own", async () => {
			await opened();

			expect(
				screen.queryByRole("button", { name: /^Back to/ }),
			).not.toBeInTheDocument();
		});
	});

	describe("when the history cannot be read", () => {
		it("says why, and reads it again on request", async () => {
			histories.failOn(RETRY, "git exited with status 128");
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			render(FileHistoryPanel, { visit, onshowcommit });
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
