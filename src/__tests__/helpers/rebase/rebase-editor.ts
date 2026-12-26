import {
	fireEvent,
	render,
	screen,
	waitFor,
	within,
} from "@testing-library/svelte";
import { tick } from "svelte";
import { FakeScheduler } from "../../../../tests/app/fakes/scheduler.js";
import RebaseEditor from "../../../components/rebase/RebaseEditor.svelte";
import type { RebaseTodoAction } from "../../../lib/command-arguments.js";
import type { RebaseTodoItem } from "../../../lib/command-replies.js";
import type { RebaseBase } from "../../../lib/rebase/rebase-preview.svelte.js";
import { clockContext } from "../clock-context.js";
import { repliesShown } from "../replies-shown.js";
import type { RepositoryReadHost } from "../repository-read-host.js";
import { textOf } from "../shown-text.js";

export const LOGIN = {
	oid: "aaa111aaa111aaa1aaa111aaa111aaa1aaa111aa",
	short_oid: "aaa111a",
	summary: "feat: add login",
	message: "feat: add login\n\nWrapped\nbody\n",
	author_name: "Test Author",
	author_timestamp: 1700000000,
} as const satisfies RebaseTodoItem;
export const NULL_CHECK = {
	oid: "bbb222bbb222bbb2bbb222bbb222bbb2bbb222bb",
	short_oid: "bbb222b",
	summary: "fix: null check",
	message: "fix: null check\n\nWrapped\nbody\n",
	author_name: "Test Author",
	author_timestamp: 1700000100,
} as const satisfies RebaseTodoItem;
export const README = {
	oid: "ccc333ccc333ccc3ccc333ccc333ccc3ccc333cc",
	short_oid: "ccc333c",
	summary: "docs: readme",
	message: "docs: readme\n\nWrapped\nbody\n",
	author_name: "Test Author",
	author_timestamp: 1700000200,
} as const satisfies RebaseTodoItem;

interface EditorOptions {
	readonly commits?: readonly RebaseTodoItem[];
	readonly base?: RebaseBase;
	readonly startedAt?: number;
	readonly onclose?: () => void;
	readonly onstart?: (steps: readonly RebaseTodoAction[]) => Promise<void>;
}

/** The interactive rebase of `feature/login`, used the way a user does. Row 0 is
 *  the newest commit. */
export class OpenRebaseEditor {
	readonly #host: RepositoryReadHost;
	readonly clock: FakeScheduler;
	readonly container: HTMLElement;

	constructor(
		host: RepositoryReadHost,
		{
			commits = [LOGIN, NULL_CHECK, README],
			base = { kind: "branch", name: "main" },
			startedAt,
			onclose = () => {},
			onstart = () => Promise.resolve(),
		}: EditorOptions = {},
	) {
		this.#host = host;
		this.clock = new FakeScheduler(startedAt);
		this.container = render(RebaseEditor, {
			props: {
				commits: Array.from(commits),
				branchName: "feature/login",
				base,
				onclose,
				onstart,
				onfocuschange: () => {},
			},
			context: clockContext(this.clock),
		}).container;
	}

	get rows(): readonly HTMLElement[] {
		return Array.from(
			this.container.querySelectorAll<HTMLElement>("[data-rebase-row]"),
		);
	}

	row(index: number): HTMLElement {
		const row = this.rows[index];
		if (!row) throw new Error(`The plan has no row ${index}`);

		return row;
	}

	get actions(): readonly string[] {
		return this.rows.map((_, index) =>
			String(this.actionButton(index).textContent).trim().toLowerCase(),
		);
	}

	get plan(): readonly (readonly [string, string])[] {
		const actions = this.actions;

		return this.rows.map((row, index) => [
			actions[index],
			textOf(within(row).getByTestId("rebase-message")),
		]);
	}

	actionButton(index: number): HTMLElement {
		return within(this.row(index)).getByRole("button", {
			name: /^Action for /,
		});
	}

	async openActions(index: number): Promise<void> {
		await fireEvent.click(this.actionButton(index));
		await repliesShown();
	}

	async chooseAction(index: number, label: string): Promise<void> {
		await fireEvent.click(this.actionButton(index));
		await this.#pick(label);
	}

	async chooseColumn(label: string): Promise<void> {
		await fireEvent.contextMenu(screen.getByText("Author"));
		await this.#pick(label);
	}

	async editMessage(index: number): Promise<HTMLElement> {
		await fireEvent.dblClick(this.row(index));

		return screen.findByRole("dialog");
	}

	async start(): Promise<void> {
		await fireEvent.click(screen.getByRole("button", { name: "Start Rebase" }));
	}

	async #pick(label: string): Promise<void> {
		const menu = this.#host.contextMenu;
		await waitFor(() => {
			if (!menu.offers(label)) throw new Error(`The menu offers no "${label}"`);
		});
		menu.choose(label);
		await tick();
	}
}
