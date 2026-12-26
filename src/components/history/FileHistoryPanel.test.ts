import { fireEvent, screen, waitFor, within } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { getByTooltip } from "../../__tests__/helpers/by-tooltip.js";
import { makeFile } from "../../__tests__/helpers/factories.js";
import {
	aFileChange,
	FakeFileHistories,
} from "../../__tests__/helpers/fake-file-histories.js";
import { showHistory } from "../../__tests__/helpers/history-panel.js";
import { pressTo } from "../../__tests__/helpers/press-to.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import {
	RETRY,
	TIP,
	visitFrom,
} from "../../__tests__/helpers/retry-histories.js";
import {
	recordReveals,
	restoreReveals,
} from "../../__tests__/helpers/reveal-recorder.js";
import { pathKey } from "../../lib/files/file-status.js";
import type { ShownFile } from "../../lib/files/shown-file.js";
import type { FileHistoryVisit } from "../../lib/history/file-history-visit.svelte.js";

const NEWEST = aFileChange(TIP, { summary: "Retry with jitter" });
const RENAME = aFileChange("5eed000000000000000000000000000000000000", {
	summary: "Name the module for what it does",
	authorName: "Bo Chen",
	change: {
		kind: "renamed",
		oldPath: pathKey("src/backoff.ts"),
		edited: false,
	},
});
const OLDEST = aFileChange("decade0000000000000000000000000000000000", {
	summary: "Back off before retrying",
	path: pathKey("src/backoff.ts"),
	change: { kind: "added" },
});

