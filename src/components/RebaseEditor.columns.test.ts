import { fireEvent, screen, waitFor, within } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { drawPageIn } from "../__tests__/helpers/page-fonts.js";
import { LOGIN, OpenRebaseEditor } from "../__tests__/helpers/rebase-editor.js";
import { repliesShown } from "../__tests__/helpers/replies-shown.js";
import { RepositoryReadHost } from "../__tests__/helpers/repository-read-host.js";
import { toastsShown } from "../__tests__/helpers/shown-toasts.js";
import { INSTALLED_FAMILY } from "../__tests__/helpers/text-canvas.js";
import { exactLabel } from "../lib/relative-time.js";
import { _resetToasts } from "../lib/toast.svelte.js";
import { SHOW_DELAY_MS } from "../lib/tooltip.js";

const WIDTHS = "rebase_column_widths";
const VISIBILITY = "rebase_column_visibility";
const DISK_FULL = { code: "io_error", message: "disk full" } as const;
const NOT_LOADED = {
	message: "Could not load the rebase editor's columns",
	kind: "error",
};
const NOT_SAVED = {
	message: "Could not save the rebase editor's columns",
	kind: "error",
};

let host: RepositoryReadHost;

beforeEach(() => {
	_resetToasts();
	host = RepositoryReadHost.untilTestEnds();
});

async function open(): Promise<OpenRebaseEditor> {
	const editor = new OpenRebaseEditor(host);
	await repliesShown();

	return editor;
}

function edge(column: string): HTMLElement {
	return screen.getByRole("slider", { name: `Resize ${column} column` });
}

async function press(column: string, key: string, times = 1): Promise<void> {
	for (let count = 0; count < times; count++) {
		await fireEvent.keyDown(edge(column), { key });
	}
}

async function drag(column: string, from: number, to: number): Promise<void> {
	await fireEvent.mouseDown(edge(column), { clientX: from });
	await fireEvent.mouseMove(window, { clientX: to });
	await fireEvent.mouseUp(window);
}

function saved(key: string): readonly unknown[] {
	return host
		.sent("prefs_set")
		.filter((sent) => sent.key === key)
		.map(({ value }) => value);
}

