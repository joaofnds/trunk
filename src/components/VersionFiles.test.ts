import { fireEvent, render, screen, within } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
	aChangedFile,
	aFileChange,
	FakeFileHistories,
} from "../__tests__/helpers/fake-file-histories.js";
import { restoreLayout, stubLayout } from "../__tests__/helpers/layout-stub.js";
import { drawPageIn, isChosen } from "../__tests__/helpers/page-fonts.js";
import { FileHistoryVisit } from "../lib/file-history-visit.svelte.js";
import VersionFiles from "./VersionFiles.svelte";

const TIP = "c0ffee0000000000000000000000000000000000";
const RETRY = { commit: TIP, path: "src/retry.ts" };
const NEWEST = aFileChange(TIP);
const FILES = [
	aChangedFile("docs/retry.md", "Added"),
	aChangedFile("src/retry.ts"),
	aChangedFile("src/retry.test.ts"),
];

describe("VersionFiles", () => {
	const histories = new FakeFileHistories();
	const scrollIntoView = vi.fn();

	beforeEach(() => {
		histories.reset();
		histories.seed(RETRY, [NEWEST]);
		histories.seedFiles(TIP, FILES);
		scrollIntoView.mockClear();
		Element.prototype.scrollIntoView = scrollIntoView;
	});

	afterEach(() => {
		// jsdom has no scrollIntoView of its own to put back.
		Reflect.deleteProperty(Element.prototype, "scrollIntoView");
	});

	async function reading(): Promise<FileHistoryVisit> {
		const visit = new FileHistoryVisit({ histories });
		await visit.open(RETRY);
		await visit.show(NEWEST);
		render(VersionFiles, { visit });
		return visit;
	}

	function files(): HTMLElement {
		return screen.getByRole("group", { name: "Changed files" });
	}

	function file(path: string): HTMLElement {
		return within(files()).getByRole("button", {
			name: new RegExp(`^${path},`),
		});
	}

	it("presses the file shown among the files its commit changed", async () => {
		await reading();

		expect(file("src/retry.ts")).toHaveAttribute("aria-pressed", "true");
		expect(file("src/retry.test.ts")).toHaveAttribute("aria-pressed", "false");
	});

	it("says what the commit did to each file", async () => {
		await reading();

		expect(file("docs/retry.md")).toHaveAccessibleName("docs/retry.md, Added");
	});

	it("counts the files the commit changed", async () => {
		await reading();

		expect(screen.getByText("3 files")).toBeInTheDocument();
	});

	it("shows another file of the commit on a press", async () => {
		const visit = await reading();

		await fireEvent.click(file("src/retry.test.ts"));

		expect(visit.version?.path).toBe("src/retry.test.ts");
	});

	it("steps to the next file", async () => {
		const visit = await reading();

		await fireEvent.click(
			screen.getByRole("button", { name: "Next changed file" }),
		);

		expect(visit.version?.path).toBe("src/retry.test.ts");
	});

	it("steps to the previous file", async () => {
		const visit = await reading();

		await fireEvent.click(
			screen.getByRole("button", { name: "Previous changed file" }),
		);

		expect(visit.version?.path).toBe("docs/retry.md");
	});

	it("offers no step past the last file", async () => {
		const visit = await reading();

		await visit.showFile("src/retry.test.ts");

		expect(
			screen.getByRole("button", { name: "Next changed file" }),
		).toBeDisabled();
	});

	it("brings the file shown into view", async () => {
		const visit = await reading();
		scrollIntoView.mockClear();

		await visit.showFile("src/retry.test.ts");

		expect(scrollIntoView.mock.contexts).toEqual([file("src/retry.test.ts")]);
	});

	it("tells files of one name apart by their directory", async () => {
		histories.seedFiles(TIP, [
			aChangedFile("src/index.ts"),
			aChangedFile("test/index.ts"),
		]);

		await reading();

		expect(file("test/index.ts")).toHaveTextContent("index.ts test");
	});

	describe("when more files lie past an edge", () => {
		function scrolledTo(scrollLeft: number) {
			const strip = files();
			Object.defineProperties(strip, {
				scrollWidth: { configurable: true, value: 300 },
				clientWidth: { configurable: true, value: 100 },
				scrollLeft: { configurable: true, value: scrollLeft },
			});
			return fireEvent.scroll(strip);
		}

		function fades(): { start: boolean; end: boolean } {
			return {
				start: files().classList.contains("fades-start"),
				end: files().classList.contains("fades-end"),
			};
		}

		it("fades the edge the files run past", async () => {
			await reading();

			await scrolledTo(0);

			expect(fades()).toEqual({ start: false, end: true });
		});

		it("fades both edges in the middle of the files", async () => {
			await reading();

			await scrolledTo(100);

			expect(fades()).toEqual({ start: true, end: true });
		});

		it("fades only the start at the end of the files", async () => {
			await reading();

			await scrolledTo(200);

			expect(fades()).toEqual({ start: true, end: false });
		});

		it("fades the edge the files run past once a wider font draws them", async () => {
			await reading();
			Object.defineProperties(files(), {
				scrollWidth: {
					configurable: true,
					get: () => (isChosen("interface") ? 300 : 100),
				},
				clientWidth: { configurable: true, value: 100 },
			});

			await drawPageIn({ interface: "Wide" });

			expect(fades()).toEqual({ start: false, end: true });
		});

		it("leaves the scroll thumb off the file names, which the fades stand for", async () => {
			await reading();

			expect(files()).toHaveAttribute("data-scroll-thumb", "none");
		});
	});

	describe("from the keyboard", () => {
		it("takes one Tab stop, on the file shown", async () => {
			await reading();

			expect(file("src/retry.ts")).toHaveAttribute("tabindex", "0");
			expect(file("docs/retry.md")).toHaveAttribute("tabindex", "-1");
		});

		it("shows the next file with the right arrow", async () => {
			const visit = await reading();

			await fireEvent.keyDown(file("src/retry.ts"), { key: "ArrowRight" });

			expect(visit.version?.path).toBe("src/retry.test.ts");
		});

		it("keeps the focus on the file shown as the arrows step", async () => {
			await reading();
			file("src/retry.ts").focus();

			await fireEvent.keyDown(file("src/retry.ts"), { key: "ArrowLeft" });

			expect(file("docs/retry.md")).toHaveFocus();
		});
	});

	describe("finding a file among them", () => {
		beforeEach(() => {
			stubLayout({
				height: 120,
				measure: (el) =>
					el.matches(".finder-row-probe") ? { height: 30 } : undefined,
			});
		});

		afterEach(() => {
			restoreLayout();
		});

		async function finding(): Promise<FileHistoryVisit> {
			const visit = await reading();
			await fireEvent.click(screen.getByRole("button", { name: "3 files" }));
			return visit;
		}

		function search(): HTMLElement {
			return screen.getByRole("combobox", {
				name: "Find a file this commit changed",
			});
		}

		function listed(): string[] {
			return within(screen.getByRole("listbox", { name: "Matching files" }))
				.getAllByRole("option")
				.map((option) => option.getAttribute("aria-label") ?? "");
		}

		it("lists every file the commit changed, with what it did to each", async () => {
			await finding();

			expect(listed()).toEqual([
				"docs/retry.md, Added",
				"src/retry.ts, Modified",
				"src/retry.test.ts, Modified",
			]);
		});

		it("narrows the list to the files whose path matches", async () => {
			await finding();

			await fireEvent.input(search(), { target: { value: "test" } });

			expect(listed()).toEqual(["src/retry.test.ts, Modified"]);
		});

		it("shows the file chosen with Enter", async () => {
			const visit = await finding();
			await fireEvent.input(search(), { target: { value: "test" } });

			await fireEvent.keyDown(search(), { key: "Enter" });

			expect(visit.version?.path).toBe("src/retry.test.ts");
			expect(screen.queryByRole("combobox")).not.toBeInTheDocument();
		});

		it("shows the file clicked", async () => {
			const visit = await finding();

			await fireEvent.click(
				screen.getByRole("option", { name: "docs/retry.md, Added" }),
			);

			expect(visit.version?.path).toBe("docs/retry.md");
		});

		it("leaves the file shown when it closes with Escape", async () => {
			const visit = await finding();

			await fireEvent.keyDown(search(), { key: "Escape" });

			expect(visit.version?.path).toBe("src/retry.ts");
			expect(screen.queryByRole("combobox")).not.toBeInTheDocument();
		});
	});

	describe("when the commit's files cannot be read", () => {
		it("says why", async () => {
			histories.failFilesOf(TIP, "object not found");

			await reading();

			expect(screen.getByText(/object not found/)).toBeInTheDocument();
		});

		it("reads them again on retry", async () => {
			histories.failFilesOf(TIP, "object not found");
			await reading();
			histories.reset();
			histories.seedFiles(TIP, FILES);

			await fireEvent.click(screen.getByRole("button", { name: "Retry" }));

			expect(file("src/retry.test.ts")).toBeInTheDocument();
		});
	});
});
