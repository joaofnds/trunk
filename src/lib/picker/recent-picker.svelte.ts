import { onMount, tick, untrack } from "svelte";
import type { FolderThere } from "../command-replies.js";
import { reportErrorToast } from "../error-report.js";
import { ListSearch } from "../list-search.svelte.js";
import { folderFailure } from "../machines/mac-standing.js";
import { MachineAnswers } from "../machines/machine-answers.svelte.js";
import type { MinuteClock } from "../minute-clock.svelte.js";
import { pathFromHome, repositoryName } from "../path.js";
import {
	completion,
	fieldItems,
	fieldPath,
	fieldValueFor,
	PATH_WANTED,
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
	folderShortcuts,
	nextHighlightedIdx,
	type PickerAction,
} from "./recent-picker-keys.js";
import { getRecentRepos, type RecentRepo } from "./recent-repos.js";

interface RecentPickerView {
	readonly showHidden: boolean;
	focusField(): void;
	revealHighlighted(): void;
	showFromTop(): void;
	toggleHidden(): void;
	pick(repo: RecentRepo): void;
	close(): void;
}

interface Answer {
	readonly named: string;
	readonly folder: FolderThere;
}

interface Drawn {
	readonly items: readonly PickerItem[];
	readonly highlighted: PickerChoice | undefined;
}

/** Construct during component initialisation. */
export class RecentPicker {
	readonly search = new ListSearch(() => this.view.showFromTop());
	readonly machines: MachineAnswers;
	#view = $state.raw<PickerView>({ kind: "all" });
	#recents = $state.raw<readonly ShownRepository[] | null>(null);
	#answer = $state.raw<Answer | undefined>();
	#lastDrawn: Drawn = { items: [], highlighted: undefined };
	#asking = 0;
	readonly #typedPath = $derived(
		this.#view.kind === "folder" ? fieldPath(this.search.text) : null,
	);
	readonly #typedFolder = $derived(this.#typedPath?.folder ?? null);
	/** Whether the folder the field names has not answered yet. The rows of the
	 *  last one stay on screen until it does, and choosing one does nothing. */
	readonly listing = $derived(
		this.#typedFolder !== null && this.#answer?.named !== this.#typedFolder,
	);
	readonly items = $derived.by(() =>
		this.listing ? this.#lastDrawn.items : this.#itemsShown(),
	);
	readonly choices = $derived(this.items.filter(isChoice));
	readonly highlighted = $derived.by(() =>
		this.listing
			? this.#lastDrawn.highlighted
			: this.choices[this.search.marked],
	);
	readonly labels = $derived(viewLabels(this.#view, this.#shownFolder()));
	readonly shortcuts = $derived(
		folderShortcuts(this.highlighted, this.#typedPath),
	);

	constructor(
		clock: MinuteClock,
		private readonly view: RecentPickerView,
	) {
		this.machines = new MachineAnswers(clock);
		$effect(() => this.#followField());
		$effect(() => this.#startPastTheWayUp());
		$effect(() => {
			this.#lastDrawn = { items: this.items, highlighted: this.highlighted };
		});
		$effect(() => {
			this.search.marked = clampHighlightedIdx(this.search.marked, {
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

	get failure(): string | null {
		return folderFailure(this.#listed);
	}

	get completes(): boolean {
		return completesTo(this.highlighted);
	}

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
		this.search.marked = this.choices.indexOf(item);
	}

	choose(item: PickerChoice): void {
		if (this.listing) return;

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
				if (this.highlighted) this.choose(this.highlighted);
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

	/** What the folder the field names answered. */
	get #listed(): FolderThere | undefined {
		return this.listing ? undefined : this.#answer?.folder;
	}

	#itemsShown(): PickerItem[] {
		const view = this.#view;
		switch (view.kind) {
			case "all":
				return recentItems(
					this.search.text,
					this.#recents ?? [],
					this.machines.macs,
				);
			case "machine":
				return machineItems(
					{ query: this.search.text, machine: view.machine },
					this.machines.recentOf(view.machine),
				);
			case "folder":
				return this.#typedPath && this.#answer
					? fieldItems(
							this.#typedPath,
							this.#answer.folder,
							this.view.showHidden,
						)
					: [PATH_WANTED];
		}
	}

	#shownFolder(): string {
		const view = this.#view;
		if (view.kind !== "folder") return "";

		const path =
			this.#listed?.kind === "listed"
				? this.#listed.path
				: (this.#typedFolder ?? "~");

		return shownPath({ path, home: this.machines.homeOf(view.machine) });
	}

	#go(to: PickerView, value = ""): void {
		this.#asking += 1;
		this.#answer = undefined;
		this.#view = to;
		this.search.text = value;

		void tick().then(() => this.view.focusField());
	}

	#followField(): void {
		const view = this.#view;
		if (view.kind !== "folder") return;

		const named = this.#typedFolder;
		untrack(() => {
			this.#asking += 1;
			if (named === null) this.#answer = undefined;
			else if (this.listing) void this.#list(view.machine, { named });
		});
	}

	async #list(
		machine: string,
		{ named }: { readonly named: string },
	): Promise<void> {
		const asking = this.#asking;
		const folder = await this.machines.listFolder(machine, { named });
		if (asking !== this.#asking) return;

		this.#answer = { named, folder };
		if (folder.kind === "not_connected") this.machines.lost(machine);
	}

	#enter(path: string): void {
		if (this.#view.kind !== "folder") return;

		const home = this.machines.homeOf(this.#view.machine);
		this.search.text = fieldValueFor({ path, home });
	}

	#complete(): void {
		const target = this.highlighted;
		if (this.#view.kind !== "folder" || this.listing) return;

		if (!completesTo(target)) return;

		const home = this.machines.homeOf(this.#view.machine);
		this.search.text = completion(this.search.text, target.entry, { home });
	}

	#pickThere(name: string): void {
		this.view.pick({ name: repositoryName(name), path: name });
	}

	#moveHighlight(direction: "up" | "down"): void {
		this.search.marked = nextHighlightedIdx(direction, {
			current: this.search.marked,
			length: this.choices.length,
		});
		this.view.revealHighlighted();
	}

	#startPastTheWayUp(): void {
		if (this.#view.kind !== "folder") return;

		this.search.marked = Math.max(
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
