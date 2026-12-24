import { onMount, tick, untrack } from "svelte";
import type { FolderThere } from "../command-replies.js";
import { reportErrorToast } from "../error-report.js";
import { folderFailure } from "../machines/mac-standing.js";
import { MachineAnswers } from "../machines/machine-answers.svelte.js";
import type { MinuteClock } from "../minute-clock.svelte.js";
import { pathFromHome, repositoryName } from "../path.js";
import {
	completion,
	fieldItems,
	fieldPath,
	fieldValueFor,
	shownPath,
} from "./recent-picker-folder.js";
import {
	isChoice,
	machineItems,
	type PickerChoice,
	type PickerItem,
	type PickerView,
	recentItems,
	type ShownRepository,
	viewLabels,
} from "./recent-picker-items.js";
import {
	clampHighlightedIdx,
	completesTo,
	folderKeys,
	nextHighlightedIdx,
	type PickerAction,
} from "./recent-picker-keys.js";
import { getRecentRepos, type RecentRepo } from "./recent-repos.js";

interface RecentPickerView {
	/** Whether a Mac's hidden folders are listed. */
	readonly showHidden: boolean;
	focusField(): void;
	revealHighlighted(): void;
	toggleHidden(): void;
	pick(repo: RecentRepo): void;
	close(): void;
}

/** The recent repositories to open one of, here and on the user's other Macs,
 *  whose folders it browses too. Construct during component initialisation. */
