import { fireEvent, screen, within } from "@testing-library/svelte";
import {
	afterEach,
	beforeEach,
	describe,
	expect,
	it,
	onTestFinished,
} from "vitest";
import {
	installDomPolyfills,
	restoreDomPolyfills,
} from "../../../tests/app/harness/dom.js";
import {
	OpenRebaseEditor,
	README,
} from "../../__tests__/helpers/rebase-editor.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import type { RebaseTodoAction } from "../../lib/command-arguments.js";

const NOTHING_CHANGED = [
	["pick", "docs: readme"],
	["pick", "fix: null check"],
	["pick", "feat: add login"],
];

let host: RepositoryReadHost;

beforeEach(() => {
	installDomPolyfills();
	host = RepositoryReadHost.untilTestEnds();
});

afterEach(restoreDomPolyfills);

function summaryField(): HTMLElement {
	return within(screen.getByRole("dialog")).getByRole("textbox", {
		name: "Summary",
	});
}

async function update(): Promise<void> {
	await fireEvent.click(screen.getByRole("button", { name: "Update Message" }));
}

describe("RebaseEditor message editor", () => {
	it("opens when Reword is chosen for a commit", async () => {
		const editor = new OpenRebaseEditor(host);

		await editor.chooseAction(0, "Reword");

		expect(
			await screen.findByRole("dialog", { name: "Reword commit message" }),
		).toBeVisible();
	});

	it("is a dialog named by its title", async () => {
		const editor = new OpenRebaseEditor(host);

		await editor.editMessage(0);

		const dialog = screen.getByRole("dialog", {
			name: "Reword commit message",
		});
		expect(dialog.tagName).toBe("DIALOG");
		expect(dialog).toHaveAttribute("open");
	});

	it("belongs to the editor, not to the list of commits", async () => {
		const editor = new OpenRebaseEditor(host);

		const dialog = await editor.editMessage(0);

		expect(dialog.id).not.toBe("");
		expect(
			editor.container
				.querySelector(".rebase-editor")
				?.getAttribute("aria-owns"),
		).toBe(dialog.id);
	});

	it("sets the message in the text font", async () => {
		const editor = new OpenRebaseEditor(host);

		await editor.editMessage(0);

		expect(summaryField()).toHaveClass("font-prose");
	});

	describe("as it opens", () => {
		it("takes the focus in the summary with all of its text selected", async () => {
			const editor = new OpenRebaseEditor(host);
			await editor.editMessage(0);

			editor.clock.drawFrame();

			expect(summaryField()).toHaveFocus();
			expect(summaryField()).toHaveSelection("docs: readme");
		});
	});

	describe("with the focus on its Update button", () => {
		it.each([
			{ name: "s", init: { key: "s" } },
			{ name: "Shift+ArrowDown", init: { key: "ArrowDown", shiftKey: true } },
		])("keeps $name from the plan", async ({ init }) => {
			const editor = new OpenRebaseEditor(host);
			await editor.editMessage(0);

			await fireEvent.keyDown(
				screen.getByRole("button", { name: "Update Message" }),
				init,
			);

			expect(editor.plan).toEqual(NOTHING_CHANGED);
			expect(screen.getByRole("dialog")).toBeInTheDocument();
		});

		it("cancels only the message edit on Escape", async () => {
			let closed = 0;
			const editor = new OpenRebaseEditor(host, { onclose: () => closed++ });
			await editor.editMessage(0);

			await fireEvent.keyDown(
				screen.getByRole("button", { name: "Update Message" }),
				{ key: "Escape" },
			);

			expect(screen.queryByRole("dialog")).toBeNull();
			expect(editor.plan).toEqual(NOTHING_CHANGED);
			expect(closed).toBe(0);
		});

		it.each(["s", "Escape"])(
			"keeps %s from the window's shortcuts",
			async (key) => {
				const editor = new OpenRebaseEditor(host);
				await editor.editMessage(0);
				const reached: string[] = [];
				const record = (event: KeyboardEvent) => reached.push(event.key);
				window.addEventListener("keydown", record);
				onTestFinished(() => window.removeEventListener("keydown", record));

				await fireEvent.keyDown(
					screen.getByRole("button", { name: "Update Message" }),
					{ key },
				);

				expect(reached).toEqual([]);
			},
		);
	});

	it.each(["Cancel", "Update Message"])(
		"gives the keys back to the plan once %s closes it",
		async (name) => {
			const editor = new OpenRebaseEditor(host);
			editor.row(0).focus();
			await fireEvent.keyDown(editor.row(0), { key: "Enter" });
			const button = await screen.findByRole("button", { name });
			button.focus();

			await fireEvent.click(button);
			await fireEvent.keyDown(document.activeElement as Element, { key: "d" });

			expect(editor.actions).toEqual(["drop", "pick", "pick"]);
		},
	);

	it("stays open on an Escape an input method takes", async () => {
		const editor = new OpenRebaseEditor(host);
		await editor.editMessage(0);

		await fireEvent.keyDown(summaryField(), {
			key: "Escape",
			isComposing: true,
		});

		expect(screen.getByRole("dialog")).toBeVisible();
	});

	it("leaves a pick a pick once cancelled", async () => {
		const editor = new OpenRebaseEditor(host);
		await editor.editMessage(0);

		await fireEvent.click(screen.getByRole("button", { name: "Cancel" }));

		expect(editor.plan).toEqual(NOTHING_CHANGED);
	});

	it("holds the rebase until it is updated or cancelled", async () => {
		const editor = new OpenRebaseEditor(host);
		const start = screen.getByRole("button", { name: "Start Rebase" });

		await editor.editMessage(0);
		const whileOpen = start.hasAttribute("disabled");
		await fireEvent.click(screen.getByRole("button", { name: "Cancel" }));

		expect(whileOpen).toBe(true);
		expect(start).toBeEnabled();
	});

	it("closes once its commit is dropped", async () => {
		const editor = new OpenRebaseEditor(host);
		await editor.editMessage(0);

		await editor.chooseAction(0, "Drop");

		expect(screen.queryByRole("dialog")).toBeNull();
		expect(editor.actions).toEqual(["drop", "pick", "pick"]);
	});

	it("closes when the plan is reset", async () => {
		const editor = new OpenRebaseEditor(host);
		await editor.chooseAction(0, "Squash");

		await fireEvent.click(screen.getByRole("button", { name: "Reset" }));

		expect(screen.queryByRole("dialog")).toBeNull();
		expect(editor.plan).toEqual(NOTHING_CHANGED);
	});

	it("cannot be left without a summary", async () => {
		const editor = new OpenRebaseEditor(host);
		await editor.editMessage(0);

		await fireEvent.input(summaryField(), { target: { value: "  " } });

		expect(
			screen.getByRole("button", { name: "Update Message" }),
		).toBeDisabled();
	});

	describe("for a squash", () => {
		it("opens on the messages of every commit it folds together", async () => {
			const editor = new OpenRebaseEditor(host);
			await editor.chooseAction(1, "Squash");

			await editor.chooseAction(0, "Squash");

			expect(summaryField()).toHaveValue("feat: add login");
			expect(screen.getByRole("textbox", { name: "Description" })).toHaveValue(
				"Wrapped\nbody\n\nfix: null check\n\nWrapped\nbody\n\ndocs: readme\n\nWrapped\nbody",
			);
		});

		it("gives way to the commit's own subject once it is a pick again", async () => {
			const editor = new OpenRebaseEditor(host);
			await editor.chooseAction(0, "Squash");
			await fireEvent.input(summaryField(), {
				target: { value: "Both at once" },
			});
			await update();

			await editor.chooseAction(0, "Pick");

			expect(editor.plan).toEqual(NOTHING_CHANGED);
		});
	});

	describe("once updated", () => {
		let editor: OpenRebaseEditor;
		let started: readonly RebaseTodoAction[];

		beforeEach(() => {
			started = [];
			editor = new OpenRebaseEditor(host, {
				onstart: async (steps) => {
					started = steps;
				},
			});
		});

		async function startedNewest(): Promise<RebaseTodoAction | undefined> {
			await editor.start();
			await repliesShown();

			return started.find(({ oid }) => oid === README.oid);
		}

		it("leaves a pick a pick when nothing changed", async () => {
			await editor.editMessage(0);
			await update();

			expect(await startedNewest()).toMatchObject({
				action: "pick",
				newMessage: null,
			});
		});

		it.each([
			{ chosen: "Reword", action: "reword" },
			{ chosen: "Squash", action: "squash" },
		])(
			"leaves git its own message for a $action when nothing changed",
			async ({ chosen, action }) => {
				await editor.chooseAction(0, chosen);
				await editor.editMessage(0);
				await update();

				expect(await startedNewest()).toMatchObject({
					action,
					newMessage: null,
				});
			},
		);

		it("leaves a pick a pick when only trailing whitespace changed", async () => {
			await editor.editMessage(0);
			await fireEvent.input(summaryField(), {
				target: { value: `${README.summary}  ` },
			});
			await update();

			expect(await startedNewest()).toMatchObject({
				action: "pick",
				newMessage: null,
			});
		});

		it("rewords a pick whose summary changed", async () => {
			await editor.editMessage(0);
			await fireEvent.input(summaryField(), {
				target: { value: "docs: the readme" },
			});
			await update();

			expect(await startedNewest()).toMatchObject({
				action: "reword",
				newMessage: "docs: the readme\n\nWrapped\nbody",
			});
		});
	});
});