describe("FileHistoryPanel", () => {
	let host: RepositoryReadHost;
	const histories = new FakeFileHistories();
	let revealed: readonly Element[] = [];

	beforeEach(() => {
		host = RepositoryReadHost.untilTestEnds();
		histories.reset();
		histories.seed(RETRY, [NEWEST, RENAME, OLDEST]);
		revealed = recordReveals();
	});

	afterEach(() => {
		restoreReveals();
	});

	async function opened(): Promise<FileHistoryVisit> {
		const visit = visitFrom(histories, "diff");
		await visit.press(pressTo(histories, RETRY));
		showHistory(visit);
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

		expect(host.clipboard.text).toBe(RENAME.commit);
		expect(visit.version).toBeNull();
	});

	it("names the commit the history starts from as plain text", async () => {
		await opened();

		const pane = screen.getByRole("region", { name: "File history" });
		expect(pane).toHaveTextContent("From c0ffee0");
		expect(
			screen.queryByRole("button", { name: /where the history starts/ }),
		).not.toBeInTheDocument();
	});

	it.each(["Back", "Forward"])(
		"offers no %s between the versions read",
		async (name) => {
			const visit = await opened();
			await visit.show(NEWEST);

			await visit.show(RENAME);

			expect(screen.queryByRole("button", { name })).not.toBeInTheDocument();
		},
	);

	it("announces the version the reader steps to", async () => {
		const visit = await opened();
		void visit.show(NEWEST);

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
			"data-tooltip",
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
		void visit.show(NEWEST);

		await fireEvent.keyDown(changes(), { key: "ArrowDown" });

		expect(visit.version?.commit).toBe(RENAME.commit);
	});

	describe("keeping the chosen version in view", () => {
		it("brings the version stepped to into view", async () => {
			const visit = await opened();
			await visit.show(NEWEST);

			await fireEvent.keyDown(changes(), { key: "ArrowDown" });

			await waitFor(() =>
				expect(revealed.at(-1)).toBe(
					within(changes()).getAllByRole("option")[1],
				),
			);
		});

		it("brings a version chosen elsewhere into view", async () => {
			const visit = await opened();

			await visit.show(OLDEST);

			await waitFor(() =>
				expect(revealed.at(-1)).toBe(
					within(changes()).getAllByRole("option")[2],
				),
			);
		});
	});

	describe("left and right arrows", () => {
		beforeEach(() => {
			histories.seedFiles(TIP, [
				makeFile("src/retry.test.ts"),
				makeFile("src/retry.ts"),
				makeFile("src/timer.ts"),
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
			const visit = visitFrom(histories, "diff");
			await visit.press(pressTo(histories, RETRY));
			const inGraph = showHistory(visit);
			await visit.show(RENAME);

			await fireEvent.keyDown(changes(), { key: "Enter" });

			expect(inGraph).toEqual([RENAME.commit]);
		});

		it("shows nothing on Enter before a version is chosen", async () => {
			const visit = visitFrom(histories, null);
			await visit.press(pressTo(histories, RETRY));
			const inGraph = showHistory(visit);

			await fireEvent.keyDown(changes(), { key: "Enter" });

			expect(inGraph).toEqual([]);
		});

		it("shows a version's commit on a double-click", async () => {
			const visit = visitFrom(histories, "diff");
			await visit.press(pressTo(histories, RETRY));
			const inGraph = showHistory(visit);

			await fireEvent.dblClick(within(changes()).getAllByRole("option")[2]);

			expect(inGraph).toEqual([OLDEST.commit]);
		});
	});

	describe("Escape", () => {
		it("returns to the diff from the version the reader reads", async () => {
			const visit = await opened();
			void visit.show(RENAME);

			await fireEvent.keyDown(changes(), { key: "Escape" });

			expect(visit.version).toBeNull();
		});

		it("closes the history while the reader reads the diff", async () => {
			const visit = await opened();

			await fireEvent.keyDown(changes(), { key: "Escape" });

			expect(visit.file).toBeNull();
		});
	});

	it("names the file with its whole path on hover, offering no other file", async () => {
		await opened();

		expect(getByTooltip(document.body, "src/retry.ts")).toHaveTextContent(
			"retry.ts",
		);
		expect(
			screen.queryByRole("button", { name: /^retry\.ts/ }),
		).not.toBeInTheDocument();
	});

	describe("a history opened from a diff", () => {
		const LOCAL = {
			side: { type: "workingTree" },
			path: RETRY.path,
		} as const;
		const COMMITTED = {
			side: { type: "commit", oid: RENAME.commit },
			path: RETRY.path,
		} as const;

		beforeEach(() => {
			histories.seedStarts(LOCAL, [{ ...RETRY, change: null }]);
			histories.seedStarts(COMMITTED, [{ ...RETRY, change: RENAME.commit }]);
		});

		async function openedFrom(shown: ShownFile, uncommittedLabel?: string) {
			const visit = visitFrom(histories, "diff");
			await visit.press({ kind: "file", shown });
			showHistory(visit, uncommittedLabel);
			return visit;
		}

		function marked(): (string | null)[] {
			return within(changes())
				.getAllByRole("option", { selected: true })
				.map((row) => row.textContent?.trim() ?? null);
		}

		it("marks the commit the diff shows", async () => {
			await openedFrom(COMMITTED);

			expect(marked()).toEqual([expect.stringContaining(RENAME.summary)]);
		});

		it("marks the uncommitted changes the diff shows, above the commits", async () => {
			await openedFrom(LOCAL, "Uncommitted changes");

			expect(marked()).toEqual(["Uncommitted changes"]);
			expect(within(changes()).getAllByRole("option")).toHaveLength(4);
		});

		it("leads from a version back to the uncommitted changes, with the history kept", async () => {
			const visit = await openedFrom(LOCAL, "Uncommitted changes");
			await visit.show(NEWEST);

			await fireEvent.click(
				screen.getByRole("option", { name: "Uncommitted changes" }),
			);

			expect(visit.version).toBeNull();
			expect(marked()).toEqual(["Uncommitted changes"]);
		});
	});

	describe("a history followed from another file", () => {
		const RETRY_TEST = { commit: TIP, path: pathKey("src/retry.test.ts") };

		beforeEach(() => {
			histories.seed(RETRY_TEST, [
				aFileChange(TIP, { path: pathKey(RETRY_TEST.path) }),
			]);
			histories.seedStarts(
				{ side: { type: "commit", oid: TIP }, path: pathKey(RETRY_TEST.path) },
				[{ ...RETRY_TEST, change: TIP }],
			);
			histories.seedFiles(TIP, [
				makeFile(RETRY.path),
				makeFile(RETRY_TEST.path),
			]);
		});

		async function followed(): Promise<FileHistoryVisit> {
			const visit = visitFrom(histories, "diff");
			await visit.press(pressTo(histories, RETRY));
			await visit.show(NEWEST);
			await visit.showFile(RETRY_TEST.path);
			await visit.follow();
			showHistory(visit);
			return visit;
		}

		it("offers no way back to the file it was followed from", async () => {
			const visit = await followed();

			expect(visit.file).toEqual(RETRY_TEST);
			expect(
				screen.queryByRole("button", { name: /^Back to/ }),
			).not.toBeInTheDocument();
		});
	});

	describe("when the history cannot be read", () => {
		it("says why, and reads it again on request", async () => {
			histories.failOn(RETRY, "git exited with status 128");
			const visit = visitFrom(histories, "diff");
			await visit.press(pressTo(histories, RETRY));
			showHistory(visit);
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
