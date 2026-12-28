import { fireEvent, screen, waitFor, within } from "@testing-library/svelte";
import Sortable from "sortablejs";
import { beforeEach, describe, expect, it } from "vitest";
import { setLayout, stubLayout } from "../../__tests__/helpers/layout-stub.js";
import { preferReducedMotion } from "../../__tests__/helpers/motion-preference.js";
import {
	findInPlan,
	planList,
} from "../../__tests__/helpers/rebase/find-in-plan.js";
import { startHeldRebase } from "../../__tests__/helpers/rebase/held-rebase.js";
import {
	LOGIN,
	NULL_CHECK,
	OpenRebaseEditor,
	README,
} from "../../__tests__/helpers/rebase/rebase-editor.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { recordReveals } from "../../__tests__/helpers/reveal-recorder.js";
import { runOnPlatform } from "../../__tests__/helpers/run-on-platform.js";
import { toastsShown } from "../../__tests__/helpers/shown-toasts.js";
import type { RebaseBase } from "../../lib/rebase/rebase-preview.svelte.js";
import { prefixToneVar } from "../../lib/staging/commit-prefix.js";
import RebaseEditor from "./RebaseEditor.svelte";

const BASE_OID = "9959ac6f00d1e2f3a4b5c6d7e8f9a0b1c2d3e4f5";

let host: RepositoryReadHost;
let scrolled: readonly Element[];

beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
	scrolled = recordReveals();
});

