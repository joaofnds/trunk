import type {
	BranchInfo,
	DiffLine,
	FileStatus,
	GraphCommit,
	GraphEdge,
	MergeRegion,
	MergeSides,
	RefLabel,
	RemoteBranchInfo,
	StashEntry,
} from "../../lib/command-replies.js";
import type { DiffRow } from "../../lib/diff/diff-rows.js";

export function makeCommit(
	overrides: Partial<GraphCommit> & { oid: string },
): GraphCommit {
	return {
		oid: overrides.oid,
		short_oid: overrides.oid.slice(0, 7),
		summary: overrides.summary ?? "test commit",
		body: overrides.body ?? null,
		author_name: overrides.author_name ?? "Test",
		author_email: overrides.author_email ?? "test@test.com",
		author_timestamp: overrides.author_timestamp ?? 0,
		parent_oids: overrides.parent_oids ?? [],
		column: overrides.column ?? 0,
		color_index: overrides.color_index ?? 0,
		edges: overrides.edges ?? [],
		refs: overrides.refs ?? [],
		is_head: overrides.is_head ?? false,
		is_merge: overrides.is_merge ?? false,
		is_branch_tip: overrides.is_branch_tip ?? false,
		is_stash: overrides.is_stash ?? false,
		in_head_chain: overrides.in_head_chain ?? false,
		lane_ref: overrides.lane_ref ?? null,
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

/** A row of the unified layout that shows `line` of the file at `path`. */
export function makeLineRow(
	path: string,
	line: DiffLine,
): Extract<DiffRow, { kind: "line" }> {
	return {
		kind: "line",
		path,
		hunkIndex: 0,
		lineIndex: 0,
		flatIndex: 0,
		line,
		columns: line.content.length,
		marker: null,
	};
}

export function makeFile(
	path: string,
	status: FileStatus["status"] = "Modified",
): FileStatus {
	return { path, old_path: null, status, is_binary: false };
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
		name,
		is_head: false,
		upstream: null,
		ahead: 0,
		behind: 0,
		last_commit_timestamp: 1700000000,
		...overrides,
	};
}

/** `nameInRemote` as the remote-tracking branch of `remote`, which is "" for a
 *  branch whose name holds no remote. */
export function makeRemoteBranch(
	remote: string,
	nameInRemote: string,
): RemoteBranchInfo {
	return {
		name: remote ? `${remote}/${nameInRemote}` : nameInRemote,
		remote,
		name_in_remote: nameInRemote,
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

/** Text git merged that both sides already had as it stands. */
export function mergedRegion(...lines: string[]): MergeRegion {
	return {
		type: "merged",
		oursLines: lines,
		theirsLines: lines,
		mergedLines: lines,
	};
}

/** A region git merged where the sides differ, so the merge took one side's change. */
export function gitMergedRegion(sides: {
	ours: string[];
	theirs: string[];
	merged: string[];
}): MergeRegion {
	return {
		type: "merged",
		oursLines: sides.ours,
		theirsLines: sides.theirs,
		mergedLines: sides.merged,
	};
}

export function conflictRegion(
	oursLines: string[],
	theirsLines: string[],
): MergeRegion {
	return { type: "conflict", oursLines, theirsLines };
}

/** The common conflicted file: one line both sides kept, then a conflict. */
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
