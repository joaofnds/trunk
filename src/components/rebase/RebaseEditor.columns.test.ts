import { setImmediate } from "node:timers/promises";
import {
	cleanup,
	fireEvent,
	screen,
	waitFor,
	within,
} from "@testing-library/svelte";
import { tick } from "svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { tooltipOver } from "../../__tests__/helpers/hovered-tooltip.js";
import { drawPageIn } from "../../__tests__/helpers/page-fonts.js";
import {
	cannotRead,
	columnEdge,
	columnSaves,
	columnsShown,
	DISK_FULL,
	dragColumnEdge,
	nowInSeconds,
	openAgedDays,
	openPlan,
	pressColumnEdge,
} from "../../__tests__/helpers/rebase/plan-columns.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { toastsShown } from "../../__tests__/helpers/shown-toasts.js";
import { INSTALLED_FAMILY } from "../../__tests__/helpers/text-canvas.js";
import { exactLabel } from "../../lib/relative-time.js";
import RebaseEditor from "./RebaseEditor.svelte";

const SHARED_WIDTHS = "rebase_column_widths";
const SHARED_VISIBILITY = "rebase_column_visibility";
const WIDTHS = "rebase_column_widths:/repo";
const VISIBILITY = "rebase_column_visibility:/repo";
const NOT_LOADED = {
	message: "Could not load the rebase editor's columns: disk full",
	kind: "error",
};
const NOT_SAVED = {
	message: "Could not save the rebase editor's columns",
	kind: "error",
};
const SAVE_REFUSED = {
	message: "Could not save the rebase editor's columns: disk full",
	kind: "error",
};

let host: RepositoryReadHost;

beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
});

