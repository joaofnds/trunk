import {
	folderName,
	machineOf,
	repositoryParts,
	repositorySeparator,
} from "../path.js";
import { plural } from "../plural.js";
import type { TabInfo } from "./tab-info.js";
import { groupName, groupOf, type TabGroup } from "./tab-strip.js";

const LONGEST_FOLDER = 18;
const EXCERPT = 16;
const SHARED_IN_EXCERPT = 5;
const KEPT_START = 7;
const KEPT_END = 8;

interface ParentLabel {
	readonly ancestor: string;
	readonly tail: string;
}

export interface TabLabel {
	readonly name: string;
	/** The name as a reader counts it, where one letter can take several
	 *  code units. */
	readonly letters: readonly string[];
	readonly parent: ParentLabel | undefined;
	/** The machine the label names: the tab's own, except inside that machine's
	 *  group, whose chip names it already. */
	readonly machine: string | null;
}

const characters = new Intl.Segmenter(undefined, { granularity: "grapheme" });

export function labelTabs(
	{ tabs, groups }: { tabs: readonly TabInfo[]; groups: readonly TabGroup[] },
	machineOfGroup: ReadonlyMap<string, string>,
): ReadonlyMap<string, TabLabel> {
	const parents = parentLabels(tabs);

	return new Map(
		tabs.map((tab) => {
			const { id, repoPath } = tab;
			const machine = repoPath ? machineOf(repoPath) : null;
			const group = groupOf(groups, id);
			const chipNames = group && machineOfGroup.get(group.id);
			const name =
				repoPath && machine ? folderName(repoPath) : tab.repoName || "New Tab";

			return [
				id,
				{
					name,
					letters: Array.from(
						characters.segment(name),
						({ segment }) => segment,
					),
					parent: repoPath ? parents.get(repoPath) : undefined,
					machine: machine === chipNames ? null : machine,
				},
			];
		}),
	);
}

export function groupLabel(
	group: { readonly name: string },
	count: number,
): string {
	const name = groupName(group) || "Unnamed group";

	return `${name}, ${plural(count, "tab")}`;
}

function parentLabels(
	tabs: readonly TabInfo[],
): ReadonlyMap<string, ParentLabel> {
	const byName = new Map<string, Map<string, string[]>>();
	for (const { repoName, repoPath } of tabs) {
		if (!repoPath) continue;

		const parents = byName.get(repoName) ?? new Map<string, string[]>();
		parents.set(repoPath, repositoryParts(repoPath).slice(0, -1));
		byName.set(repoName, parents);
	}

	const labels = new Map<string, ParentLabel>();
	for (const parents of byName.values()) {
		if (parents.size < 2) continue;

		for (const [path, folders] of parents) {
			const others = Array.from(parents)
				.filter(([other]) => other !== path)
				.map(([, parts]) => parts);
			labels.set(path, parentLabel(folders, others, repositorySeparator(path)));
		}
	}

	return labels;
}

/** A leading separator tells /services/api from /work/services/api at the
 *  root. */
function parentLabel(
	folders: readonly string[],
	others: readonly (readonly string[])[],
	separator: string,
): ParentLabel {
	let depth = 1;
	while (depth < folders.length && sharesEnding(folders, others, depth)) {
		depth++;
	}

	const [name, ...tail] = folders.slice(-depth);
	const peers = others.map((parts) => parts.slice(-depth)[0] ?? "");

	return {
		ancestor: compactFolder(name || separator, peers),
		tail: tail.length > 0 ? (name ? separator : "") + tail.join(separator) : "",
	};
}

function sharesEnding(
	folders: readonly string[],
	others: readonly (readonly string[])[],
	depth: number,
): boolean {
	const ending = folders.slice(-depth).join("/");
	return others.some((parts) => parts.slice(-depth).join("/") === ending);
}

function compactFolder(name: string, peers: readonly string[]): string {
	if (name.length <= LONGEST_FOLDER) return name;

	return (
		distinctEnding(name, peers) ??
		distinctExcerpt(name, peers) ??
		bothEnds(name, peers)
	);
}

function distinctEnding(
	name: string,
	peers: readonly string[],
): string | undefined {
	for (const separator of name.matchAll(/[-_. ]+/g)) {
		const ending = name.slice(separator.index + separator[0].length);
		if (ending === "" || ending.length > LONGEST_FOLDER) continue;

		if (!peers.some((peer) => peer.endsWith(ending))) return `…${ending}`;
	}

	return undefined;
}

function distinctExcerpt(
	name: string,
	peers: readonly string[],
): string | undefined {
	const shared = Math.max(
		0,
		...peers.map((peer) => sharedPrefix({ name, peer }).length),
	);
	const start = Math.min(
		Math.max(0, shared - SHARED_IN_EXCERPT),
		name.length - EXCERPT,
	);
	const end = start + EXCERPT;
	const excerpt = name.slice(start, end);
	if (peers.some((peer) => peer.includes(excerpt))) return undefined;

	return (start ? "…" : "") + excerpt + (end < name.length ? "…" : "");
}

function sharedPrefix({
	name,
	peer,
}: {
	readonly name: string;
	readonly peer: string;
}): string {
	let length = 0;
	while (length < name.length && name[length] === peer[length]) length++;

	return name.slice(0, length);
}

function bothEnds(name: string, peers: readonly string[]): string {
	const ends = (value: string) =>
		`${value.slice(0, KEPT_START)}…${value.slice(-KEPT_END)}`;
	const label = ends(name);
	const similar = peers.filter((peer) => ends(peer) === label);
	if (similar.length === 0) return label;

	const position =
		Array.from(new Set([...similar, name]))
			.sort()
			.indexOf(name) + 1;

	return `${label}·${position}`;
}
