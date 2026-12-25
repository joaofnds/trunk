import {
	fireEvent,
	render,
	screen,
	waitFor,
	within,
} from "@testing-library/svelte";
import { tick } from "svelte";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import RebaseEditor from "../../components/rebase/RebaseEditor.svelte";
import type { RebaseTodoAction } from "../../lib/command-arguments.js";
import type { RebaseTodoItem } from "../../lib/command-replies.js";
import type { RebaseBase } from "../../lib/rebase/rebase-preview.svelte.js";
import { clockContext } from "./clock-context.js";
import type { RepositoryReadHost } from "./repository-read-host.js";

/** The commits being rebased, oldest first, as the backend lists them. */
export const LOGIN = {
	oid: "aaa111aaa111aaa1aaa111aaa111aaa1aaa111aa",
	short_oid: "aaa111a",
	summary: "feat: add login",
	body: "Wrapped\nbody",
	author_name: "Test Author",
	author_timestamp: 1700000000,
} as const satisfies RebaseTodoItem;
export const NULL_CHECK = {
	oid: "bbb222bbb222bbb2bbb222bbb222bbb2bbb222bb",
	short_oid: "bbb222b",
	summary: "fix: null check",
	body: "Wrapped\nbody",
	author_name: "Test Author",
	author_timestamp: 1700000100,
} as const satisfies RebaseTodoItem;
export const README = {
	oid: "ccc333ccc333ccc3ccc333ccc333ccc3ccc333cc",
	short_oid: "ccc333c",
	summary: "docs: readme",
	body: "Wrapped\nbody",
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

	/** The action each row takes, as its action button names it. */
	get actions(): readonly string[] {
		return this.rows.map((_, index) =>
			String(this.actionButton(index).textContent).trim().toLowerCase(),
		);
	}

	/** What each row does to which commit, by its subject. */
	get plan(): readonly (readonly [string, string])[] {
		const actions = this.actions;

		return this.rows.map((row, index) => [
			actions[index],
			String(row.querySelector(".rebase-cell-message")?.textContent).trim(),
		]);
	}

	actionButton(index: number): HTMLElement {
		return within(this.row(index)).getByRole("button", {
			name: /^Action for /,
		});
	}

	/** Picks `label` from the menu of a row's action button. */
	async chooseAction(index: number, label: string): Promise<void> {
		await fireEvent.click(this.actionButton(index));
		await this.#pick(label);
	}

	/** Picks `label` from the menu of the column headers. */
	async chooseColumn(label: string): Promise<void> {
		await fireEvent.contextMenu(screen.getByText("Author"));
		await this.#pick(label);
	}

	/** Opens the message of a row's commit and answers the dialog it is edited in. */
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
