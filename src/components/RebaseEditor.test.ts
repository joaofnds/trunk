import { invoke } from "@tauri-apps/api/core";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import {
	fireEvent,
	render,
	screen,
	waitFor,
	within,
} from "@testing-library/svelte";
import { tick } from "svelte";
import {
	afterEach,
	beforeEach,
	describe,
	expect,
	it,
	onTestFinished,
	vi,
} from "vitest";
import type { BackendCall } from "../__tests__/helpers/backend-call.js";
import { nativeMenus } from "../__tests__/helpers/native-menu-fake.js";
import { drawPageIn } from "../__tests__/helpers/page-fonts.js";
import { repliesShown } from "../__tests__/helpers/replies-shown.js";
import { INSTALLED_FAMILY } from "../__tests__/helpers/text-canvas.js";
import type { RebaseTodoItem } from "../lib/command-replies.js";
import type { RebaseStep } from "../lib/rebase-preview.svelte.js";
import { exactLabel } from "../lib/relative-time.js";
import { _resetToasts, toasts } from "../lib/toast.svelte.js";
import { SHOW_DELAY_MS } from "../lib/tooltip.js";
import type { RebaseBase } from "../lib/types.js";
import RebaseEditor from "./RebaseEditor.svelte";

vi.mock(
	"@tauri-apps/api/menu",
	() => import("../__tests__/helpers/native-menu-fake.js"),
);

// All Tauri module mocks — declared locally for proper hoisting
vi.mock("@tauri-apps/api/core", () => ({
	invoke: vi.fn().mockResolvedValue(undefined),
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
	open: vi.fn(),
	ask: vi.fn().mockResolvedValue(false),
}));

vi.mock("@tauri-apps/plugin-clipboard-manager", () => ({
	writeText: vi.fn().mockResolvedValue(undefined),
}));

vi.mock("@tauri-apps/api/path", () => ({
	homeDir: vi.fn().mockResolvedValue("/Users/test"),
}));

vi.mock("@tauri-apps/api/event", () => ({
	listen: vi.fn().mockResolvedValue(() => {}),
}));

vi.mock("@tauri-apps/api/window", () => ({
	getCurrentWindow: vi.fn().mockReturnValue({
		onResized: vi.fn().mockResolvedValue(() => {}),
		onMoved: vi.fn().mockResolvedValue(() => {}),
		isMaximized: vi.fn().mockResolvedValue(false),
		isFullscreen: vi.fn().mockResolvedValue(false),
	}),
}));

// Mock sortablejs — SortableJS manipulates DOM directly, not testable in jsdom
vi.mock("sortablejs", () => {
	const mockInstance = { destroy: vi.fn(), option: vi.fn() };
	const MockSortable = vi.fn().mockImplementation(() => mockInstance);
	// Sortable.create() is a static factory used by RebaseEditor
	(MockSortable as unknown as Record<string, unknown>).create = vi
		.fn()
		.mockReturnValue(mockInstance);
	return { default: MockSortable };
});

const mockInvoke = vi.mocked<BackendCall>(invoke);

const TEST_ITEMS: RebaseTodoItem[] = [
	{
		oid: "aaa111aaa111aaa1aaa111aaa111aaa1aaa111aa",
		short_oid: "aaa111a",
		summary: "feat: add login",
		author_name: "Test Author",
		author_timestamp: 1700000000,
	},
	{
		oid: "bbb222bbb222bbb2bbb222bbb222bbb2bbb222bb",
		short_oid: "bbb222b",
		summary: "fix: null check",
		author_name: "Test Author",
		author_timestamp: 1700000100,
	},
	{
		oid: "ccc333ccc333ccc3ccc333ccc333ccc3ccc333cc",
		short_oid: "ccc333c",
		summary: "docs: readme",
		author_name: "Test Author",
		author_timestamp: 1700000200,
	},
];