describe(RebaseEditor, () => {
	it("lists every commit to rebase with its subject and short SHA", () => {
		const editor = new OpenRebaseEditor(host);

		expect(editor.plan).toEqual([
			["pick", "docs: readme"],
			["pick", "fix: null check"],
			["pick", "feat: add login"],
		]);
		expect(screen.getByText("ccc333c")).toBeInTheDocument();
		expect(screen.getByText("bbb222b")).toBeInTheDocument();
		expect(screen.getByText("aaa111a")).toBeInTheDocument();
	});

	it("sets a commit's type apart from its subject, as the graph does", () => {
		const editor = new OpenRebaseEditor(host);

		const type = within(editor.row(0)).getByText("docs");
		expect(type.style.color).toBe(prefixToneVar("docs"));
	});

	it("names the keys that edit the plan", () => {
		runOnPlatform("MacIntel");

		new OpenRebaseEditor(host);

		const legend = screen.getByRole("list", { name: "Keyboard shortcuts" });
		expect(legend).toHaveTextContent("⇧↑ Move Up");
	});

	it.each([
		{ motion: "slides the rows a drag passes", reduced: false, animation: 150 },
		{
			motion: "moves the rows a drag passes at once when motion is reduced",
			reduced: true,
			animation: 0,
		},
	])("$motion", ({ reduced, animation }) => {
		preferReducedMotion(reduced);

		new OpenRebaseEditor(host);

		const list = screen.getByRole("listbox");
		expect(Sortable.get(list)?.option("animation")).toBe(animation);
	});

	it("marks the commit the keys are on with the list's fill, not a second ring", () => {
		new OpenRebaseEditor(host);

		const [commit] = screen.getAllByRole("option");

		expect(commit).toHaveClass("focus-visible:outline-hidden");
	});

	it("paints starting in the success tone and cancelling in the neutral tone", () => {
		new OpenRebaseEditor(host);

		expect(screen.getByRole("button", { name: "Start Rebase" })).toHaveClass(
			"bg-success-bg",
		);
		expect(
			screen.getByRole("button", { name: "Cancel rebase preview" }),
		).toHaveClass("bg-transparent");
	});

	it("closes when the user cancels the preview", async () => {
		let closed = 0;
		new OpenRebaseEditor(host, { onclose: () => closed++ });

		await fireEvent.click(
			screen.getByRole("button", { name: "Cancel rebase preview" }),
		);

		expect(closed).toBe(1);
	});

	describe("the branch and the base in its header", () => {
		it.each<[string, RebaseBase]>([
			["feature/login", { kind: "branch", name: "release/2.0" }],
			["release/2.0", { kind: "branch", name: "release/2.0" }],
			["9959ac6", { kind: "commit", oid: BASE_OID }],
		])("draws %s as a ref chip", (name, base) => {
			new OpenRebaseEditor(host, { base });

			expect(screen.getByRole("button", { name })).toHaveClass(
				"rounded-full",
				"bg-chip-accent-bg",
				"font-mono",
			);
		});

		it.each<{ name: string; base: RebaseBase; copied: string }>([
			{
				name: "feature/login",
				base: { kind: "branch", name: "release/2.0" },
				copied: "feature/login",
			},
			{
				name: "release/2.0",
				base: { kind: "branch", name: "release/2.0" },
				copied: "release/2.0",
			},
			{
				name: "9959ac6",
				base: { kind: "commit", oid: BASE_OID },
				copied: BASE_OID,
			},
		])(
			"copies $copied when $name is pressed",
			async ({ name, base, copied }) => {
				new OpenRebaseEditor(host, { base });

				await fireEvent.click(screen.getByRole("button", { name }));

				await waitFor(() =>
					expect(toastsShown()).toEqual([
						{ message: `Copied ${name}`, kind: "success" },
					]),
				);
				expect(host.clipboard.text).toBe(copied);
			},
		);

		it("names the repository's root with nothing to copy", () => {
			new OpenRebaseEditor(host, { base: { kind: "root" } });

			expect(screen.getByText("root")).toHaveClass(
				"rounded-full",
				"bg-chip-accent-bg",
				"font-mono",
			);
			expect(screen.queryByRole("button", { name: "root" })).toBeNull();
		});
	});

	describe("a press on a row's SHA", () => {
		it("copies the full one", async () => {
			new OpenRebaseEditor(host);

			await fireEvent.click(screen.getByText("aaa111a"));

			await waitFor(() => expect(host.clipboard.text).toBe(LOGIN.oid));
		});

		it("leaves the cursor where it was", async () => {
			const editor = new OpenRebaseEditor(host);

			await fireEvent.click(screen.getByText("bbb222b"));

			expect(editor.row(0)).toHaveAttribute("aria-selected", "true");
			expect(editor.row(1)).toHaveAttribute("aria-selected", "false");
		});
	});

	describe("the plan's rows", () => {
		it("sit in the keyed list that lifts the focused one", () => {
			new OpenRebaseEditor(host);

			const editor = screen.getByTestId("rebase-editor");
			expect(editor).toHaveClass("keyed-list");
			expect(editor).toContainElement(
				screen.getByRole("listbox", { name: "Commits to rebase" }),
			);
		});

		it("are the options of a named listbox, each a tab stop", () => {
			const editor = new OpenRebaseEditor(host);

			const listed = within(
				screen.getByRole("listbox", { name: "Commits to rebase" }),
			).getAllByRole("option");

			expect(listed).toEqual(editor.rows);
			expect(listed.map((row) => row.getAttribute("tabindex"))).toEqual([
				"0",
				"0",
				"0",
			]);
		});

		it("mark the one the cursor is on as selected", async () => {
			const editor = new OpenRebaseEditor(host);

			await fireEvent.click(editor.row(1));

			expect(
				editor.rows.map((row) => row.getAttribute("aria-selected")),
			).toEqual(["false", "true", "false"]);
		});

		it("are described by their validation error, which the list does not own", async () => {
			const editor = new OpenRebaseEditor(host);
			await fireEvent.click(editor.row(2));

			await fireEvent.keyDown(editor.row(2), { key: "s" });

			expect(editor.row(2)).toHaveAccessibleDescription(
				"Cannot squash the first commit",
			);
			expect(
				screen.getByText("Cannot squash the first commit"),
			).toHaveAttribute("aria-hidden", "true");
		});

		it("take an action key pressed on the toolbar", async () => {
			const editor = new OpenRebaseEditor(host);

			await fireEvent.keyDown(screen.getByRole("button", { name: "Reset" }), {
				key: "s",
			});

			expect(editor.actions).toEqual(["squash", "pick", "pick"]);
		});

		it("take an action key typed as a capital", async () => {
			const editor = new OpenRebaseEditor(host);

			await fireEvent.keyDown(editor.row(0), { key: "S", shiftKey: true });

			expect(editor.actions).toEqual(["squash", "pick", "pick"]);
		});

		it("ignore an action key pressed outside the editor", async () => {
			const editor = new OpenRebaseEditor(host);

			await fireEvent.keyDown(document.body, { key: "s" });

			expect(editor.actions).toEqual(["pick", "pick", "pick"]);
		});

		it("ignore an action key pressed on a row's SHA", async () => {
			const editor = new OpenRebaseEditor(host);

			await fireEvent.keyDown(screen.getByText("ccc333c"), { key: "s" });

			expect(editor.actions).toEqual(["pick", "pick", "pick"]);
		});

		it.each([
			{ key: "p", held: { metaKey: true } },
			{ key: "s", held: { ctrlKey: true } },
		])(
			"leave $key pressed with $held to the app's shortcuts",
			async ({ key, held }) => {
				const editor = new OpenRebaseEditor(host);

				await fireEvent.keyDown(editor.row(0), { key, ...held });

				expect(editor.actions).toEqual(["pick", "pick", "pick"]);
				expect(editor.row(0)).toHaveAttribute("aria-selected", "true");
			},
		);

		it("keep the keys after a move, so the next press moves the same commit again", async () => {
			const editor = new OpenRebaseEditor(host);
			const down = { key: "ArrowDown", shiftKey: true };
			editor.row(0).focus();

			await fireEvent.keyDown(document.activeElement as Element, down);
			await fireEvent.keyDown(document.activeElement as Element, down);

			expect(editor.row(2)).toHaveTextContent(README.summary);
			expect(editor.row(2)).toHaveFocus();
		});
	});

	describe("a row's action button", () => {
		it("offers every action with the row's own checked, and each move", async () => {
			const editor = new OpenRebaseEditor(host);

			await editor.openActions(0);

			expect(host.contextMenu.groups()).toEqual([
				["Pick", "Reword", "Squash", "Drop"],
				["Move Up", "Move Down"],
			]);
			expect(
				["Pick", "Reword", "Squash", "Drop"].map((label) =>
					host.contextMenu.checked(label),
				),
			).toEqual([true, false, false, false]);
		});

		it("opens its menu under itself", async () => {
			stubLayout();
			const editor = new OpenRebaseEditor(host);
			const button = editor.actionButton(0);
			setLayout(button, { left: 40, top: 100, width: 60, height: 24 });

			await editor.openActions(0);

			expect(host.contextMenu.openedAt).toEqual({
				Logical: { x: 40, y: 124 },
			});
		});

		it.each([
			{ move: "Move Up", to: 0 },
			{ move: "Move Down", to: 2 },
		])("takes its commit along with $move", async ({ move, to }) => {
			const editor = new OpenRebaseEditor(host);
			editor.actionButton(1).focus();

			await editor.chooseAction(1, move);

			expect(editor.row(to)).toHaveTextContent(NULL_CHECK.summary);
			expect(editor.row(to)).toHaveFocus();
		});

		it.each([
			{ row: "newest", index: 0, move: "Move Up" },
			{ row: "oldest", index: 2, move: "Move Down" },
		])(
			"offers the $row commit no $move past the end",
			async ({ index, move }) => {
				const editor = new OpenRebaseEditor(host);

				await editor.openActions(index);

				expect(
					host.contextMenu
						.items()
						.filter(({ enabled }) => !enabled)
						.map(({ label }) => label),
				).toEqual([move]);
			},
		);

		it("shows the action chosen in its menu", async () => {
			const editor = new OpenRebaseEditor(host);

			await editor.chooseAction(0, "Drop");

			expect(editor.actionButton(0)).toHaveTextContent("Drop");
		});

		it("keeps Enter for itself", async () => {
			const editor = new OpenRebaseEditor(host);

			const unhandled = await fireEvent.keyDown(editor.actionButton(0), {
				key: "Enter",
			});

			expect(unhandled).toBe(true);
		});
	});

	describe("with another tab's editor mounted", () => {
		it("scrolls to its own row", async () => {
			new OpenRebaseEditor(host);
			const second = new OpenRebaseEditor(host);

			await fireEvent.keyDown(second.row(0), { key: "ArrowDown" });

			expect(scrolled.at(-1)).toBe(second.row(1));
		});

		it("changes its own plan alone", async () => {
			const first = new OpenRebaseEditor(host);
			const second = new OpenRebaseEditor(host);

			await fireEvent.keyDown(second.row(0), { key: "s" });

			expect(first.actions).toEqual(["pick", "pick", "pick"]);
			expect(second.actions).toEqual(["squash", "pick", "pick"]);
		});
	});

	describe("while git runs the plan", () => {
		it("ignores an action key on a row", async () => {
			const { editor } = await startHeldRebase(host);

			await fireEvent.keyDown(editor.row(0), { key: "d" });

			expect(editor.actions).toEqual(["pick", "pick", "pick"]);
		});

		it("offers neither the rows' actions nor Reset", async () => {
			const { editor } = await startHeldRebase(host);

			expect(editor.actionButton(0)).toBeDisabled();
			expect(editor.actionButton(1)).toBeDisabled();
			expect(editor.actionButton(2)).toBeDisabled();
			expect(screen.getByRole("button", { name: "Reset" })).toBeDisabled();
		});

		it("shows Start Rebase as busy under its own label", async () => {
			await startHeldRebase(host);

			const start = screen.getByRole("button", { name: "Start Rebase" });
			expect(start).toHaveAttribute("aria-busy", "true");
			expect(start).toBeEnabled();
		});

		it("opens no message editor on a row's Enter", async () => {
			const { editor } = await startHeldRebase(host);

			await fireEvent.keyDown(editor.row(0), { key: "Enter" });
			await repliesShown();

			expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
		});

		it("takes edits again once git answers", async () => {
			const { editor, answer } = await startHeldRebase(host);

			answer();
			await repliesShown();
			await fireEvent.keyDown(editor.row(0), { key: "d" });

			expect(editor.actions).toEqual(["drop", "pick", "pick"]);
		});
	});

	describe("find", () => {
		it.each([
			["i", "İ"],
			["\u0307s", "İS"],
			["stanbul", "STANBUL"],
		])(
			"marks %s where it stands in a subject that grows in lowercase",
			async (query, marked) => {
				new OpenRebaseEditor(host, {
					commits: [{ ...LOGIN, summary: "İSTANBUL" }],
				});

				await findInPlan(query);

				expect(screen.getByRole("mark").textContent).toBe(marked);
			},
		);

		it("brings a match that is alone back into view on Enter", async () => {
			new OpenRebaseEditor(host, {
				commits: [{ ...LOGIN, summary: "add the login" }],
			});
			const field = await findInPlan("login");
			const shown = scrolled.length;

			await fireEvent.keyDown(field, { key: "Enter" });

			expect(scrolled.slice(shown)).toEqual([screen.getByRole("mark")]);
		});

		it("counts the matching subjects from the newest", async () => {
			new OpenRebaseEditor(host);

			await findInPlan(":");

			expect(screen.getByText("1 of 3")).toBeVisible();
		});

		it("goes round to the last match and scrolls to it", async () => {
			const editor = new OpenRebaseEditor(host);
			const field = await findInPlan(":");

			await fireEvent.keyDown(field, { key: "Enter", shiftKey: true });

			const mark = within(planList()).getByRole("mark");
			expect(screen.getByText("3 of 3")).toBeVisible();
			expect(editor.row(2)).toContainElement(mark);
			expect(scrolled.at(-1)).toBe(mark);
		});

		it("finds a commit by its full SHA in either case", async () => {
			const editor = new OpenRebaseEditor(host);

			await findInPlan(NULL_CHECK.oid.toUpperCase());

			const mark = within(planList()).getByRole("mark");
			expect(screen.getByText("1 of 1")).toBeVisible();
			expect(mark).toHaveTextContent(NULL_CHECK.oid);
			expect(editor.row(1)).toContainElement(mark);
		});

		it("keeps its keys from the plan", async () => {
			const editor = new OpenRebaseEditor(host);
			await findInPlan(":");
			const next = screen.getByRole("button", { name: "Next match" });

			await fireEvent.keyDown(next, { key: "d" });
			await fireEvent.keyDown(next, { key: "ArrowDown", shiftKey: true });

			expect(editor.plan).toEqual([
				["pick", "docs: readme"],
				["pick", "fix: null check"],
				["pick", "feat: add login"],
			]);
		});

		it("leaves the cursor on the match once it closes", async () => {
			const editor = new OpenRebaseEditor(host);
			const field = await findInPlan("null check");

			await fireEvent.keyDown(field, { key: "Escape" });

			expect(editor.row(1)).toHaveAttribute("aria-selected", "true");
			expect(editor.row(1)).toHaveFocus();
		});
	});
});
