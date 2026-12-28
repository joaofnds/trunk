import type {
	BranchInfo,
	DiffLine,
	FileStatus,
	GraphCommit,
	GraphEdge,
	MergeRegion,
	MergeSides,
	RefLabel,
	RefsResponse,
	RemoteBranchInfo,
	StashEntry,
} from "../../lib/command-replies.js";
import type { DiffRow } from "../../lib/diff/diff-rows.js";
import { aBranchName } from "./git-names.js";

export function makeCommit(
	overrides: Partial<GraphCommit> & { oid: string },
): GraphCommit {
	return {
		short_oid: overrides.oid.slice(0, 7),
		summary: "test commit",
		body: null,
		author_name: "Test",
		author_email: "test@test.com",
		author_timestamp: 0,
		parent_oids: [],
		column: 0,
		color_index: 0,
		edges: [],
		refs: [],
		is_head: false,
		is_merge: false,
		is_branch_tip: false,
		is_stash: false,
		in_head_chain: false,
		lane_ref: null,
		...overrides,
	};
}

export function makeEdge(
	overrides: Partial<GraphEdge> & { edge_type: GraphEdge["edge_type"] },
): GraphEdge {
	return {
		from_column: overrides.from_column ?? 0,
		to_column: overrides.to_column ?? 0,
		edge_type: overrides.edge_type,
		color_index: overrides.color_index ?? 0,
		dashed: overrides.dashed ?? false,
	};
}

export function makeLineRow(
	line: DiffLine,
): Extract<DiffRow, { kind: "line" }> {
	return {
		kind: "line",
		hunkIndex: 0,
		lineIndex: 0,
		flatIndex: 0,
		line,
		columns: line.content.length,
		marker: null,
		endingNote: null,
	};
}

export function makeFile(
	path: string,
	status: FileStatus["status"] = "Modified",
): FileStatus {
	return { path, old_path: null, status };
}

export function aConflict(path: string): FileStatus {
	return makeFile(path, "Conflicted");
}

export function makeRef(
	overrides: Partial<RefLabel> & { short_name: string },
): RefLabel {
	return {
		name: overrides.name ?? `refs/heads/${overrides.short_name}`,
		short_name: overrides.short_name,
		ref_type: overrides.ref_type ?? "LocalBranch",
		is_head: overrides.is_head ?? false,
		color_index: overrides.color_index ?? 0,
	};
}

export function makeBranch(
	name: string,
	overrides: Partial<BranchInfo> = {},
): BranchInfo {
	return {
		name: aBranchName(name),
		is_head: false,
		upstream: null,
		ahead: 0,
		behind: 0,
		last_commit_timestamp: 1700000000,
		...overrides,
	};
}

export function makeRemoteBranch(
	remote: string | null,
	nameInRemote: string,
): RemoteBranchInfo {
	return {
		name: remote ? `${remote}/${nameInRemote}` : nameInRemote,
		remote,
		name_in_remote: nameInRemote,
	};
}

/** HEAD is on the local branch marked as such. */
export function refsOf(refs: Partial<RefsResponse> = {}): RefsResponse {
	return {
		detached_head: null,
		head_branch: refs.local?.find(({ is_head }) => is_head)?.name ?? null,
		local: [],
		remote: [],
		tags: [],
		stashes: [],
		...refs,
	};
}

export function makeStash(
	index: number,
	overrides: Partial<StashEntry> = {},
): StashEntry {
	return {
		index,
		name: "On main: wip",
		short_name: `stash@{${index}}`,
		oid: `stash-${index}`,
		parent_oid: null,
		...overrides,
	};
}

export function mergedRegion(...lines: readonly string[]): MergeRegion {
	return {
		type: "merged",
		oursLines: lines,
		theirsLines: lines,
		mergedLines: lines,
	};
}

export function gitMergedRegion(sides: {
	ours: readonly string[];
	theirs: readonly string[];
	merged: readonly string[];
}): MergeRegion {
	return {
		type: "merged",
		oursLines: sides.ours,
		theirsLines: sides.theirs,
		mergedLines: sides.merged,
	};
}

export function conflictRegion(
	oursLines: readonly string[],
	theirsLines: readonly string[],
): MergeRegion {
	return { type: "conflict", oursLines, theirsLines };
}

export function makeMergeSides(
	ours = "our change",
	theirs = "their change",
): MergeSides {
	return {
		revision: "snapshot",
		base_oid: null,
		current_label: null,
		incoming_label: null,
		regions: [
			mergedRegion("line 1"),
			conflictRegion([ours], [theirs]),
			mergedRegion(""),
		],
	};
}
