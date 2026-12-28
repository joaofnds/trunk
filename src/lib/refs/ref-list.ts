import type {
	BranchInfo,
	BranchName,
	RefLabel,
	RefsResponse,
	RemoteBranchInfo,
	StashEntry,
} from "../command-replies.js";
import {
	type LocalBranchRef,
	type MenuRef,
	type RemoteBranchRef,
	type TagRef,
	tagRef,
} from "./shown-ref.js";

export interface LocalBranch extends LocalBranchRef {
	readonly ahead: number;
	readonly behind: number;
}

export interface RemoteBranch extends RemoteBranchRef {
	readonly remote: string | null;
	readonly nameInRemote: string;
}

export interface RefList {
	readonly headBranch: BranchName | null;
	readonly detachedHead: string | null;
	readonly local: readonly LocalBranch[];
	readonly remote: readonly RemoteBranch[];
	readonly tags: readonly TagRef[];
	readonly stashes: readonly StashEntry[];
}

export const NO_REFS: RefList = {
	headBranch: null,
	detachedHead: null,
	local: [],
	remote: [],
	tags: [],
	stashes: [],
};

const nameOrder = new Intl.Collator(undefined, { numeric: true });

function byName<T extends MenuRef>(refs: readonly T[]): readonly T[] {
	return refs.toSorted((a, b) => nameOrder.compare(a.shown, b.shown));
}

export function refListOf(refs: RefsResponse): RefList {
	return {
		headBranch: refs.head_branch,
		detachedHead: refs.detached_head,
		local: byName(refs.local.map(localBranch)),
		remote: byName(refs.remote.map(remoteBranch)),
		tags: byName(refs.tags.map(tag)),
		stashes: refs.stashes,
	};
}

export function matching(refs: RefList, search: string): RefList {
	const query = search.toLowerCase();
	const holds = (name: string) => name.toLowerCase().includes(query);

	return {
		headBranch: refs.headBranch,
		detachedHead: null,
		local: refs.local.filter(({ shown }) => holds(shown)),
		remote: refs.remote.filter(({ shown }) => holds(shown)),
		tags: refs.tags.filter(({ shown }) => holds(shown)),
		stashes: refs.stashes.filter(
			({ name, short_name }) => holds(name) || holds(short_name),
		),
	};
}

export function isEmpty({ local, remote, tags, stashes }: RefList): boolean {
	return local.length + remote.length + tags.length + stashes.length === 0;
}

export function byRemote(
	branches: readonly RemoteBranch[],
): ReadonlyMap<string | null, readonly RemoteBranch[]> {
	const groups = new Map<string | null, RemoteBranch[]>();
	for (const branch of branches) {
		const members = groups.get(branch.remote);
		if (members) members.push(branch);
		else groups.set(branch.remote, [branch]);
	}

	return groups;
}

function localBranch(branch: BranchInfo): LocalBranch {
	return {
		refName: `refs/heads/${branch.name}`,
		shown: branch.name,
		refType: "LocalBranch",
		isHead: branch.is_head,
		ahead: branch.ahead,
		behind: branch.behind,
	};
}

function remoteBranch(branch: RemoteBranchInfo): RemoteBranch {
	return {
		refName: `refs/remotes/${branch.name}`,
		shown: branch.name,
		refType: "RemoteBranch",
		isHead: false,
		remote: branch.remote,
		nameInRemote: branch.name_in_remote,
	};
}

function tag({ name, short_name }: RefLabel): TagRef {
	return tagRef({ refName: name, shown: short_name, isHead: false });
}
