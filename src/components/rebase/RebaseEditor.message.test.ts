import { fireEvent, screen, within } from "@testing-library/svelte";
import {
	afterEach,
	beforeEach,
	describe,
	expect,
	it,
	onTestFinished,
	vi,
} from "vitest";
import {
	installDomPolyfills,
	restoreDomPolyfills,
} from "../../../tests/app/harness/dom.js";
import {
	LOGIN,
	NULL_CHECK,
	OpenRebaseEditor,
	README,
} from "../../__tests__/helpers/rebase-editor.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { errorsShown } from "../../__tests__/helpers/shown-toasts.js";
import type { RebaseStep } from "../../lib/rebase/rebase-preview.svelte.js";

const NOTHING_CHANGED = [
	["pick", "docs: readme"],
	["pick", "fix: null check"],
	["pick", "feat: add login"],
];

let host: RepositoryReadHost;

beforeEach(() => {
	installDomPolyfills();
	host = RepositoryReadHost.untilTestEnds();
	host.answers("get_commit_detail", ({ oid }) => {
		const summary = [LOGIN, NULL_CHECK, README].find(
			(commit) => commit.oid === oid,
		)?.summary;

		return {
			summary,
			body: "Wrapped\nbody",
			message: `${summary}\n\nWrapped\nbody\n`,
		};
	});
});

afterEach(restoreDomPolyfills);

function summaryField(): HTMLElement {
	return within(screen.getByRole("dialog")).getByPlaceholderText(
		"Summary (required)",
	);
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
		beforeEach(() => {
			vi.useFakeTimers({
				toFake: ["requestAnimationFrame", "cancelAnimationFrame"],
			});
		});

		afterEach(() => {
			vi.useRealTimers();
		});

		it("takes the focus in the summary with all of its text selected", async () => {
			const editor = new OpenRebaseEditor(host);
			await editor.editMessage(0);

			vi.advanceTimersToNextFrame();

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

			expect(editor.plan).toEqual([
				["reword", "docs: readme"],
				["pick", "fix: null check"],
				["pick", "feat: add login"],
			]);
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

	it("leaves a pick a pick once cancelled", async () => {
		const editor = new OpenRebaseEditor(host);
		await editor.editMessage(0);

		await fireEvent.click(screen.getByRole("button", { name: "Cancel" }));

		expect(editor.plan).toEqual(NOTHING_CHANGED);
	});

	it("stays closed for a commit dropped while its message was read", async () => {
		const reading = host.holdNextReply("get_commit_detail");
		const editor = new OpenRebaseEditor(host);
		await fireEvent.dblClick(editor.row(0));
		await editor.chooseAction(0, "Drop");

		reading.release({ summary: README.summary, body: null });
		await repliesShown();

		expect(editor.actions).toEqual(["drop", "pick", "pick"]);
		expect(screen.queryByRole("dialog")).toBeNull();
	});

	it("stays closed and says why when a commit's message cannot be read", async () => {
		host.refuses("get_commit_detail", {
			code: "io_error",
			message: "disk not ready",
		});
		const editor = new OpenRebaseEditor(host);

		await fireEvent.dblClick(editor.row(0));
		await repliesShown();

		expect(screen.queryByRole("dialog")).toBeNull();
		expect(errorsShown()).toEqual(["disk not ready"]);
		expect(editor.plan).toEqual(NOTHING_CHANGED);
	});

	it("stays closed once git runs the plan", async () => {
		const reading = host.holdNextReply("get_commit_detail");
		const editor = new OpenRebaseEditor(host, {
			onstart: () => new Promise(() => {}),
		});
		await fireEvent.dblClick(editor.row(0));
		await editor.start();

		reading.release({ summary: README.summary, body: null });
		await repliesShown();

		expect(editor.plan).toEqual(NOTHING_CHANGED);
		expect(screen.queryByRole("dialog")).toBeNull();
	});

	it("leaves a commit dropped while it was open dropped once cancelled", async () => {
		const editor = new OpenRebaseEditor(host);
		await editor.editMessage(0);
		await editor.chooseAction(0, "Drop");

		await fireEvent.click(screen.getByRole("button", { name: "Cancel" }));

		expect(editor.actions).toEqual(["drop", "pick", "pick"]);
	});

	describe("once updated", () => {
		let editor: OpenRebaseEditor;
		let started: readonly RebaseStep[];

		beforeEach(() => {
			started = [];
			editor = new OpenRebaseEditor(host, {
				onstart: async (steps) => {
					started = steps;
				},
			});
		});

		async function startedNewest(): Promise<RebaseStep | undefined> {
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
