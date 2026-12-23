import type {
	BranchInfo,
	RefLabel,
	RefsResponse,
	StashEntry,
} from "../command-replies.js";

/** A branch or tag as the sidebar lists it. */
export interface ListedRef {
	readonly refName: string;
	readonly shown: string;
	readonly refType: "LocalBranch" | "RemoteBranch" | "Tag";
	readonly isHead: boolean;
}

export interface LocalBranch extends ListedRef {
	readonly ahead: number;
	readonly behind: number;
}

export interface RemoteBranch extends ListedRef {
	/** The remote it is listed under, or "" when its name holds none. */
	readonly remote: string;
	readonly nameInRemote: string;
}

export interface RefList {
	readonly local: readonly LocalBranch[];
	readonly remote: readonly RemoteBranch[];
	readonly tags: readonly ListedRef[];
	readonly stashes: readonly StashEntry[];
}

export const NO_REFS: RefList = {
	local: [],
	remote: [],
	tags: [],
	stashes: [],
};

export function refListOf(refs: RefsResponse): RefList {
	return {
		local: refs.local.map(localBranch),
		remote: refs.remote.map(remoteBranch),
		tags: refs.tags.map(tag),
		stashes: refs.stashes,
	};
}

/** The refs whose name holds the search, whatever its case. */
export function matching(refs: RefList, search: string): RefList {
	const query = search.toLowerCase();
	const holds = (name: string) => name.toLowerCase().includes(query);

	return {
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

/** Each remote with its branches, numbered remotes first. */
export function byRemote(
	branches: readonly RemoteBranch[],
): [remote: string, branches: RemoteBranch[]][] {
	const groups: Record<string, RemoteBranch[]> = Object.create(null);
	for (const branch of branches) {
		groups[branch.remote] ??= [];
		groups[branch.remote].push(branch);
	}

	return Object.entries(groups);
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

function remoteBranch(branch: BranchInfo): RemoteBranch {
	const slash = remoteEnd(branch);

	return {
		refName: `refs/remotes/${branch.name}`,
		shown: branch.name,
		refType: "RemoteBranch",
		isHead: false,
		remote: slash < 0 ? "" : branch.name.slice(0, slash),
		nameInRemote: branch.name.slice(slash + 1),
	};
}

// A remote can fetch into a namespace not named after it, and then only the
// first "/" says where its branches start.
function remoteEnd({ name, remote }: BranchInfo): number {
	return remote && name.startsWith(`${remote}/`)
		? remote.length
		: name.indexOf("/");
}

function tag({ name, short_name }: RefLabel): ListedRef {
	return { refName: name, shown: short_name, refType: "Tag", isHead: false };
}
