import type {
	EntryThere,
	Mac,
	Macs,
	Recent,
	RepositoryThere,
} from "../command-replies.js";
import { macsNotice } from "../machines/mac-standing.js";
import { folderName, repositoryName } from "../path.js";
import { matchRecents } from "./recent-filter.js";
import type { RecentRepo } from "./recent-repos.js";

export type PickerView =
	| { readonly kind: "all" }
	| { readonly kind: "machine"; readonly machine: string }
	| { readonly kind: "folder"; readonly machine: string };

export interface ShownRepository {
	readonly repo: RecentRepo;
	readonly name: string;
	readonly path: string;
}

export type PickerChoice =
	| (ShownRepository & {
			readonly kind: "repository";
			readonly marks: readonly number[];
	  })
	| { readonly kind: "mac"; readonly mac: Mac }
	| { readonly kind: "browse"; readonly machine: string }
	| { readonly kind: "here"; readonly name: string }
	| { readonly kind: "up"; readonly path: string }
	| {
			readonly kind: "entry";
			readonly entry: EntryThere;
			readonly marks: readonly number[];
	  };

export type PickerItem =
	| PickerChoice
	| { readonly kind: "section"; readonly label: string }
	| { readonly kind: "notice"; readonly text: string };

export function isChoice(item: PickerItem): item is PickerChoice {
	return item.kind !== "section" && item.kind !== "notice";
}

export function recentItems(
	query: string,
	recents: readonly ShownRepository[],
	macs: Macs | null,
): PickerItem[] {
	const repositories = matchingItems(query, recents);
	const machines = machinesSection(query, macs);
	if (machines.length === 0 || repositories.length === 0) {
		return [...repositories, ...machines];
	}

	return [{ kind: "section", label: "Recent" }, ...repositories, ...machines];
}

export function machineItems(
	{ query, machine }: { readonly query: string; readonly machine: string },
	recent: Recent | undefined,
): PickerItem[] {
	const repositories = recent?.kind === "sharing" ? recent.repositories : null;

	return [
		{ kind: "section", label: `Recent on ${machine}` },
		...(repositories?.length === 0
			? [
					{
						kind: "notice",
						text: "Trunk there has opened no repository yet",
					} as const,
				]
			: matchingItems(query, (repositories ?? []).map(shownThere))),
		{ kind: "browse", machine },
	];
}

function machinesSection(query: string, macs: Macs | null): PickerItem[] {
	if (macs === null) return [];

	const items: PickerItem[] = [];
	if (macs.kind === "listed") {
		const wanted = query.trim().toLowerCase();
		for (const mac of macs.macs) {
			if (mac.name.toLowerCase().includes(wanted)) {
				items.push({ kind: "mac", mac });
			}
		}
	}
	const notice = query.trim() === "" ? macsNotice(macs) : null;
	if (notice !== null) items.push({ kind: "notice", text: notice });
	if (items.length === 0) return [];

	return [{ kind: "section", label: "Machines" }, ...items];
}

function matchingItems(
	query: string,
	repositories: readonly ShownRepository[],
): PickerItem[] {
	return matchRecents(repositories, ({ path }) => path, query).map(
		({ repo, marks }) => ({ kind: "repository", ...repo, marks }),
	);
}

function shownThere({ name, path }: RepositoryThere): ShownRepository {
	return {
		repo: { name: repositoryName(name), path: name },
		name: folderName(path),
		path,
	};
}

export function viewLabels(
	view: PickerView,
	shownFolder: string,
): { search: string; placeholder: string; list: string } {
	switch (view.kind) {
		case "folder":
			return {
				search: `Search folders on ${view.machine}`,
				placeholder: "Type a path, like ~/code/",
				list: `Folders in ${shownFolder} on ${view.machine}`,
			};
		case "machine":
			return {
				search: `Search ${view.machine}`,
				placeholder: `Search ${view.machine}`,
				list: `Recent repositories on ${view.machine}`,
			};
		case "all":
			return {
				search: "Search recent repositories",
				placeholder: "Search recent repositories",
				list: "Recent repositories",
			};
	}
}
