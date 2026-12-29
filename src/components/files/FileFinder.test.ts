import { fireEvent, screen, within } from "@testing-library/svelte";
import { tick } from "svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { reportWidthOf } from "../../__tests__/helpers/fake-resize-observer.js";
import { scrollTo } from "../../__tests__/helpers/files/scrolling-pane.js";
import {
	finderField,
	finderList,
	findFile,
	pressInFinder,
	resultLabels,
	selectedResult,
	showFileFinder,
} from "../../__tests__/helpers/files/shown-file-finder.js";
import { setLayout, stubLayout } from "../../__tests__/helpers/layout-stub.js";
import { type FileKey, pathKey } from "../../lib/files/file-status.js";
import FileFinder from "./FileFinder.svelte";

const ROW = 30;
const VIEWPORT = 120;
const CAFE_IN_LATIN_1 = [99, 97, 102, 233];
const manyFiles = Array.from({ length: 2000 }, (_, index) => ({
	path: `src/file-${String(index).padStart(4, "0")}.ts`,
	changed: false,
}));

describe(FileFinder, () => {
	beforeEach(() => {
		stubLayout({
			height: VIEWPORT,
			measure: (element) =>
				element.matches('[data-testid="row-probe"]')
					? { height: ROW }
					: undefined,
		});
	});

	it("opens as a modal named for assistive tech", () => {
		showFileFinder();

		expect(
			screen.getByRole("dialog", { name: "Comment on a File" }),
		).toHaveAttribute("open");
	});

	it("names itself for the history it opens", () => {
		showFileFinder({ purpose: "history" });

		expect(
			screen.getByRole("dialog", { name: "File History" }),
		).toContainElement(
			screen.getByRole("combobox", {
				name: "Find a tracked file to see its history",
			}),
		);
	});

	it("keeps its field as the only tab stop", () => {
		showFileFinder();

		expect(finderField()).toHaveProperty("tabIndex", 0);
		expect(finderList()).toHaveProperty("tabIndex", -1);
		expect(
			screen.getAllByRole("option").map((result) => result.tabIndex),
		).toEqual([-1, -1, -1]);
	});

	describe("closing", () => {
		it("closes when the dialog is cancelled", async () => {
			const asked = showFileFinder();

			await fireEvent(screen.getByRole("dialog"), new Event("cancel"));

			expect(asked).toEqual(["close"]);
		});

		it("closes on Escape", async () => {
			const asked = showFileFinder();

			await pressInFinder("Escape");

			expect(asked).toEqual(["close"]);
		});
	});

	describe("a result", () => {
		it("names its file before its directory, the changed ones first", () => {
			showFileFinder();

			expect(resultLabels()).toEqual([
				"beta.ts src",
				"alpha.ts src",
				"gamma.ts src",
			]);
		});

		it("is named by its whole path with Full Path chosen", () => {
			showFileFinder({}, "full-path");

			expect(resultLabels()).toEqual([
				"src/beta.ts",
				"src/alpha.ts",
				"src/gamma.ts",
			]);
		});

		it("says when its file changed, so it is not told apart by order alone", () => {
			showFileFinder();

			expect(screen.getByLabelText("src/beta.ts, changed")).toBeInTheDocument();
		});

		it("counts its file's comments in an image named for assistive tech", () => {
			showFileFinder({
				commentTallies: new Map([[pathKey("src/alpha.ts"), { open: 2 }]]),
			});

			expect(
				screen.getByRole("img", { name: "2 open review comments" }),
			).toBeInTheDocument();
		});

		it("names the state its file's comments share", () => {
			showFileFinder({
				commentTallies: new Map([[pathKey("src/alpha.ts"), { open: 2 }]]),
			});

			expect(
				screen.getByRole("option", { name: "src/alpha.ts, 2 open comments" }),
			).toBeInTheDocument();
		});

		it("counts comments that stand differently apart", () => {
			showFileFinder({
				commentTallies: new Map([
					[pathKey("src/alpha.ts"), { open: 2, addressed: 1 }],
				]),
			});

			const result = screen.getByRole("option", {
				name: "src/alpha.ts, 3 comments, 2 open and 1 addressed",
			});
			const badge = within(result).getByRole("img", {
				name: "3 review comments, 2 open and 1 addressed",
			});
			expect(within(badge).getByText("2")).toBeInTheDocument();
			expect(within(badge).getByText("1")).toBeInTheDocument();
		});

		it("shows no count for a file with no comment", () => {
			showFileFinder({
				commentTallies: new Map([[pathKey("src/alpha.ts"), { open: 2 }]]),
			});

			const beta = screen.getByRole("option", { name: "src/beta.ts, changed" });
			expect(within(beta).queryByRole("img")).toBeNull();
		});
	});

	describe("searching", () => {
		it("narrows the list and marks the letters written", async () => {
			showFileFinder();

			await findFile("lph");

			const [alpha, ...others] = screen.getAllByRole("option");
			expect(others).toEqual([]);
			expect(alpha).toHaveAccessibleName("src/alpha.ts");
			expect(alpha.querySelector("mark")).toHaveTextContent(/^lph$/);
		});

		it("returns the selection to the top", async () => {
			const asked = showFileFinder();
			await pressInFinder("ArrowDown");

			await findFile("gamma");
			await pressInFinder("Enter");

			expect(asked).toEqual(["open src/gamma.ts"]);
		});

		it("opens nothing on Enter when no file matches", async () => {
			const asked = showFileFinder();
			await findFile("zzz");

			await pressInFinder("Enter");

			expect(asked).toEqual([]);
		});
	});

	describe("choosing", () => {
		it.each([
			["the first result as it opens", [], "src/beta.ts, changed"],
			["the next on ArrowDown", ["ArrowDown"], "src/alpha.ts"],
			[
				"the one before on ArrowUp",
				["ArrowDown", "ArrowUp"],
				"src/beta.ts, changed",
			],
			[
				"the last, and no further",
				["ArrowDown", "ArrowDown", "ArrowDown"],
				"src/gamma.ts",
			],
		])("selects %s", async (_, keys, name) => {
			showFileFinder();

			await pressInFinder(...keys);

			expect(selectedResult()).toHaveAccessibleName(name);
		});

		it("opens the selected file on Enter", async () => {
			const asked = showFileFinder();

			await pressInFinder("Enter");

			expect(asked).toEqual(["open src/beta.ts"]);
		});

		it("opens a clicked file", async () => {
			const asked = showFileFinder();

			await fireEvent.click(
				screen.getByRole("option", { name: "src/gamma.ts" }),
			);

			expect(asked).toEqual(["open src/gamma.ts"]);
		});

		it("tells two files whose names read the same apart", async () => {
			const twin = { path: "caf\\351", changed: false };
			const chosen: FileKey[] = [];
			showFileFinder({
				files: [twin, { ...twin, path_bytes: CAFE_IN_LATIN_1 }],
				onselect: (key) => chosen.push(key),
			});

			await pressInFinder("ArrowDown", "Enter");

			expect(chosen).toEqual([pathKey("caf\\351", CAFE_IN_LATIN_1)]);
		});
	});

	describe("over a long list", () => {
		it("builds only a viewport of results either side", () => {
			showFileFinder({ files: manyFiles });

			expect(resultLabels().length).toBeLessThanOrEqual((2 * VIEWPORT) / ROW);
		});

		it("opens the last result once scrolled to", async () => {
			const asked = showFileFinder({ files: manyFiles });
			await scrollTo(finderList(), manyFiles.length * ROW - VIEWPORT);

			await fireEvent.click(
				screen.getByRole("option", { name: "src/file-1999.ts" }),
			);

			expect(asked).toEqual(["open src/file-1999.ts"]);
		});

		it("builds more results when it grows", async () => {
			const width = reportWidthOf(
				(target) => target.getAttribute("role") === "listbox",
				300,
			);
			showFileFinder({ files: manyFiles });
			const built = resultLabels().length;

			setLayout(finderList(), { height: 2 * VIEWPORT });
			width.resize(300);
			await tick();

			expect(resultLabels().length).toBeGreaterThan(built);
		});

		it.each([
			[["Enter"], "src/file-0013.ts"],
			[["ArrowDown", "Enter"], "src/file-0014.ts"],
		])(
			"opens from the results in sight after a scroll, on %j",
			async (keys, path) => {
				const asked = showFileFinder({ files: manyFiles });
				const list = finderList();
				await scrollTo(list, 12.5 * ROW);

				await pressInFinder(...keys);

				expect(asked).toEqual([`open ${path}`]);
				expect(list.scrollTop).toBe(12.5 * ROW);
			},
		);

		describe("paged down to its end", () => {
			const nine = manyFiles.slice(0, 9);

			beforeEach(async () => {
				showFileFinder({ files: nine });
				await pressInFinder("PageDown", "PageDown");
			});

			it("shows the last result whole", () => {
				expect(selectedResult()).toHaveAccessibleName(nine[8].path);
				expect(finderList().scrollTop).toBe(nine.length * ROW - VIEWPORT);
			});

			it("tells assistive tech where the selection is, and keeps the focus in the field", () => {
				expect(selectedResult()).toHaveAttribute("aria-posinset", "9");
				expect(selectedResult()).toHaveAttribute("aria-setsize", "9");
				expect(finderField()).toHaveAttribute(
					"aria-activedescendant",
					selectedResult().id,
				);
				expect(finderField()).toHaveFocus();
			});
		});
	});
});