describe("RebaseEditor columns", () => {
	it("head the plan with what each one holds", async () => {
		await open();

		expect(screen.getByText("Action")).toBeInTheDocument();
		expect(screen.getByText("Message")).toBeInTheDocument();
		expect(screen.getByText("SHA")).toBeInTheDocument();
		expect(screen.getByText("Author")).toBeInTheDocument();
		expect(screen.getByText("Date")).toBeInTheDocument();
	});

	describe("resized with a key", () => {
		it.each([
			{ key: "ArrowLeft", width: "128" },
			{ key: "ArrowRight", width: "112" },
		])("move their edge a step the way $key points", async ({ key, width }) => {
			await open();

			await press("Author", key);

			expect(edge("Author")).toHaveAttribute("aria-valuenow", width);
		});

		it("stop at the widest a drag makes them", async () => {
			await open();

			await press("SHA", "ArrowLeft", 6);

			expect(edge("SHA")).toHaveAttribute("aria-valuenow", "120");
			expect(edge("SHA")).toHaveAttribute("aria-valuemax", "120");
		});

		it("stop at the narrowest a drag makes them", async () => {
			await open();

			await press("Date", "ArrowRight", 13);

			expect(edge("Date")).toHaveAttribute("aria-valuenow", "40");
			expect(edge("Date")).toHaveAttribute("aria-valuemin", "40");
		});

		it("keep the width for next time", async () => {
			await open();

			await press("Author", "ArrowRight");

			expect(host.preferences.get(WIDTHS)).toEqual({
				sha: 80,
				author: 112,
				date: 100,
			});
		});

		it("save nothing for a key that finds them at their limit", async () => {
			await open();
			await press("SHA", "ArrowLeft", 5);
			const before = saved(WIDTHS).length;

			await press("SHA", "ArrowLeft");

			expect(saved(WIDTHS)).toHaveLength(before);
		});

		it("keep the width when it cannot be saved, and say so", async () => {
			host.refuses("prefs_set", DISK_FULL);
			await open();

			await press("Author", "ArrowRight");

			await waitFor(() => expect(toastsShown()).toEqual([NOT_SAVED]));
			expect(edge("Author")).toHaveAttribute("aria-valuenow", "112");
		});
	});

	it("widen their narrowest width with the interface font", async () => {
		await open();

		await drawPageIn({ interface: INSTALLED_FAMILY });

		// "Date" is 24px, and twice that in the installed font, beside 16px of
		// padding.
		expect(edge("Date")).toHaveAttribute("aria-valuemin", "64");
	});

	describe("resized with a drag", () => {
		it("follow the pointer", async () => {
			await open();

			await drag("Author", 500, 480);

			expect(edge("Author")).toHaveAttribute("aria-valuenow", "140");
		});

		it.each([
			{ limit: "widest", to: 0, width: "400" },
			{ limit: "narrowest", to: 1000, width: "52" },
		])("stop at the $limit", async ({ to, width }) => {
			await open();

			await drag("Author", 500, to);

			expect(edge("Author")).toHaveAttribute("aria-valuenow", width);
		});

		it("save the width only once it is released", async () => {
			await open();

			await fireEvent.mouseDown(edge("Author"), { clientX: 500 });
			await fireEvent.mouseMove(window, { clientX: 480 });
			const whileHeld = saved(WIDTHS);
			await fireEvent.mouseUp(window);

			expect(whileHeld).toEqual([]);
			expect(saved(WIDTHS)).toEqual([{ sha: 80, author: 140, date: 100 }]);
		});

		it("keep the width when it cannot be saved, and say so", async () => {
			host.refuses("prefs_set", DISK_FULL);
			await open();

			await drag("Author", 500, 480);

			await waitFor(() => expect(toastsShown()).toEqual([NOT_SAVED]));
			expect(edge("Author")).toHaveAttribute("aria-valuenow", "140");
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

			await open();

			expect(
				screen.getAllByRole("slider").map((h) => h.getAttribute("aria-label")),
			).toEqual(shown.map((column) => `Resize ${column} column`));
		},
	);

	it("stay hidden once hidden, even when that cannot be saved", async () => {
		host.refuses("prefs_set", DISK_FULL);
		const editor = await open();

		await editor.chooseColumn("SHA");

		await waitFor(() => expect(toastsShown()).toEqual([NOT_SAVED]));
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
			await open();

			await press("Author", "ArrowRight");
			reading.release({ sha: 100, author: 200, date: 150 });

			await waitFor(() =>
				expect(saved(WIDTHS)).toEqual([{ sha: 100, author: 112, date: 150 }]),
			);
			expect(edge("SHA")).toHaveAttribute("aria-valuenow", "100");
			expect(edge("Author")).toHaveAttribute("aria-valuenow", "112");
			expect(edge("Date")).toHaveAttribute("aria-valuenow", "150");
		});

		it("keep a column hidden and take the others as saved", async () => {
			const reading = host.holdNextReply(
				"prefs_get",
				({ key }) => key === VISIBILITY,
			);
			const editor = await open();

			await editor.chooseColumn("SHA");
			reading.release({ sha: true, author: true, date: false });

			await waitFor(() =>
				expect(saved(VISIBILITY)).toEqual([
					{ sha: false, author: true, date: false },
				]),
			);
			expect(
				screen.getAllByRole("slider").map((h) => h.getAttribute("aria-label")),
			).toEqual(["Resize Author column"]);
		});
	});

	describe("when the saved ones cannot be read", () => {
		function cannotRead(unreadable: string): void {
			host.answers("prefs_get", ({ key }) => {
				if (key === unreadable) throw DISK_FULL;
				return null;
			});
		}

		it.each([WIDTHS, VISIBILITY])(
			"open on the defaults and say %s could not be loaded",
			async (unreadable) => {
				cannotRead(unreadable);

				await open();

				expect(toastsShown()).toEqual([NOT_LOADED]);
				expect(edge("Author")).toHaveAttribute("aria-valuenow", "120");
			},
		);

		// Saving would replace widths nobody has read with the defaults.
		it("save no width, and say so", async () => {
			cannotRead(WIDTHS);
			await open();

			await press("Author", "ArrowRight");

			await waitFor(() =>
				expect(toastsShown()).toEqual([NOT_LOADED, NOT_SAVED]),
			);
			expect(saved(WIDTHS)).toEqual([]);
		});

		it("save no visibility, and say so", async () => {
			cannotRead(VISIBILITY);
			const editor = await open();

			await editor.chooseColumn("SHA");

			await waitFor(() =>
				expect(toastsShown()).toEqual([NOT_LOADED, NOT_SAVED]),
			);
			expect(saved(VISIBILITY)).toEqual([]);
		});

		it("read them again for a key and save them with its width", async () => {
			host.preferences.set(WIDTHS, { sha: 100, author: 200, date: 150 });
			const reading = host.holdNextReply(
				"prefs_get",
				({ key }) => key === WIDTHS,
			);
			reading.reject(DISK_FULL);
			await open();

			await press("Author", "ArrowRight");

			await waitFor(() =>
				expect(saved(WIDTHS)).toEqual([{ sha: 100, author: 112, date: 150 }]),
			);
		});
	});

	describe("right-clicked", () => {
		it("open the editor's menu in the native one's place", async () => {
			await open();

			const unhandled = await fireEvent.contextMenu(screen.getByText("Author"));

			await waitFor(() => expect(host.contextMenu.offers("SHA")).toBe(true));
			expect(unhandled).toBe(false);
		});

		it("open one menu when another tab's editor is mounted too", async () => {
			await open();
			const second = await open();

			await fireEvent.contextMenu(within(second.container).getByText("Author"));

			await waitFor(() => expect(host.contextMenu.offers("SHA")).toBe(true));
			await repliesShown();
			expect(host.contextMenu.openedCount).toBe(1);
		});
	});

	it.each(["Interactive Rebase", "fix: null check"])(
		"leave a right click on %s to the native menu",
		async (text) => {
			await open();

			const unhandled = await fireEvent.contextMenu(screen.getByText(text));

			expect(unhandled).toBe(true);
		},
	);
});

