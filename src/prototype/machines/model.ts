// What each Machines surface lists, as one flat run of items, so the keys
// move through it the way they move through the recent picker.

import {
	type Entry,
	FOLDERS,
	LOCAL_RECENTS,
	MACHINES,
	REPOSITORIES,
	type Repository,
	type Worktree,
} from "./mock.js";

export type WorktreeLayout = "nested" | "folded" | "newest-first";
export type Detail = "path" | "branch" | "both";
export type MacsAt = "below" | "above";

export interface Composition {
	worktrees: WorktreeLayout;
	detail: Detail;
	macsAt: MacsAt;
	showHidden: boolean;
}

export type Item =
	| { kind: "section"; label: string }
	| { kind: "local"; name: string; path: string }
	| { kind: "machine"; machine: string }
	| {
			kind: "repo";
			machine: string;
			repo: Repository;
			unfolded: boolean;
	  }
	| {
			kind: "worktree";
			machine: string;
			repo: Repository;
			worktree: Worktree;
			indented: boolean;
	  }
	| { kind: "browse"; machine: string }
	| { kind: "up"; machine: string; path: string }
	| { kind: "folder"; machine: string; path: string; entry: Entry };

export type View =
	| { kind: "all" }
	| { kind: "machine"; machine: string }
	| { kind: "browse"; machine: string; path: string };

function matches(name: string, query: string): boolean {
	return name.toLowerCase().includes(query.trim().toLowerCase());
}

/** Everything the picker lists before a Mac is chosen. */
export function allItems(query: string, composition: Composition): Item[] {
	const locals: Item[] = LOCAL_RECENTS.filter((r) =>
		matches(r.name, query),
	).map((r) => ({
		kind: "local",
		...r,
	}));
	const macs: Item[] = MACHINES.filter((m) => matches(m, query)).map(
		(machine) => ({
			kind: "machine",
			machine,
		}),
	);
	const recent: Item[] = locals.length
		? [{ kind: "section", label: "Recent" }, ...locals]
		: [];
	const machines: Item[] = macs.length
		? [{ kind: "section", label: "Machines" }, ...macs]
		: [];

	return composition.macsAt === "above"
		? [...machines, ...recent]
		: [...recent, ...machines];
}

/** A sharing Mac's recent repositories and their worktrees, laid out as composed. */
export function machineItems(
	machine: string,
	query: string,
	composition: Composition,
	unfolded: ReadonlySet<string>,
): Item[] {
	const repos = (REPOSITORIES[machine] ?? []).filter(
		(repo) =>
			matches(repo.name, query) ||
			repo.worktrees.some((w) => matches(w.branch, query)),
	);
	const items: Item[] = [];

	if (composition.worktrees === "newest-first") {
		const worktrees = repos
			.flatMap((repo) => repo.worktrees.map((worktree) => ({ repo, worktree })))
			.filter(
				({ worktree }) => matches(worktree.branch, query) || query === "",
			);
		if (worktrees.length) {
			items.push({ kind: "section", label: "Agent worktrees, newest first" });
			for (const { repo, worktree } of worktrees) {
				items.push({
					kind: "worktree",
					machine,
					repo,
					worktree,
					indented: false,
				});
			}
		}
	}

	items.push({ kind: "section", label: `Recent on ${machine}` });
	for (const repo of repos) {
		const open = composition.worktrees === "nested" || unfolded.has(repo.path);
		items.push({ kind: "repo", machine, repo, unfolded: open });
		if (composition.worktrees !== "newest-first" && open) {
			for (const worktree of repo.worktrees) {
				items.push({
					kind: "worktree",
					machine,
					repo,
					worktree,
					indented: true,
				});
			}
		}
	}

	items.push({ kind: "browse", machine });
	return items;
}

/** A folder's entries on a Mac, newest first, with the way up. */
export function folderItems(
	machine: string,
	path: string,
	query: string,
	composition: Composition,
): Item[] {
	const entries = (FOLDERS[path] ?? []).filter(
		(entry) =>
			(composition.showHidden || !entry.hidden) && matches(entry.name, query),
	);
	const up: Item[] = path === "~" ? [] : [{ kind: "up", machine, path }];

	return [
		...up,
		...entries.map((entry): Item => ({ kind: "folder", machine, path, entry })),
	];
}

export function itemsOf(
	view: View,
	query: string,
	composition: Composition,
	unfolded: ReadonlySet<string>,
): Item[] {
	switch (view.kind) {
		case "all":
			return allItems(query, composition);
		case "machine":
			return machineItems(view.machine, query, composition, unfolded);
		case "browse":
			return folderItems(view.machine, view.path, query, composition);
	}
}

export function selectable(item: Item): boolean {
	return item.kind !== "section";
}