describe("RebaseEditor", () => {
	const scrolled: Element[] = [];
	const originalScrollIntoView = Element.prototype.scrollIntoView;

	beforeEach(() => {
		mockInvoke.mockReset();
		mockInvoke.mockResolvedValue(undefined);
		_resetToasts();
		scrolled.length = 0;
		Element.prototype.scrollIntoView = function scrollIntoView() {
			scrolled.push(this);
		};
	});

	afterEach(() => {
		Element.prototype.scrollIntoView = originalScrollIntoView;
	});

	function renderEditor({
		commits = TEST_ITEMS,
		onclose = () => {},
		onstart = (_steps: readonly RebaseStep[]): Promise<void> =>
			Promise.resolve(),
	} = {}) {
		return render(RebaseEditor, {
			props: {
				repoPath: "/test/repo",
				commits,
				branchName: "feature/login",
				base: { kind: "branch", name: "main" },
				onclose,
				onstart,
				onfocuschange: () => {},
			},
		});
	}

	it.each([
		["i", "İ"],
		["\u0307s", "İS"],
		["stanbul", "STANBUL"],
	])(
		"highlights %s at its source offset when a subject expands in lowercase",
		async (query, source) => {
			renderEditor({ commits: [{ ...TEST_ITEMS[0], summary: "İSTANBUL" }] });
			await fireEvent.click(
				screen.getByRole("button", { name: "Find in rebase plan" }),
			);
			const field = screen.getByRole("textbox", {
				name: "Find in rebase plan…",
			});

			await fireEvent.input(field, { target: { value: query } });

			expect(screen.getByRole("mark").textContent).toBe(source);
		},
	);

	it("holds its plan in a keyed list, which lifts the focused step in the neutral key fill while the editor has the focus", () => {
		renderEditor();

		expect(
			screen
				.getByRole("listbox", { name: "Commits to rebase" })
				.closest(".keyed-list"),
		).not.toBeNull();
	});

	it("jumps to a matching subject or full SHA without hiding or editing plan steps", async () => {
		const { container } = renderEditor();
		const plan = screen.getByRole("listbox", { name: "Commits to rebase" });
		const original = within(plan)
			.getAllByRole("button", { name: /^Action for / })
			.map((box) => box.getAttribute("aria-label"));
		await fireEvent.click(
			screen.getByRole("button", { name: "Find in rebase plan" }),
		);
		const field = screen.getByRole("textbox", { name: "Find in rebase plan…" });
		await fireEvent.input(field, { target: { value: ":" } });
		expect(screen.getByText("1 of 3")).toBeVisible();
		await fireEvent.keyDown(field, { key: "Enter", shiftKey: true });
		expect(screen.getByText("3 of 3")).toBeVisible();
		const subjectHit = within(plan).getByRole("mark");
		expect(subjectHit.textContent).toBe(":");
		expect(subjectHit.closest('[role="option"]')).toHaveTextContent(
			"feat: add login",
		);
		expect(scrolled.at(-1)).toBe(subjectHit);
		const next = screen.getByRole("button", { name: "Next match" });
		next.focus();
		await fireEvent.keyDown(next, { key: "d" });
		await fireEvent.keyDown(next, { key: "ArrowDown", shiftKey: true });
		expect(actions(container)).toEqual(["pick", "pick", "pick"]);
		await fireEvent.input(field, {
			target: { value: TEST_ITEMS[1].oid.toUpperCase() },
		});
		expect(screen.getByText("1 of 1")).toBeVisible();
		expect(within(plan).getByRole("mark")).toHaveTextContent(TEST_ITEMS[1].oid);
		await fireEvent.keyDown(field, { key: "Escape" });
		const selected = within(plan).getByRole("option", {
			selected: true,
			name: /fix: null check/,
		});
		expect(selected).toHaveTextContent("fix: null check");
		expect(selected).toHaveFocus();
		expect(
			within(plan)
				.getAllByRole("button", { name: /^Action for / })
				.map((box) => box.getAttribute("aria-label")),
		).toEqual(original);
		expect(actions(container)).toEqual(["pick", "pick", "pick"]);
	});

	function actions(container: HTMLElement) {
		return [...container.querySelectorAll("[data-rebase-row]")].map(actionOf);
	}

	async function renderColumns() {
		renderEditor();
		await repliesShown();

		return (column: string) =>
			screen.getByRole("slider", { name: `Resize ${column} column` });
	}

	async function press(handle: HTMLElement, key: string, times: number) {
		for (let count = 0; count < times; count++) {
			await fireEvent.keyDown(handle, { key });
		}
	}

	it.each([
		{ key: "ArrowLeft", width: "128" },
		{ key: "ArrowRight", width: "112" },
	])(
		"moves the edge before the Author column a step the way $key points",
		async ({ key, width }) => {
			const handle = await renderColumns();

			await press(handle("Author"), key, 1);

			expect(handle("Author")).toHaveAttribute("aria-valuenow", width);
		},
	);

	it("stops a key at the widest a drag makes the column", async () => {
		const handle = await renderColumns();

		await press(handle("SHA"), "ArrowLeft", 6);

		expect(handle("SHA")).toHaveAttribute("aria-valuenow", "120");
		expect(handle("SHA")).toHaveAttribute("aria-valuemax", "120");
	});

	it("stops a key at the narrowest a drag makes the column", async () => {
		const handle = await renderColumns();

		await press(handle("Date"), "ArrowRight", 13);

		expect(handle("Date")).toHaveAttribute("aria-valuenow", "40");
		expect(handle("Date")).toHaveAttribute("aria-valuemin", "40");
	});

	it("raises each column's narrowest width with the interface font", async () => {
		const handle = await renderColumns();

		await drawPageIn({ interface: INSTALLED_FAMILY });

		// "Date" is 24px, and twice that in the installed font, beside 16px of
		// padding.
		expect(handle("Date")).toHaveAttribute("aria-valuemin", "64");
	});

	function widthsStored() {
		return mockInvoke.mock.calls
			.filter(([command]) => command === "prefs_set")
			.map(([, args]) => args as { key: string; value: unknown })
			.filter(({ key }) => key === "rebase_column_widths")
			.map(({ value }) => value);
	}

	it("stores nothing for a key that finds the column at its limit", async () => {
		const handle = await renderColumns();
		await press(handle("SHA"), "ArrowLeft", 5);
		const stored = widthsStored().length;

		await press(handle("SHA"), "ArrowLeft", 1);

		expect(widthsStored()).toHaveLength(stored);
	});

	it.each([
		{ limit: "widest", to: 0, width: "400" },
		{ limit: "narrowest", to: 1000, width: "52" },
	])("stops a drag of the edge at the $limit", async ({ to, width }) => {
		const handle = await renderColumns();

		await fireEvent.mouseDown(handle("Author"), { clientX: 500 });
		await fireEvent.mouseMove(window, { clientX: to });
		await fireEvent.mouseUp(window);

		expect(handle("Author")).toHaveAttribute("aria-valuenow", width);
	});

	it("stores the widths a drag left when it is released", async () => {
		const handle = await renderColumns();

		await fireEvent.mouseDown(handle("Author"), { clientX: 500 });
		await fireEvent.mouseMove(window, { clientX: 480 });
		const whileHeld = widthsStored();
		await fireEvent.mouseUp(window);

		expect(whileHeld).toEqual([]);
		expect(widthsStored()).toEqual([{ sha: 80, author: 140, date: 100 }]);
	});

	function rejectSaving(rejectedKey: string) {
		mockInvoke.mockImplementation(async (command, args) => {
			if (
				command === "prefs_set" &&
				(args as { key: string }).key === rejectedKey
			)
				throw new Error("disk full");
			return undefined;
		});
	}

	function errorsShown(): string[] {
		return toasts.items
			.filter(({ kind }) => kind === "error")
			.map(({ message }) => message);
	}

	/** Answers each read of one preference with the next answer, and every read
	 *  after the answers run out with the last one. */
	function answerReads(readKey: string, ...answers: unknown[]) {
		let count = 0;
		mockInvoke.mockImplementation(async (command, args) => {
			if (command !== "prefs_get" || (args as { key: string }).key !== readKey)
				return undefined;

			const answer = answers[Math.min(count++, answers.length - 1)];
			if (answer instanceof Error) throw answer;

			return answer;
		});
	}

	/** Opens the column header's menu and picks one of its columns. */
	async function pickInHeaderMenu(label: string) {
		await fireEvent.contextMenu(screen.getByText("Author"));
		await waitFor(() => expect(nativeMenus.openedCount).toBe(1));
		nativeMenus.press(label);
	}

	function visibilityStored() {
		return mockInvoke.mock.calls
			.filter(([command]) => command === "prefs_set")
			.map(([, args]) => args as { key: string; value: unknown })
			.filter(({ key }) => key === "rebase_column_visibility")
			.map(({ value }) => value);
	}

	/** Holds the read of one preference until the test releases it with a value. */
	function holdReading(heldKey: string) {
		let answer!: (value: unknown) => void;
		const answered = new Promise<unknown>((resolve) => {
			answer = resolve;
		});
		mockInvoke.mockImplementation(async (command, args) => {
			if (command === "prefs_get" && (args as { key: string }).key === heldKey)
				return answered;
			return undefined;
		});
		return answer;
	}

	it("keeps the widths a key leaves before the saved widths arrive", async () => {
		const answer = holdReading("rebase_column_widths");
		const handle = await renderColumns();

		await press(handle("Author"), "ArrowRight", 1);
		answer({ sha: 100, author: 200, date: 150 });
		await repliesShown();

		expect(
			["SHA", "Author", "Date"].map((column) =>
				handle(column).getAttribute("aria-valuenow"),
			),
		).toEqual(["100", "112", "150"]);
	});

	it("stores the saved widths of the columns a key before their arrival left alone", async () => {
		const answer = holdReading("rebase_column_widths");
		const handle = await renderColumns();

		await press(handle("Author"), "ArrowRight", 1);
		answer({ sha: 100, author: 200, date: 150 });
		await repliesShown();

		expect(widthsStored()).toEqual([{ sha: 100, author: 112, date: 150 }]);
	});

	it("keeps a column hidden in the header menu before the saved columns arrive", async () => {
		const answer = holdReading("rebase_column_visibility");
		await renderColumns();
		await pickInHeaderMenu("SHA");
		answer({ sha: true, author: true, date: true });
		await repliesShown();

		expect(
			screen.queryByRole("slider", { name: "Resize SHA column" }),
		).toBeNull();
	});

	it("stores the saved visibility of the columns a header pick before their arrival left alone", async () => {
		const answer = holdReading("rebase_column_visibility");
		await renderColumns();

		await pickInHeaderMenu("SHA");
		answer({ sha: true, author: true, date: false });
		await repliesShown();

		expect(visibilityStored()).toEqual([
			{ sha: false, author: true, date: false },
		]);
	});

	it.each(["rebase_column_widths", "rebase_column_visibility"])(
		"opens on the default columns and reports a %s it could not load",
		async (key) => {
			answerReads(key, new Error("disk unreadable"));

			const handle = await renderColumns();

			expect(errorsShown()).toEqual([
				"Could not load the rebase editor's columns",
			]);
			expect(handle("Author")).toHaveAttribute("aria-valuenow", "120");
		},
	);

	describe("when the saved widths could not be read", () => {
		it("stores no widths for a key, and reports a save it could not make", async () => {
			answerReads("rebase_column_widths", new Error("disk unreadable"));
			const handle = await renderColumns();

			await press(handle("Author"), "ArrowRight", 1);
			await repliesShown();

			expect(widthsStored()).toEqual([]);
			expect(errorsShown()).toEqual([
				"Could not load the rebase editor's columns",
				"Could not save the rebase editor's columns",
			]);
		});

		it("reads them again for a key, and stores them with the key's width", async () => {
			answerReads("rebase_column_widths", new Error("disk unreadable"), {
				sha: 100,
				author: 200,
				date: 150,
			});
			const handle = await renderColumns();

			await press(handle("Author"), "ArrowRight", 1);
			await repliesShown();

			expect(widthsStored()).toEqual([{ sha: 100, author: 112, date: 150 }]);
		});
	});

	describe("when the saved visibility could not be read", () => {
		it("stores no visibility for a header pick, and reports a save it could not make", async () => {
			answerReads("rebase_column_visibility", new Error("disk unreadable"));
			await renderColumns();

			await pickInHeaderMenu("SHA");
			await repliesShown();

			expect(visibilityStored()).toEqual([]);
			expect(errorsShown()).toEqual([
				"Could not load the rebase editor's columns",
				"Could not save the rebase editor's columns",
			]);
		});
	});

	it("keeps the widths a key leaves and reports a save it could not make", async () => {
		rejectSaving("rebase_column_widths");
		const handle = await renderColumns();

		await press(handle("Author"), "ArrowRight", 1);
		await repliesShown();

		expect(errorsShown()).toEqual([
			"Could not save the rebase editor's columns",
		]);
		expect(handle("Author")).toHaveAttribute("aria-valuenow", "112");
	});

	it("keeps the widths a drag leaves and reports a save it could not make", async () => {
		rejectSaving("rebase_column_widths");
		const handle = await renderColumns();

		await fireEvent.mouseDown(handle("Author"), { clientX: 500 });
		await fireEvent.mouseMove(window, { clientX: 480 });
		await fireEvent.mouseUp(window);
		await repliesShown();

		expect(errorsShown()).toEqual([
			"Could not save the rebase editor's columns",
		]);
		expect(handle("Author")).toHaveAttribute("aria-valuenow", "140");
	});

	it("hides a column picked in the header menu and reports a save it could not make", async () => {
		rejectSaving("rebase_column_visibility");
		await renderColumns();

		await pickInHeaderMenu("SHA");
		await repliesShown();

		expect(errorsShown()).toEqual([
			"Could not save the rebase editor's columns",
		]);
		expect(
			screen.queryByRole("slider", { name: "Resize SHA column" }),
		).toBeNull();
	});

	it("stores the widths a key leaves, as the release of a drag does", async () => {
		const handle = await renderColumns();

		await press(handle("Author"), "ArrowRight", 1);

		expect(mockInvoke).toHaveBeenCalledWith("prefs_set", {
			key: "rebase_column_widths",
			value: { sha: 80, author: 112, date: 100 },
		});
	});

	it.each([
		{ hidden: "sha", shown: ["Author", "Date"] },
		{ hidden: "author", shown: ["SHA", "Date"] },
		{ hidden: "date", shown: ["SHA", "Author"] },
	])(
		"gives every shown column a handle of its own with $hidden hidden",
		async ({ hidden, shown }) => {
			mockInvoke.mockImplementation((command, args) =>
				Promise.resolve(
					command === "prefs_get" &&
						(args as { key: string }).key === "rebase_column_visibility"
						? { sha: true, author: true, date: true, [hidden]: false }
						: undefined,
				),
			);

			renderEditor();
			await repliesShown();

			expect(
				screen.getAllByRole("slider").map((h) => h.getAttribute("aria-label")),
			).toEqual(shown.map((column) => `Resize ${column} column`));
		},
	);

	it("follows a drag of the edge before a column", async () => {
		const handle = await renderColumns();

		await fireEvent.mouseDown(handle("Author"), { clientX: 500 });
		await fireEvent.mouseMove(window, { clientX: 480 });
		await fireEvent.mouseUp(window);

		expect(handle("Author")).toHaveAttribute("aria-valuenow", "140");
	});

	function planRow(container: HTMLElement, index: number): Element {
		const row = container.querySelector(`[data-rebase-row="${index}"]`);
		if (!row) throw new Error(`the plan has no row ${index}`);

		return row;
	}

	/** The action a row takes, as its action button names it. */
	function actionOf(row: Element): string {
		const button = within(row as HTMLElement).getByRole("button", {
			name: /^Action for /,
		});

		return button.textContent?.trim().toLowerCase() ?? "";
	}

	/** Chooses an action for a row the way a user does: a press on its action
	 *  button, then the item of the native menu it opens. */
	async function chooseAction(
		container: HTMLElement,
		index: number,
		label: string,
	) {
		const shown = nativeMenus.openedCount;
		const button = within(planRow(container, index) as HTMLElement).getByRole(
			"button",
			{ name: /^Action for / },
		);

		await fireEvent.click(button);
		await waitFor(() => expect(nativeMenus.openedCount).toBe(shown + 1));

		nativeMenus.press(label);
		await tick();
	}

	it("renders without crashing", () => {
		const { container } = render(RebaseEditor, {
			props: {
				repoPath: "/test/repo",
				commits: TEST_ITEMS,
				branchName: "feature/login",
				base: { kind: "branch", name: "main" },
				onclose: vi.fn(),
				onstart: vi.fn(),
				onfocuschange: () => {},
			},
		});
		expect(container).toBeTruthy();
	});

	it("renders Interactive Rebase title", () => {
		render(RebaseEditor, {
			props: {
				repoPath: "/test/repo",
				commits: TEST_ITEMS,
				branchName: "feature/login",
				base: { kind: "branch", name: "main" },
				onclose: vi.fn(),
				onstart: vi.fn(),
				onfocuschange: () => {},
			},
		});
		expect(screen.getByText("Interactive Rebase")).toBeInTheDocument();
	});

	describe("header refs", () => {
		const BASE_OID = "9959ac6f00d1e2f3a4b5c6d7e8f9a0b1c2d3e4f5";

		function renderOnto(base: RebaseBase) {
			render(RebaseEditor, {
				props: {
					repoPath: "/test/repo",
					commits: TEST_ITEMS,
					branchName: "feature/login",
					base,
					onclose: vi.fn(),
					onstart: vi.fn(),
					onfocuschange: () => {},
				},
			});
		}

		beforeEach(() => {
			vi.mocked(writeText).mockClear();
			_resetToasts();
		});

		it.each([
			["feature/login", { kind: "branch", name: "release/2.0" }],
			["release/2.0", { kind: "branch", name: "release/2.0" }],
			["9959ac6", { kind: "commit", oid: BASE_OID }],
		] as const)("draws %s as a ref chip", (name, base) => {
			renderOnto(base);

			expect(screen.getByRole("button", { name })).toHaveClass(
				"rounded-full",
				"bg-chip-accent-bg",
				"font-mono",
			);
		});

		it("copies the branch name when its chip is pressed", async () => {
			renderOnto({ kind: "branch", name: "release/2.0" });

			await fireEvent.click(
				screen.getByRole("button", { name: "feature/login" }),
			);

			expect(vi.mocked(writeText)).toHaveBeenCalledWith("feature/login");
			expect(toasts.items).toEqual([
				{
					id: expect.any(Number),
					message: "Copied feature/login",
					kind: "success",
				},
			]);
		});

		it("copies the base branch name when its chip is pressed", async () => {
			renderOnto({ kind: "branch", name: "release/2.0" });

			await fireEvent.click(
				screen.getByRole("button", { name: "release/2.0" }),
			);

			expect(vi.mocked(writeText)).toHaveBeenCalledWith("release/2.0");
			expect(toasts.items).toEqual([
				{
					id: expect.any(Number),
					message: "Copied release/2.0",
					kind: "success",
				},
			]);
		});

		describe("when the base is a commit no branch points at", () => {
			it("copies the full oid of the short one it shows", async () => {
				renderOnto({ kind: "commit", oid: BASE_OID });

				await fireEvent.click(screen.getByRole("button", { name: "9959ac6" }));

				expect(vi.mocked(writeText)).toHaveBeenCalledWith(BASE_OID);
				expect(toasts.items).toEqual([
					{
						id: expect.any(Number),
						message: "Copied 9959ac6",
						kind: "success",
					},
				]);
			});
		});

		describe("when the base is the repository root", () => {
			it("names the root without offering anything to copy", () => {
				renderOnto({ kind: "root" });

				const root = screen.getByText("root");
				expect(root).toBeVisible();
				expect(root).toHaveClass(
					"rounded-full",
					"bg-chip-accent-bg",
					"font-mono",
				);
				expect(screen.queryByRole("button", { name: "root" })).toBeNull();
			});
		});
	});

	it("renders commit summaries", () => {
		render(RebaseEditor, {
			props: {
				repoPath: "/test/repo",
				commits: TEST_ITEMS,
				branchName: "feature/login",
				base: { kind: "branch", name: "main" },
				onclose: vi.fn(),
				onstart: vi.fn(),
				onfocuschange: () => {},
			},
		});
		// Items are reversed for display (newest-first)
		expect(screen.getByText("docs: readme")).toBeInTheDocument();
		expect(screen.getByText("fix: null check")).toBeInTheDocument();
		expect(screen.getByText("feat: add login")).toBeInTheDocument();
	});

	it("renders commit short OIDs", () => {
		render(RebaseEditor, {
			props: {
				repoPath: "/test/repo",
				commits: TEST_ITEMS,
				branchName: "feature/login",
				base: { kind: "branch", name: "main" },
				onclose: vi.fn(),
				onstart: vi.fn(),
				onfocuschange: () => {},
			},
		});
		expect(screen.getByText("aaa111a")).toBeInTheDocument();
		expect(screen.getByText("bbb222b")).toBeInTheDocument();
		expect(screen.getByText("ccc333c")).toBeInTheDocument();
	});

	describe("clicking a row's SHA", () => {
		beforeEach(() => {
			vi.mocked(writeText).mockClear();
			vi.mocked(writeText).mockResolvedValue(undefined);
		});

		it("copies the full oid, not the short oid", async () => {
			render(RebaseEditor, {
				props: {
					repoPath: "/test/repo",
					commits: TEST_ITEMS,
					branchName: "feature/login",
					base: { kind: "branch", name: "main" },
					onclose: vi.fn(),
					onstart: vi.fn(),
					onfocuschange: () => {},
				},
			});

			await fireEvent.click(screen.getByText("aaa111a"));

			expect(vi.mocked(writeText)).toHaveBeenCalledWith(
				"aaa111aaa111aaa1aaa111aaa111aaa1aaa111aa",
			);
		});

		it("does not focus the row", async () => {
			// Row 0 is focused by default, so click a non-default row's SHA: it
			// stays unfocused only if the click never reaches the row handler.
			const { container } = render(RebaseEditor, {
				props: {
					repoPath: "/test/repo",
					commits: TEST_ITEMS,
					branchName: "feature/login",
					base: { kind: "branch", name: "main" },
					onclose: vi.fn(),
					onstart: vi.fn(),
					onfocuschange: () => {},
				},
			});

			await fireEvent.click(screen.getByText("bbb222b"));

			const row = container.querySelector('[data-rebase-row="1"]');
			expect(row?.classList.contains("rebase-row-focused")).toBe(false);
		});
	});

	it("names the preview dismissal and start actions", () => {
		render(RebaseEditor, {
			props: {
				repoPath: "/test/repo",
				commits: TEST_ITEMS,
				branchName: "feature/login",
				base: { kind: "branch", name: "main" },
				onclose: vi.fn(),
				onstart: vi.fn(),
				onfocuschange: () => {},
			},
		});
		expect(
			screen.getByRole("button", { name: "Cancel rebase preview" }),
		).toBeInTheDocument();
		expect(screen.getByText("Start Rebase")).toBeInTheDocument();
	});

	it("paints starting in the success tone and cancelling in the neutral tone", () => {
		render(RebaseEditor, {
			props: {
				repoPath: "/test/repo",
				commits: TEST_ITEMS,
				branchName: "feature/login",
				base: { kind: "branch", name: "main" },
				onclose: vi.fn(),
				onstart: vi.fn(),
				onfocuschange: () => {},
			},
		});

		expect(screen.getByRole("button", { name: "Start Rebase" })).toHaveClass(
			"bg-success-bg",
		);
		expect(
			screen.getByRole("button", { name: "Cancel rebase preview" }),
		).toHaveClass("bg-transparent");
	});

	it("closes when the user cancels the preview", async () => {
		const onclose = vi.fn();
		render(RebaseEditor, {
			props: {
				repoPath: "/test/repo",
				commits: TEST_ITEMS,
				branchName: "feature/login",
				base: { kind: "branch", name: "main" },
				onclose,
				onstart: vi.fn(),
				onfocuschange: () => {},
			},
		});
		await fireEvent.click(
			screen.getByRole("button", { name: "Cancel rebase preview" }),
		);
		expect(onclose).toHaveBeenCalledOnce();
	});

	it("renders action dropdown options", () => {
		render(RebaseEditor, {
			props: {
				repoPath: "/test/repo",
				commits: TEST_ITEMS,
				branchName: "feature/login",
				base: { kind: "branch", name: "main" },
				onclose: vi.fn(),
				onstart: vi.fn(),
				onfocuschange: () => {},
			},
		});
		const pickOptions = screen.getAllByText("Pick");
		expect(pickOptions.length).toBeGreaterThanOrEqual(3);
	});

	it("renders column headers", () => {
		render(RebaseEditor, {
			props: {
				repoPath: "/test/repo",
				commits: TEST_ITEMS,
				branchName: "feature/login",
				base: { kind: "branch", name: "main" },
				onclose: vi.fn(),
				onstart: vi.fn(),
				onfocuschange: () => {},
			},
		});
		expect(screen.getByText("Action")).toBeInTheDocument();
		expect(screen.getByText("Message")).toBeInTheDocument();
		expect(screen.getByText("SHA")).toBeInTheDocument();
		expect(screen.getByText("Author")).toBeInTheDocument();
		expect(screen.getByText("Date")).toBeInTheDocument();
	});

	describe("date column", () => {
		const pinnedNow = new Date("2026-07-28T10:29:00Z");

		function renderItemAgedDays(days: number) {
			return render(RebaseEditor, {
				props: {
					repoPath: "/test/repo",
					commits: [
						{
							oid: "aaa111aaa111aaa1aaa111aaa111aaa1aaa111aa",
							short_oid: "aaa111a",
							summary: "feat: add login",
							author_name: "Test Author",
							author_timestamp:
								pinnedNow.getTime() / 1000 - days * 24 * 60 * 60,
						},
					],
					branchName: "feature/login",
					base: { kind: "branch", name: "main" },
					onclose: vi.fn(),
					onstart: vi.fn(),
					onfocuschange: () => {},
				},
			});
		}

		beforeEach(() => {
			vi.useFakeTimers();
			vi.setSystemTime(pinnedNow);
		});

		afterEach(() => {
			vi.useRealTimers();
		});

		it("renders a commit from the current minute as just now", () => {
			const { getByText } = renderItemAgedDays(0);

			expect(getByText("just now")).toBeInTheDocument();
		});

		it("renders a 400-day-old commit in years", () => {
			const { getByText } = renderItemAgedDays(400);

			expect(getByText("1y ago")).toBeInTheDocument();
		});

		it("advances a mounted date cell without a prop change", async () => {
			const { getByText } = renderItemAgedDays(0);
			const dateCell = getByText("just now");

			await vi.advanceTimersByTimeAsync(2 * 60 * 60 * 1000 + 1_000);

			expect(dateCell).toHaveTextContent("2h ago");
		});

		it("reveals the exact date on hover, and carries it as the accessible name", () => {
			try {
				const { getByText } = renderItemAgedDays(0);
				const exact = exactLabel(pinnedNow.getTime() / 1000);
				const cell = getByText("just now");

				expect(cell.getAttribute("title")).toBeNull();
				expect(cell.getAttribute("aria-label")).toBe(exact);

				cell.dispatchEvent(new MouseEvent("mouseenter"));
				vi.advanceTimersByTime(SHOW_DELAY_MS);

				expect(document.querySelector(".tooltip-pop")?.textContent).toBe(exact);
			} finally {
				document.querySelector(".tooltip-pop")?.remove();
			}
		});
	});

	describe("the plan's rows", () => {
		it("are the options of a named listbox, each a tab stop", () => {
			renderEditor();

			const list = screen.getByRole("listbox", { name: "Commits to rebase" });

			expect(
				[...list.querySelectorAll("[data-rebase-row]")].map((row) => [
					row.getAttribute("role"),
					row.getAttribute("tabindex"),
				]),
			).toEqual([
				["option", "0"],
				["option", "0"],
				["option", "0"],
			]);
		});

		it("mark the one the cursor is on as selected", async () => {
			const { container } = renderEditor();
			const rows = [...container.querySelectorAll("[data-rebase-row]")];

			await fireEvent.click(rows[1]);

			expect(rows.map((row) => row.getAttribute("aria-selected"))).toEqual([
				"false",
				"true",
				"false",
			]);
		});

		it("are described by their validation error, which the list does not own", async () => {
			const { container } = renderEditor();
			const oldest = TEST_ITEMS.length - 1;

			await fireEvent.click(planRow(container, oldest));
			await fireEvent.keyDown(planRow(container, oldest), { key: "s" });

			expect(planRow(container, oldest)).toHaveAccessibleDescription(
				"Cannot squash the first commit",
			);
			expect(
				screen.getByText("Cannot squash the first commit"),
			).toHaveAttribute("aria-hidden", "true");
		});

		it("take an action key pressed on the toolbar", async () => {
			const { container } = renderEditor();

			await fireEvent.keyDown(screen.getByRole("button", { name: "Reset" }), {
				key: "s",
			});

			expect(actions(container)).toEqual(["squash", "pick", "pick"]);
		});

		it("ignore an action key pressed outside the editor", async () => {
			const { container } = renderEditor();

			await fireEvent.keyDown(document.body, { key: "s" });

			expect(actions(container)).toEqual(["pick", "pick", "pick"]);
		});

		it("keep the keys after a move, so the next press moves the same commit again", async () => {
			const { container } = renderEditor();
			(planRow(container, 0) as HTMLElement).focus();

			for (let step = 0; step < 2; step++) {
				await fireEvent.keyDown(document.activeElement as Element, {
					key: "ArrowDown",
					shiftKey: true,
				});
			}

			expect(planRow(container, 2)).toHaveTextContent("docs: readme");
			expect(planRow(container, 2)).toHaveFocus();
		});

		it("leave a letter pressed with a command key to the app's shortcuts", async () => {
			const { container } = renderEditor();

			await fireEvent.keyDown(planRow(container, 0), {
				key: "p",
				metaKey: true,
			});
			await fireEvent.keyDown(planRow(container, 0), {
				key: "s",
				ctrlKey: true,
			});

			expect(actions(container)).toEqual(["pick", "pick", "pick"]);
			expect(planRow(container, 0)).toHaveAttribute("aria-selected", "true");
		});

		it("take an action key typed as a capital", async () => {
			const { container } = renderEditor();

			await fireEvent.keyDown(planRow(container, 0), {
				key: "S",
				shiftKey: true,
			});

			expect(actions(container)).toEqual(["squash", "pick", "pick"]);
		});

		it("ignore an action key pressed on a row's SHA", async () => {
			const { container } = renderEditor();

			await fireEvent.keyDown(screen.getByText("ccc333c"), { key: "s" });

			expect(actions(container)).toEqual(["pick", "pick", "pick"]);
		});
	});

	describe("a right click", () => {
		it("on the column header takes the native menu's place", async () => {
			renderEditor();

			const unhandled = await fireEvent.contextMenu(screen.getByText("Author"));

			expect(unhandled).toBe(false);
		});

		it("on the column header shows the editor's own menu", async () => {
			renderEditor();

			await fireEvent.contextMenu(screen.getByText("Author"));

			await waitFor(() => expect(nativeMenus.openedCount).toBe(1));
		});

		it.each(["Interactive Rebase", "fix: null check"])(
			"on %s leaves the native menu alone",
			async (text) => {
				renderEditor();

				const unhandled = await fireEvent.contextMenu(screen.getByText(text));

				expect(unhandled).toBe(true);
			},
		);

		it("on another editor's column header shows one menu, not two", async () => {
			renderEditor();
			const second = renderEditor();

			await fireEvent.contextMenu(within(second.container).getByText("Author"));

			await waitFor(() => expect(nativeMenus.openedCount).toBe(1));
		});
	});

	describe("a row's action button", () => {
		function actionButton(container: HTMLElement, index: number) {
			return within(planRow(container, index) as HTMLElement).getByRole(
				"button",
				{ name: /^Action for / },
			);
		}

		function offered() {
			return nativeMenus
				.entries()
				.map(({ text, checked }) => ({ text, checked }));
		}

		it("shows the action the row takes", () => {
			const { container } = renderEditor();

			expect(actionButton(container, 0)).toHaveTextContent("Pick");
		});

		it("offers every action in the native menu with the row's own checked", async () => {
			const { container } = renderEditor();

			await fireEvent.click(actionButton(container, 0));

			await waitFor(() => expect(nativeMenus.openedCount).toBe(1));
			expect(offered()).toEqual([
				{ text: "Pick", checked: true },
				{ text: "Reword", checked: false },
				{ text: "Squash", checked: false },
				{ text: "Drop", checked: false },
			]);
		});

		it("takes the action chosen in the menu", async () => {
			const { container } = renderEditor();
			await chooseAction(container, 0, "Drop");

			expect(actionButton(container, 0)).toHaveTextContent("Drop");
		});

		it("opens the message editor when Reword is chosen", async () => {
			const { container } = renderEditor();

			await chooseAction(container, 0, "Reword");

			expect(
				await screen.findByRole("button", { name: "Update Message" }),
			).toBeVisible();
		});

		it("leaves Enter on it to press the button rather than open the row's message editor", async () => {
			const { container } = renderEditor();

			const unhandled = await fireEvent.keyDown(actionButton(container, 0), {
				key: "Enter",
			});

			expect(unhandled).toBe(true);
		});
	});

	describe("with the focus on the message editor's Update button", () => {
		const REWORDING_THE_NEWEST = [
			["reword", "docs: readme"],
			["pick", "fix: null check"],
			["pick", "feat: add login"],
		];

		async function openMessageEditor() {
			const closed: true[] = [];
			const { container } = renderEditor({
				onclose: () => closed.push(true),
			});
			await fireEvent.dblClick(planRow(container, 0));
			const update = await screen.findByRole("button", {
				name: "Update Message",
			});
			update.focus();

			return { container, update, closed };
		}

		function plan(container: HTMLElement) {
			return [...container.querySelectorAll("[data-rebase-row]")].map((row) => [
				actionOf(row),
				row.querySelector(".rebase-cell-message")?.textContent?.trim(),
			]);
		}

		it.each([
			{ name: "s", init: { key: "s" } },
			{ name: "Shift+ArrowDown", init: { key: "ArrowDown", shiftKey: true } },
		])(
			"leaves the plan and the message editor as they were on $name",
			async ({ init }) => {
				const { container, update } = await openMessageEditor();

				await fireEvent.keyDown(update, init);

				expect(plan(container)).toEqual(REWORDING_THE_NEWEST);
				expect(screen.getByRole("dialog")).toBeInTheDocument();
			},
		);

		it("draws the message editor as a dialog named by its title", async () => {
			await openMessageEditor();

			const dialog = screen.getByRole("dialog", {
				name: "Reword commit message",
			});
			expect(dialog.tagName).toBe("DIALOG");
			expect(dialog).toHaveAttribute("open");
		});

		it("hands the message editor to the editor, out of the list's rows", async () => {
			const { container } = await openMessageEditor();

			const owned = container
				.querySelector(".rebase-editor")
				?.getAttribute("aria-owns");

			expect(owned).toBeTruthy();
			expect(screen.getByRole("dialog")).toHaveAttribute("id", owned);
		});

		it("cancels only the message edit on Escape", async () => {
			const { container, update, closed } = await openMessageEditor();

			await fireEvent.keyDown(update, { key: "Escape" });

			expect(screen.queryByRole("dialog")).toBeNull();
			expect(plan(container)).toEqual([
				["pick", "docs: readme"],
				["pick", "fix: null check"],
				["pick", "feat: add login"],
			]);
			expect(closed).toEqual([]);
		});

		it.each(["s", "Escape"])(
			"keeps %s pressed there from the window's shortcuts",
			async (key) => {
				const { update } = await openMessageEditor();
				const reached: string[] = [];
				const record = (e: KeyboardEvent) => reached.push(e.key);
				window.addEventListener("keydown", record);
				onTestFinished(() => window.removeEventListener("keydown", record));

				await fireEvent.keyDown(update, { key });

				expect(reached).toEqual([]);
			},
		);
	});

	// Every open tab's editor lives in the one document, and data-rebase-row is a
	// raw loop index, so a document-rooted query collides across instances.
	describe("with a second editor mounted", () => {
		it("scrolls its own row into view", async () => {
			renderEditor();
			const second = renderEditor();

			await fireEvent.keyDown(
				second.container.querySelector(".rebase-editor") as Element,
				{ key: "ArrowDown" },
			);

			expect(second.container.contains(scrolled.at(-1) ?? null)).toBe(true);
		});

		it("leaves the first editor's plan alone under a key pressed in its own", async () => {
			const first = renderEditor();
			const second = renderEditor();

			await fireEvent.keyDown(planRow(second.container, 0), { key: "s" });

			expect(actions(first.container)).toEqual(["pick", "pick", "pick"]);
			expect(actions(second.container)).toEqual(["squash", "pick", "pick"]);
		});
	});

	it("sets the message being reworded in the text font", async () => {
		const { container } = renderEditor();

		await fireEvent.dblClick(planRow(container, 0));

		const editor = within(await screen.findByRole("dialog"));
		expect(editor.getByPlaceholderText("Summary (required)")).toHaveClass(
			"font-prose",
		);
	});

	describe("when the message editor opens", () => {
		beforeEach(() => {
			vi.useFakeTimers({
				toFake: ["requestAnimationFrame", "cancelAnimationFrame"],
			});
		});

		afterEach(() => {
			vi.useRealTimers();
		});

		it("takes the focus in the summary with all of its text selected", async () => {
			const { container } = renderEditor();
			await fireEvent.dblClick(planRow(container, 0));
			const summary = within(
				await screen.findByRole("dialog"),
			).getByPlaceholderText("Summary (required)");

			vi.advanceTimersToNextFrame();

			expect(summary).toHaveFocus();
			expect(summary).toHaveSelection("docs: readme");
		});
	});

	describe("when the message editor closes", () => {
		const NEWEST = TEST_ITEMS[2].oid;

		function answerDetails() {
			mockInvoke.mockImplementation(async (command, args) => {
				if (command !== "get_commit_detail") return undefined;
				const { oid } = args as { oid: string };
				const item = TEST_ITEMS.find((candidate) => candidate.oid === oid);
				return {
					summary: item?.summary,
					body: "Wrapped\nbody",
					message: `${item?.summary}\n\nWrapped\nbody\n`,
				};
			});
		}

		async function editTheNewest(container: HTMLElement) {
			await fireEvent.dblClick(planRow(container, 0));
			return screen.findByRole("dialog");
		}

		function renderStarting() {
			const sent: (readonly RebaseStep[])[] = [];
			const { container } = renderEditor({
				onstart: async (items) => {
					sent.push(items);
				},
			});
			const newest = () => sent[0]?.find((item) => item.oid === NEWEST);
			return { container, newest };
		}

		async function start(): Promise<void> {
			await fireEvent.click(
				screen.getByRole("button", { name: "Start Rebase" }),
			);
			await repliesShown();
		}

		it("leaves a pick a pick once its message edit is cancelled", async () => {
			answerDetails();
			const { container } = renderEditor();
			await editTheNewest(container);

			await fireEvent.click(screen.getByRole("button", { name: "Cancel" }));

			expect(actions(container)).toEqual(["pick", "pick", "pick"]);
		});

		it("leaves a pick a pick when its message is updated unchanged", async () => {
			answerDetails();
			const { container, newest } = renderStarting();
			await editTheNewest(container);
			await fireEvent.click(
				screen.getByRole("button", { name: "Update Message" }),
			);

			await start();

			expect(newest()).toMatchObject({ action: "pick", newMessage: null });
		});

		it("keeps the message git has for a reword whose editor changed nothing", async () => {
			answerDetails();
			const { container, newest } = renderStarting();
			await chooseAction(container, 0, "Reword");
			await editTheNewest(container);
			await fireEvent.click(
				screen.getByRole("button", { name: "Update Message" }),
			);

			await start();

			expect(newest()).toMatchObject({ action: "reword", newMessage: null });
		});

		it("keeps the message git combines for a squash whose editor changed nothing", async () => {
			answerDetails();
			const { container, newest } = renderStarting();
			await chooseAction(container, 0, "Squash");
			await editTheNewest(container);
			await fireEvent.click(
				screen.getByRole("button", { name: "Update Message" }),
			);

			await start();

			expect(newest()).toMatchObject({ action: "squash", newMessage: null });
		});

		it("leaves a pick a pick when its only edit is trailing whitespace", async () => {
			answerDetails();
			const { container, newest } = renderStarting();
			const editor = await editTheNewest(container);
			await fireEvent.input(
				within(editor).getByPlaceholderText("Summary (required)"),
				{
					target: { value: `${TEST_ITEMS[2].summary}  ` },
				},
			);
			await fireEvent.click(
				screen.getByRole("button", { name: "Update Message" }),
			);

			await start();

			expect(newest()).toMatchObject({ action: "pick", newMessage: null });
		});

		it("rewords a pick whose summary was edited", async () => {
			answerDetails();
			const { container, newest } = renderStarting();
			const editor = await editTheNewest(container);
			await fireEvent.input(
				within(editor).getByPlaceholderText("Summary (required)"),
				{
					target: { value: "docs: the readme" },
				},
			);
			await fireEvent.click(
				screen.getByRole("button", { name: "Update Message" }),
			);

			await start();

			expect(newest()).toMatchObject({
				action: "reword",
				newMessage: "docs: the readme\n\nWrapped\nbody",
			});
		});
	});

	it.each(["Cancel", "Update Message"])(
		"gives the keys back to the plan once %s closes the message editor",
		async (name) => {
			const { container } = renderEditor();
			(planRow(container, 0) as HTMLElement).focus();
			await fireEvent.keyDown(planRow(container, 0), { key: "Enter" });
			const button = await screen.findByRole("button", { name });
			button.focus();

			await fireEvent.click(button);
			await fireEvent.keyDown(document.activeElement as Element, { key: "d" });

			expect(actions(container)).toEqual(["drop", "pick", "pick"]);
		},
	);

	describe("while git runs the plan", () => {
		function startHeld() {
			let answer = () => {};
			const view = renderEditor({
				onstart: () =>
					new Promise<void>((resolve) => {
						answer = resolve;
					}),
			});

			return { ...view, answer: () => answer() };
		}

		it("ignores an action key on a row", async () => {
			const { container } = startHeld();
			await fireEvent.click(
				screen.getByRole("button", { name: "Start Rebase" }),
			);

			await fireEvent.keyDown(planRow(container, 0), { key: "d" });

			expect(actions(container)).toEqual(["pick", "pick", "pick"]);
		});

		it("offers neither the rows' actions nor Reset", async () => {
			const { container } = startHeld();
			await fireEvent.keyDown(planRow(container, 0), { key: "d" });

			await fireEvent.click(
				screen.getByRole("button", { name: "Start Rebase" }),
			);

			for (const action of screen.getAllByRole("button", {
				name: /^Action for /,
			})) {
				expect(action).toBeDisabled();
			}
			expect(screen.getByRole("button", { name: "Reset" })).toBeDisabled();
		});

		it("shows Start Rebase as busy under its own label", async () => {
			startHeld();

			await fireEvent.click(
				screen.getByRole("button", { name: "Start Rebase" }),
			);

			const start = screen.getByRole("button", { name: "Start Rebase" });
			expect(start).toHaveAttribute("aria-busy", "true");
			expect(start).toBeEnabled();
		});

		it("opens no message editor on a row's Enter", async () => {
			const { container } = startHeld();
			await fireEvent.click(
				screen.getByRole("button", { name: "Start Rebase" }),
			);

			await fireEvent.keyDown(planRow(container, 0), { key: "Enter" });
			await repliesShown();

			expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
		});

		it("takes edits again once git answers", async () => {
			const { container, answer } = startHeld();
			await fireEvent.click(
				screen.getByRole("button", { name: "Start Rebase" }),
			);

			answer();
			await repliesShown();
			await fireEvent.keyDown(planRow(container, 0), { key: "d" });

			expect(actions(container)).toEqual(["drop", "pick", "pick"]);
		});
	});
});