export class RecentPicker {
	/** What the field holds: a search, or the path of a folder on a Mac. */
	query = $state("");
	/** Which of the choices the keys act on. */
	highlighted = $state(0);
	readonly machines: MachineAnswers;
	#view = $state.raw<PickerView>({ kind: "all" });
	#recents = $state.raw<readonly ShownRepository[] | null>(null);
	/** The folder on show while browsing a Mac, `undefined` until it answers. */
	#folder = $state.raw<FolderThere | undefined>();
	/** Which folder the answer now arriving was asked for. */
	#asking = 0;
	readonly #typedPath = $derived(
		this.#view.kind === "folder" ? fieldPath(this.query) : null,
	);
	readonly #typedFolder = $derived(this.#typedPath?.folder ?? null);
	readonly items = $derived.by(() => this.#itemsShown());
	readonly choices = $derived(this.items.filter(isChoice));
	readonly labels = $derived(viewLabels(this.#view, this.#shownFolder()));
	readonly keys = $derived(
		folderKeys(this.choices[this.highlighted], this.#typedPath),
	);

	constructor(
		clock: MinuteClock,
		private readonly view: RecentPickerView,
	) {
		this.machines = new MachineAnswers(clock);
		$effect(() => this.#followField());
		$effect(() => this.#startPastTheWayUp());
		$effect(() => {
			this.highlighted = clampHighlightedIdx(this.highlighted, {
				length: this.choices.length,
			});
		});
		onMount(() => {
			void this.machines.askAll();
			void this.#readRecents();
		});
	}

	get shown(): PickerView {
		return this.#view;
	}

	get loading(): boolean {
		return this.#recents === null;
	}

	get noRecents(): boolean {
		return this.#recents?.length === 0;
	}

	/** Why the Mac could not list the folder being browsed. */
	get failure(): string | null {
		return this.#view.kind === "folder" ? folderFailure(this.#folder) : null;
	}

	/** Whether Tab has a highlighted subfolder to complete the field to. */
	get completes(): boolean {
		return completesTo(this.choices[this.highlighted]);
	}

	/** Goes from a Mac's folders to the Mac, from a Mac to every repository, and
	 *  from there out of the picker. */
	back(): void {
		const view = this.#view;
		switch (view.kind) {
			case "folder":
				this.#go({ kind: "machine", machine: view.machine });
				return;
			case "machine":
				this.#go({ kind: "all" });
				return;
			case "all":
				this.view.close();
		}
	}

	highlight(item: PickerChoice): void {
		this.highlighted = this.choices.indexOf(item);
	}

	choose(item: PickerChoice): void {
		switch (item.kind) {
			case "repository":
				this.view.pick(item.repo);
				return;
			case "mac": {
				const { sharing, reconnects } = this.machines.standingOf(item.mac);
				if (sharing) this.#go({ kind: "machine", machine: item.mac.name });
				else if (reconnects) void this.machines.reconnect(item.mac.name);
				return;
			}
			case "browse":
				this.#go({ kind: "folder", machine: item.machine }, "~/");
				return;
			case "here":
				this.#pickThere(item.name);
				return;
			case "up":
				this.#enter(item.path);
				return;
			case "entry":
				if (item.entry.repository) this.#pickThere(item.entry.name);
				else this.#enter(item.entry.path);
		}
	}

	act({ kind }: PickerAction): void {
		switch (kind) {
			case "highlight-down":
				this.#moveHighlight("down");
				return;
			case "highlight-up":
				this.#moveHighlight("up");
				return;
			case "pick": {
				const target = this.choices[this.highlighted];
				if (target) this.choose(target);
				return;
			}
			case "close":
				this.view.close();
				return;
			case "back":
				this.back();
				return;
			case "complete":
				this.#complete();
				return;
			case "toggle-hidden":
				if (this.#view.kind === "folder") this.view.toggleHidden();
				return;
			case "ignore":
				return;
		}
	}

	async #readRecents(): Promise<void> {
		try {
			this.#recents = await shownRecents();
		} catch (e) {
			this.#recents = [];
			reportErrorToast(e, "Could not load the recent repositories");
		}

		await tick();
		this.view.focusField();
	}

	#itemsShown(): PickerItem[] {
		const view = this.#view;
		switch (view.kind) {
			case "all":
				return recentItems(this.query, this.#recents ?? [], this.machines.macs);
			case "machine":
				return machineItems(
					{ query: this.query, machine: view.machine },
					this.machines.recentOf(view.machine),
				);
			case "folder":
				return fieldItems(this.#typedPath, this.#folder, this.view.showHidden);
		}
	}

	#shownFolder(): string {
		const view = this.#view;
		if (view.kind !== "folder") return "";

		const path =
			this.#folder?.kind === "listed"
				? this.#folder.path
				: (this.#typedFolder ?? "~");
		return shownPath({ path, home: this.machines.homeOf(view.machine) });
	}

	#go(to: PickerView, value = ""): void {
		this.#forgetFolder();
		this.#view = to;
		this.query = value;
		this.highlighted = 0;

		void tick().then(() => this.view.focusField());
	}

	/** Lists the folder the field names while a Mac is browsed. */
	#followField(): void {
		const view = this.#view;
		if (view.kind !== "folder") return;

		const named = this.#typedFolder;
		untrack(() => {
			this.#forgetFolder();
			if (named !== null) void this.#list(view.machine, { named });
		});
	}

	/** Drops the folder on show, and any answer still coming for one. */
	#forgetFolder(): void {
		this.#asking += 1;
		this.#folder = undefined;
	}

	async #list(
		machine: string,
		{ named }: { readonly named: string },
	): Promise<void> {
		const asking = this.#asking;
		const folder = await this.machines.listFolder(machine, { named });
		if (asking !== this.#asking) return;

		this.#folder = folder;
		if (folder.kind === "not_connected") this.machines.lost(machine);
	}

	/** Goes into the folder at `path` on the Mac being browsed. */
	#enter(path: string): void {
		if (this.#view.kind !== "folder") return;

		const home = this.machines.homeOf(this.#view.machine);
		this.query = fieldValueFor({ path, home });
	}

	#complete(): void {
		const target = this.choices[this.highlighted];
		if (this.#view.kind !== "folder" || !completesTo(target)) return;

		const home = this.machines.homeOf(this.#view.machine);
		this.query = completion(this.query, target.entry, { home });
	}

	#pickThere(name: string): void {
		this.view.pick({ name: repositoryName(name), path: name });
	}

	#moveHighlight(direction: "up" | "down"): void {
		this.highlighted = nextHighlightedIdx(direction, {
			current: this.highlighted,
			length: this.choices.length,
		});
		this.view.revealHighlighted();
	}

	/** Among a Mac's folders the highlight starts past the way up, on what Tab
	 *  and Return go into. */
	#startPastTheWayUp(): void {
		if (this.#view.kind !== "folder") return;

		this.highlighted = Math.max(
			0,
			this.choices.findIndex(({ kind }) => kind !== "up"),
		);
	}
}

async function shownRecents(): Promise<ShownRepository[]> {
	const repos = await getRecentRepos();

	return Promise.all(
		repos.map(async (repo) => ({
			repo,
			name: repo.name,
			path: await pathFromHome(repo.path),
		})),
	);
}