describe(RebaseEditor, () => {
	describe("columns", () => {
		it("head the plan with what each one holds", async () => {
			await openPlan(host);

			expect(screen.getByText("Action")).toBeInTheDocument();
			expect(screen.getByText("Message")).toBeInTheDocument();
			expect(screen.getByText("SHA")).toBeInTheDocument();
			expect(screen.getByText("Author")).toBeInTheDocument();
			expect(screen.getByText("Date")).toBeInTheDocument();
		});

		it("keep a width in the repository it was set in alone", async () => {
			await openPlan(host, { repoPath: "/first" });
			await pressColumnEdge("Author", "ArrowRight");
			await repliesShown();
			cleanup();

			await openPlan(host, { repoPath: "/second" });
			const inSecond = columnEdge("Author").getAttribute("aria-valuenow");
			cleanup();
			await openPlan(host, { repoPath: "/first" });

			expect(inSecond).toBe("120");
			expect(columnEdge("Author")).toHaveAttribute("aria-valuenow", "112");
		});

		it("hide in the repository they were hidden in alone", async () => {
			const first = await openPlan(host, { repoPath: "/first" });
			await first.chooseColumn("SHA");
			await repliesShown();
			cleanup();

			await openPlan(host, { repoPath: "/second" });
			const inSecond = columnsShown();
			cleanup();
			await openPlan(host, { repoPath: "/first" });

			expect(inSecond).toContain("Resize SHA column");
			expect(columnsShown()).not.toContain("Resize SHA column");
		});

		it("start from what every repository once shared", async () => {
			host.preferences.set(SHARED_WIDTHS, { sha: 100, author: 200, date: 150 });
			host.preferences.set(SHARED_VISIBILITY, { sha: false });

			await openPlan(host);

			expect(columnsShown()).toEqual([
				"Resize Author column",
				"Resize Date column",
			]);
			expect(columnEdge("Author")).toHaveAttribute("aria-valuenow", "200");
		});

		describe("resized with a key", () => {
			it.each([
				{ key: "ArrowLeft", width: "128" },
				{ key: "ArrowRight", width: "112" },
			])(
				"move their edge a step the way $key points",
				async ({ key, width }) => {
					await openPlan(host);

					await pressColumnEdge("Author", key);

					expect(columnEdge("Author")).toHaveAttribute("aria-valuenow", width);
				},
			);

			it("stop at the widest a drag makes them", async () => {
				await openPlan(host);

				await pressColumnEdge("SHA", "ArrowLeft", 6);

				expect(columnEdge("SHA")).toHaveAttribute("aria-valuenow", "120");
				expect(columnEdge("SHA")).toHaveAttribute("aria-valuemax", "120");
			});

			it("stop at the narrowest a drag makes them", async () => {
				await openPlan(host);

				await pressColumnEdge("Date", "ArrowRight", 13);

				expect(columnEdge("Date")).toHaveAttribute("aria-valuenow", "40");
				expect(columnEdge("Date")).toHaveAttribute("aria-valuemin", "40");
			});

			it("keep the width for next time", async () => {
				await openPlan(host);

				await pressColumnEdge("Author", "ArrowRight");

				expect(host.preferences.get(WIDTHS)).toEqual({
					sha: 80,
					author: 112,
					date: 100,
				});
			});

			it("save nothing for a key that finds them at their limit", async () => {
				await openPlan(host);
				await pressColumnEdge("SHA", "ArrowLeft", 5);
				await setImmediate();
				const before = columnSaves(host, WIDTHS).length;

				await pressColumnEdge("SHA", "ArrowLeft");
				await setImmediate();

				expect(columnSaves(host, WIDTHS)).toHaveLength(before);
			});

			it("keep the width when it cannot be saved, and say so", async () => {
				host.refuses("prefs_set", DISK_FULL);
				await openPlan(host);

				await pressColumnEdge("Author", "ArrowRight");

				await waitFor(() => expect(toastsShown()).toEqual([SAVE_REFUSED]));
				expect(columnEdge("Author")).toHaveAttribute("aria-valuenow", "112");
			});
		});

		it("widen their narrowest width with the interface font", async () => {
			await openPlan(host);

			await drawPageIn({ interface: INSTALLED_FAMILY });

			// "Date" is 24px, and twice that in the installed font, beside 16px of
			// padding.
			expect(columnEdge("Date")).toHaveAttribute("aria-valuemin", "64");
		});

		describe("resized with a drag", () => {
			it("follow the pointer", async () => {
				await openPlan(host);

				await dragColumnEdge("Author", 500, 480);

				expect(columnEdge("Author")).toHaveAttribute("aria-valuenow", "140");
			});

			it.each([
				{ limit: "widest", to: 0, width: "400" },
				{ limit: "narrowest", to: 1000, width: "52" },
			])("stop at the $limit", async ({ to, width }) => {
				await openPlan(host);

				await dragColumnEdge("Author", 500, to);

				expect(columnEdge("Author")).toHaveAttribute("aria-valuenow", width);
			});

			it("save the width only once it is released", async () => {
				await openPlan(host);

				await fireEvent.mouseDown(columnEdge("Author"), { clientX: 500 });
				await fireEvent.mouseMove(window, { clientX: 480 });
				const whileHeld = columnSaves(host, WIDTHS);
				await fireEvent.mouseUp(window);

				expect(whileHeld).toEqual([]);
				expect(columnSaves(host, WIDTHS)).toEqual([
					{ sha: 80, author: 140, date: 100 },
				]);
			});

			it("keep the width when it cannot be saved, and say so", async () => {
				host.refuses("prefs_set", DISK_FULL);
				await openPlan(host);

				await dragColumnEdge("Author", 500, 480);

				await waitFor(() => expect(toastsShown()).toEqual([SAVE_REFUSED]));
				expect(columnEdge("Author")).toHaveAttribute("aria-valuenow", "140");
			});
		});

		it.each([
			{ hidden: "sha", shown: ["Author", "Date"] },
			{ hidden: "author", shown: ["SHA", "Date"] },
			{ hidden: "date", shown: ["SHA", "Author"] },
		])(
			"each keep an edge of their own with $hidden hidden",
			async ({ hidden, shown }) => {
				host.preferences.set(VISIBILITY, {
					sha: true,
					author: true,
					date: true,
					[hidden]: false,
				});

				await openPlan(host);

				expect(columnsShown()).toEqual(
					shown.map((column) => `Resize ${column} column`),
				);
			},
		);

		it("stay hidden once hidden, even when that cannot be saved", async () => {
			host.refuses("prefs_set", DISK_FULL);
			const editor = await openPlan(host);

			await editor.chooseColumn("SHA");

			await waitFor(() => expect(toastsShown()).toEqual([SAVE_REFUSED]));
			expect(
				screen.queryByRole("slider", { name: "Resize SHA column" }),
			).toBeNull();
		});

		describe("changed before the saved ones arrive", () => {
			it("keep the width a key left and take the others as saved", async () => {
				const reading = host.holdNextReply(
					"prefs_get",
					({ key }) => key === WIDTHS,
				);
				await openPlan(host);

				await pressColumnEdge("Author", "ArrowRight");
				reading.release({ sha: 100, author: 200, date: 150 });

				await waitFor(() =>
					expect(columnSaves(host, WIDTHS)).toEqual([
						{ sha: 100, author: 112, date: 150 },
					]),
				);
				expect(columnEdge("SHA")).toHaveAttribute("aria-valuenow", "100");
				expect(columnEdge("Author")).toHaveAttribute("aria-valuenow", "112");
				expect(columnEdge("Date")).toHaveAttribute("aria-valuenow", "150");
			});

			it("keep a column hidden and take the others as saved", async () => {
				const reading = host.holdNextReply(
					"prefs_get",
					({ key }) => key === VISIBILITY,
				);
				const editor = await openPlan(host);

				await editor.chooseColumn("SHA");
				reading.release({ sha: true, author: true, date: false });

				await waitFor(() =>
					expect(columnSaves(host, VISIBILITY)).toEqual([
						{ sha: false, author: true, date: false },
					]),
				);
				expect(columnsShown()).toEqual(["Resize Author column"]);
			});
		});

		describe("when the saved ones cannot be read", () => {
			it.each([WIDTHS, VISIBILITY])(
				"open on the defaults and say %s could not be loaded",
				async (unreadable) => {
					cannotRead(host, unreadable);

					await openPlan(host);

					expect(toastsShown()).toEqual([NOT_LOADED]);
					expect(columnEdge("Author")).toHaveAttribute("aria-valuenow", "120");
				},
			);

			it("save no width, and say so", async () => {
				cannotRead(host, WIDTHS);
				await openPlan(host);

				await pressColumnEdge("Author", "ArrowRight");

				await waitFor(() =>
					expect(toastsShown()).toEqual([NOT_LOADED, NOT_SAVED]),
				);
				expect(columnSaves(host, WIDTHS)).toEqual([]);
			});

			it("save no visibility, and say so", async () => {
				cannotRead(host, VISIBILITY);
				const editor = await openPlan(host);

				await editor.chooseColumn("SHA");

				await waitFor(() =>
					expect(toastsShown()).toEqual([NOT_LOADED, NOT_SAVED]),
				);
				expect(columnSaves(host, VISIBILITY)).toEqual([]);
			});

			it("read them again for a key and save them with its width", async () => {
				host.preferences.set(WIDTHS, { sha: 100, author: 200, date: 150 });
				const reading = host.holdNextReply(
					"prefs_get",
					({ key }) => key === WIDTHS,
				);
				reading.reject(DISK_FULL);
				await openPlan(host);

				await pressColumnEdge("Author", "ArrowRight");

				await waitFor(() =>
					expect(columnSaves(host, WIDTHS)).toEqual([
						{ sha: 100, author: 112, date: 150 },
					]),
				);
			});
		});

		describe("right-clicked", () => {
			it("open the editor's menu in the native one's place", async () => {
				await openPlan(host);

				const unhandled = await fireEvent.contextMenu(
					screen.getByText("Author"),
				);

				await waitFor(() => expect(host.contextMenu.offers("SHA")).toBe(true));
				expect(unhandled).toBe(false);
			});

			it("open one menu when another tab's editor is mounted too", async () => {
				await openPlan(host);
				const second = await openPlan(host);

				await fireEvent.contextMenu(
					within(second.container).getByText("Author"),
				);

				await waitFor(() => expect(host.contextMenu.offers("SHA")).toBe(true));
				await repliesShown();
				expect(host.contextMenu.openedCount).toBe(1);
			});
		});

		it.each(["Interactive Rebase", "null check"])(
			"leave a right click on %s to the native menu",
			async (text) => {
				await openPlan(host);

				const unhandled = await fireEvent.contextMenu(screen.getByText(text));

				expect(unhandled).toBe(true);
			},
		);
	});

	describe("date column", () => {
		it.each([
			{ days: 0, shown: "just now" },
			{ days: 400, shown: "1y ago" },
		])("says a commit $days days old was made $shown", ({ days, shown }) => {
			openAgedDays(host, days);

			expect(screen.getByText(shown)).toBeInTheDocument();
		});

		it("keeps up with the clock while the editor stays open", async () => {
			const editor = openAgedDays(host, 0);
			const date = screen.getByText("just now");

			editor.clock.advanceBy(2 * 60 * 60 * 1000 + 1_000);
			await tick();

			expect(date).toHaveTextContent("2h ago");
		});

		it("names the exact date and shows it on hover", async () => {
			openAgedDays(host, 0);
			const date = screen.getByText("just now");

			const tooltip = tooltipOver(date);

			const exact = exactLabel(nowInSeconds);
			expect(tooltip).toBe(exact);
			expect(date).toHaveAttribute("aria-label", exact);
		});
	});
});
