import { fireEvent, screen, waitFor, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { getByTooltip } from "../../__tests__/helpers/by-tooltip.js";
import { makeFile } from "../../__tests__/helpers/factories.js";
import {
	aFileChange,
	FakeFileHistories,
} from "../../__tests__/helpers/history/fake-file-histories.js";
import {
	followTheTest,
	markedVersions,
	NEWEST,
	openHistory,
	openHistoryFrom,
	showHistory,
	versionList,
} from "../../__tests__/helpers/history/history-panel.js";
import { pressTo } from "../../__tests__/helpers/history/press-to.js";
import {
	RETRY,
	RETRY_TEST,
	TIP,
	visitFrom,
} from "../../__tests__/helpers/history/retry-histories.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { recordReveals } from "../../__tests__/helpers/reveal-recorder.js";
import { displayPath, pathKey } from "../../lib/files/file-status.js";
import FileHistoryPanel from "./FileHistoryPanel.svelte";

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

describe(FileHistoryPanel, () => {
	let host: RepositoryReadHost;
	const histories = new FakeFileHistories();
	let revealed: readonly Element[] = [];

	beforeEach(() => {
		host = RepositoryReadHost.untilTestEnds();
		histories.reset();
		histories.seed(RETRY, [NEWEST, RENAME, OLDEST]);
		revealed = recordReveals();
	});

	it("lists each change with its subject and author", async () => {
		await openHistory(histories);

		const newest = within(versionList()).getAllByRole("option")[0];

		expect(newest).toHaveTextContent("Retry with jitter");
		expect(newest).toHaveTextContent("Ana Lima");
	});

	it("copies a change's full SHA without choosing its version", async () => {
		const visit = await openHistory(histories);

		await fireEvent.click(
			screen.getByRole("button", { name: "Copy SHA 5eed000" }),
		);

		expect(host.clipboard.text).toBe(RENAME.commit);
		expect(visit.version).toBeNull();
	});

	it("names the commit the history starts from as plain text", async () => {
		await openHistory(histories);

		const pane = screen.getByRole("region", { name: "File history" });
		expect(pane).toHaveTextContent("From c0ffee0");
		expect(
			screen.queryByRole("button", { name: /where the history starts/ }),
		).not.toBeInTheDocument();
	});

	it.each(["Back", "Forward"])(
		"offers no %s between the versions read",
		async (name) => {
			const visit = await openHistory(histories);
			await visit.show(NEWEST);

			await visit.show(RENAME);

			expect(screen.queryByRole("button", { name })).not.toBeInTheDocument();
		},
	);

	it("announces the version the reader steps to", async () => {
		const visit = await openHistory(histories);
		void visit.show(NEWEST);

		await fireEvent.keyDown(versionList(), { key: "ArrowDown" });

		expect(
			await screen.findByText(
				"Name the module for what it does. src/retry.ts. Version 2 of 3.",
			),
		).toBeInTheDocument();
	});

	it("marks where the file's history begins once every change is read", async () => {
		await openHistory(histories);

		expect(screen.getByText("Beginning of file history")).toBeInTheDocument();
	});

	it("leaves the beginning unmarked while older changes remain", async () => {
		histories.pageSize = 2;
		await openHistory(histories);

		expect(screen.queryByText("Beginning of file history")).toBeNull();
	});

	it("names where a renamed file came from", async () => {
		await openHistory(histories);

		const rename = within(versionList()).getAllByRole("option")[1];

		expect(rename).toHaveTextContent("Renamed from src/backoff.ts");
	});

	it("names the path the file had before its rename only on the rename", async () => {
		await openHistory(histories);

		const oldest = within(versionList()).getAllByRole("option")[2];

		expect(oldest).not.toHaveTextContent("src/backoff.ts");
		expect(oldest).toHaveAttribute(
			"data-tooltip",
			expect.stringMatching(/\nsrc\/backoff\.ts$/),
		);
	});

	it("shows the version of the change the reader presses", async () => {
		const visit = await openHistory(histories);
		const rename = within(versionList()).getAllByRole("option")[1];

		await fireEvent.click(rename);

		expect(visit.version?.commit).toBe(RENAME.commit);
		expect(rename).toHaveAttribute("aria-selected", "true");
	});

	it("steps to the older change with the down arrow", async () => {
		const visit = await openHistory(histories);
		void visit.show(NEWEST);

		await fireEvent.keyDown(versionList(), { key: "ArrowDown" });

		expect(visit.version?.commit).toBe(RENAME.commit);
	});

	describe("keeping the chosen version in view", () => {
		it("brings the version stepped to into view", async () => {
			const visit = await openHistory(histories);
			await visit.show(NEWEST);

			await fireEvent.keyDown(versionList(), { key: "ArrowDown" });

			await waitFor(() =>
				expect(revealed.at(-1)).toBe(
					within(versionList()).getAllByRole("option")[1],
				),
			);
		});

		it("brings a version chosen elsewhere into view", async () => {
			const visit = await openHistory(histories);

			await visit.show(OLDEST);

			await waitFor(() =>
				expect(revealed.at(-1)).toBe(
					within(versionList()).getAllByRole("option")[2],
				),
			);
		});

		it("leaves the list where the reader scrolled it as older changes are read", async () => {
			histories.pageSize = 2;
			await openHistory(histories);
			const chosen = within(versionList()).getByRole("option", {
				selected: true,
			});

			await fireEvent.click(
				screen.getByRole("button", { name: "Show Older Changes" }),
			);

			await within(versionList()).findByText("Back off before retrying");
			expect(revealed).toEqual([chosen]);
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
			const visit = await openHistory(histories);
			await visit.show(NEWEST);

			await fireEvent.keyDown(versionList(), { key: "ArrowRight" });

			expect(visit.version?.path).toBe("src/timer.ts");
		});

		it("step to the previous one", async () => {
			const visit = await openHistory(histories);
			await visit.show(NEWEST);

			await fireEvent.keyDown(versionList(), { key: "ArrowLeft" });

			expect(visit.version?.path).toBe("src/retry.test.ts");
		});

		it("keep the version chosen in the list", async () => {
			const visit = await openHistory(histories);
			await visit.show(NEWEST);

			await fireEvent.keyDown(versionList(), { key: "ArrowRight" });

			expect(within(versionList()).getAllByRole("option")[0]).toHaveAttribute(
				"aria-selected",
				"true",
			);
		});
	});

	it("reads older changes on request", async () => {
		histories.pageSize = 2;
		await openHistory(histories);

		await fireEvent.click(
			screen.getByRole("button", { name: "Show Older Changes" }),
		);

		expect(
			await within(versionList()).findByText("Back off before retrying"),
		).toBeInTheDocument();
	});

	describe("show in graph", () => {
		it("shows the chosen version's commit on Enter", async () => {
			const visit = visitFrom(histories, "diff");
			await visit.press(pressTo(histories, RETRY));
			const inGraph = showHistory(visit);
			await visit.show(RENAME);

			await fireEvent.keyDown(versionList(), { key: "Enter" });

			expect(inGraph).toEqual([RENAME.commit]);
		});

		it("shows nothing on Enter before a version is chosen", async () => {
			const visit = visitFrom(histories, null);
			await visit.press(pressTo(histories, RETRY));
			const inGraph = showHistory(visit);

			await fireEvent.keyDown(versionList(), { key: "Enter" });

			expect(inGraph).toEqual([]);
		});

		it("shows a version's commit on a double-click", async () => {
			const visit = visitFrom(histories, "diff");
			await visit.press(pressTo(histories, RETRY));
			const inGraph = showHistory(visit);

			await fireEvent.dblClick(within(versionList()).getAllByRole("option")[2]);

			expect(inGraph).toEqual([OLDEST.commit]);
		});
	});

	describe("Escape", () => {
		it("returns to the diff from the version the reader reads", async () => {
			const visit = await openHistory(histories);
			void visit.show(RENAME);

			await fireEvent.keyDown(versionList(), { key: "Escape" });

			expect(visit.version).toBeNull();
		});

		it("closes the history while the reader reads the diff", async () => {
			const visit = await openHistory(histories);

			await fireEvent.keyDown(versionList(), { key: "Escape" });

			expect(visit.file).toBeNull();
		});
	});

	it("names the file with its whole path on hover, offering no other file", async () => {
		await openHistory(histories);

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

		it("marks the commit the diff shows", async () => {
			await openHistoryFrom(histories, COMMITTED);

			expect(markedVersions()).toEqual([
				expect.stringContaining(RENAME.summary),
			]);
		});

		it("marks the uncommitted changes the diff shows, above the commits", async () => {
			await openHistoryFrom(histories, LOCAL, "Uncommitted changes");

			expect(markedVersions()).toEqual(["Uncommitted changes"]);
			expect(within(versionList()).getAllByRole("option")).toHaveLength(4);
		});

		it("leads from a version back to the uncommitted changes, with the history kept", async () => {
			const visit = await openHistoryFrom(
				histories,
				LOCAL,
				"Uncommitted changes",
			);
			await visit.show(NEWEST);

			await fireEvent.click(
				screen.getByRole("option", { name: "Uncommitted changes" }),
			);

			expect(visit.version).toBeNull();
			expect(markedVersions()).toEqual(["Uncommitted changes"]);
		});
	});

	describe("a history followed from another file", () => {
		beforeEach(() => {
			histories.seed(RETRY_TEST, [aFileChange(TIP, { path: RETRY_TEST.path })]);
			histories.seedStarts(
				{ side: { type: "commit", oid: TIP }, path: RETRY_TEST.path },
				[{ ...RETRY_TEST, change: TIP }],
			);
			histories.seedFiles(TIP, [
				makeFile(displayPath(RETRY.path)),
				makeFile(displayPath(RETRY_TEST.path)),
			]);
		});

		it("offers no way back to the file it was followed from", async () => {
			const visit = await followTheTest(histories);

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
				await within(versionList()).findByText("Retry with jitter"),
			).toBeInTheDocument();
		});
	});
});