describe("RebaseEditor date column", () => {
	const now = new Date("2026-07-28T10:29:00Z");
	const nowInSeconds = now.getTime() / 1000;

	function openAgedDays(days: number): void {
		new OpenRebaseEditor(host, {
			commits: [
				{ ...LOGIN, author_timestamp: nowInSeconds - days * 24 * 60 * 60 },
			],
		});
	}

	beforeEach(() => {
		vi.useFakeTimers();
		vi.setSystemTime(now);
	});

	afterEach(() => {
		vi.useRealTimers();
	});

	it.each([
		{ days: 0, shown: "just now" },
		{ days: 400, shown: "1y ago" },
	])("says a commit $days days old was made $shown", ({ days, shown }) => {
		openAgedDays(days);

		expect(screen.getByText(shown)).toBeInTheDocument();
	});

	it("keeps up with the clock while the editor stays open", async () => {
		openAgedDays(0);
		const date = screen.getByText("just now");

		await vi.advanceTimersByTimeAsync(2 * 60 * 60 * 1000 + 1_000);

		expect(date).toHaveTextContent("2h ago");
	});

	it("names the exact date and shows it on hover", () => {
		openAgedDays(0);
		const date = screen.getByText("just now");

		date.dispatchEvent(new MouseEvent("mouseenter"));
		vi.advanceTimersByTime(SHOW_DELAY_MS);

		const exact = exactLabel(nowInSeconds);
		expect(document.querySelector(".tooltip-pop")?.textContent).toBe(exact);
		expect(date).toHaveAttribute("aria-label", exact);
		expect(date).not.toHaveAttribute("title");
	});
});
