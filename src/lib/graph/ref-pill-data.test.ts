import { describe, expect, it } from "vitest";
import { makeCommit, makeRef } from "../../__tests__/helpers/factories.js";
import { ROW_HEIGHT } from "../chrome-heights.js";
import type { GraphCommit, RefLabel } from "../command-replies.js";
import type { OverlayNode } from "../types.js";
import {
	COLUMN_PADDING_X,
	DEFAULT_GRAPH_SETTINGS,
	DOT_RADIUS,
	ICON_GAP,
	ICON_WIDTH,
	LANE_WIDTH,
	PILL_HEIGHT,
	PILL_PADDING_X,
} from "./graph-constants.js";
import REF_ORDER_CASES from "./ref-order-cases.json";
import { buildRefPills, type PillColumn, sortRefs } from "./ref-pill-data.js";

/** Mock measure: each char = 7px */
const mockMeasure = (text: string): number => text.length * 7;

function columnOf(width: number): PillColumn {
	return { width, measure: mockMeasure, settings: DEFAULT_GRAPH_SETTINGS };
}

/** The dot's centre in the lane and row it sits in, as GraphOverlay places it. */
const cx = (col: number) => col * LANE_WIDTH + LANE_WIDTH / 2;
const cy = (row: number) => row * ROW_HEIGHT + ROW_HEIGHT / 2;

/** Minimal OverlayNode factory */
function makeNode(
	overrides: Partial<OverlayNode> & { x: number; y: number },
): OverlayNode {
	return {
		oid: overrides.oid ?? `oid-${overrides.y}`,
		x: overrides.x,
		y: overrides.y,
		colorIndex: overrides.colorIndex ?? 0,
		isMerge: overrides.isMerge ?? false,
		isBranchTip: overrides.isBranchTip ?? false,
		isStash: overrides.isStash ?? false,
		isWip: overrides.isWip ?? false,
	};
}

const aCommit = (overrides: Partial<GraphCommit> = {}) =>
	makeCommit({ oid: "abc123", ...overrides });

describe("sortRefs", () => {
	it.each(REF_ORDER_CASES)("orders the refs when $when", ({ refs, order }) => {
		const labels = refs.map(({ name, type, isHead }) =>
			makeRef({
				short_name: name,
				ref_type: type as RefLabel["ref_type"],
				is_head: isHead,
			}),
		);

		expect(sortRefs(labels).map((ref) => ref.short_name)).toEqual(order);
	});

	it("puts a stash after a tag and before a remote branch", () => {
		const labels = [
			makeRef({ short_name: "origin/main", ref_type: "RemoteBranch" }),
			makeRef({ short_name: "stash@{0}", ref_type: "Stash" }),
			makeRef({ short_name: "v1.0", ref_type: "Tag" }),
		];

		expect(sortRefs(labels).map((ref) => ref.short_name)).toEqual([
			"v1.0",
			"stash@{0}",
			"origin/main",
		]);
	});
});

describe("buildRefPills", () => {
	it("returns empty array for nodes with no refs", () => {
		const nodes = [makeNode({ x: 0, y: 0 })];
		const commits = [aCommit({ refs: [] })];
		const result = buildRefPills(nodes, commits, columnOf(200));
		expect(result).toEqual([]);
	});

	it("skips WIP nodes", () => {
		const nodes = [makeNode({ x: 0, y: 0, isWip: true })];
		const commits = [
			aCommit({ refs: [makeRef({ short_name: "main", is_head: true })] }),
		];
		const result = buildRefPills(nodes, commits, columnOf(200));
		expect(result).toEqual([]);
	});

	it("skips stash nodes", () => {
		const nodes = [makeNode({ x: 0, y: 0, isStash: true })];
		const commits = [
			aCommit({
				refs: [makeRef({ short_name: "stash@{0}", ref_type: "Stash" })],
			}),
		];
		const result = buildRefPills(nodes, commits, columnOf(200));
		expect(result).toEqual([]);
	});

	it("single ref produces pill with correct x, y, width, height", () => {
		const ref = makeRef({ short_name: "main", is_head: true });
		const nodes = [makeNode({ x: 1, y: 0, colorIndex: 2 })];
		const commits = [aCommit({ refs: [ref], color_index: 2 })];
		const result = buildRefPills(nodes, commits, columnOf(200));
		expect(result).toHaveLength(1);

		const pill = result[0];
		expect(pill.x).toBe(COLUMN_PADDING_X);
		expect(pill.y).toBe(cy(0));
		expect(pill.height).toBe(PILL_HEIGHT);
		// "main" = 4 chars * 7 = 28px text, ceil(28) = 28 + PILL_PADDING_X*2 + ICON_WIDTH + ICON_GAP
		expect(pill.width).toBe(28 + PILL_PADDING_X * 2 + ICON_WIDTH + ICON_GAP);
	});

	it("HEAD branch pill has isHead=true", () => {
		const ref = makeRef({ short_name: "main", is_head: true });
		const nodes = [makeNode({ x: 0, y: 0 })];
		const commits = [aCommit({ refs: [ref] })];
		const result = buildRefPills(nodes, commits, columnOf(200));
		expect(result[0].isHead).toBe(true);
	});

	it("overflowCount = refs.length - 1 for commits with multiple refs", () => {
		const refs = [
			makeRef({ short_name: "main", is_head: true }),
			makeRef({ short_name: "develop" }),
			makeRef({ short_name: "v1.0", ref_type: "Tag" }),
		];
		const nodes = [makeNode({ x: 0, y: 0 })];
		const commits = [aCommit({ refs })];
		const result = buildRefPills(nodes, commits, columnOf(200));
		expect(result[0].overflowCount).toBe(2);
	});

	it("allRefs contains all sorted refs for hover expansion", () => {
		const refs = [
			makeRef({ short_name: "origin/main", ref_type: "RemoteBranch" }),
			makeRef({ short_name: "main", is_head: true }),
		];
		const nodes = [makeNode({ x: 0, y: 0 })];
		const commits = [aCommit({ refs })];
		const result = buildRefPills(nodes, commits, columnOf(200));
		// After sort: main (HEAD) first, origin/main second
		expect(result[0].allRefs[0].short_name).toBe("main");
		expect(result[0].allRefs[1].short_name).toBe("origin/main");
		expect(result[0].allRefs).toHaveLength(2);
	});

	it("isRemoteOnly=true when ref is RemoteBranch AND no sibling LocalBranch or Tag", () => {
		const refs = [
			makeRef({ short_name: "origin/feature", ref_type: "RemoteBranch" }),
		];
		const nodes = [makeNode({ x: 0, y: 0 })];
		const commits = [aCommit({ refs })];
		const result = buildRefPills(nodes, commits, columnOf(200));
		expect(result[0].isRemoteOnly).toBe(true);
	});

	it("isRemoteOnly=false when remote branch has a matching local branch on same commit", () => {
		const refs = [
			makeRef({ short_name: "main", ref_type: "LocalBranch" }),
			makeRef({ short_name: "origin/main", ref_type: "RemoteBranch" }),
		];
		const nodes = [makeNode({ x: 0, y: 0 })];
		const commits = [aCommit({ refs })];
		const result = buildRefPills(nodes, commits, columnOf(200));
		// Primary pill is "main" (LocalBranch, sorted first) — not remote-only
		expect(result[0].isRemoteOnly).toBe(false);
	});

	it("marks no other branch's pill as the HEAD", () => {
		const refs = [makeRef({ short_name: "feature" })];
		const nodes = [makeNode({ x: 0, y: 0 })];
		const commits = [aCommit({ refs })];
		const result = buildRefPills(nodes, commits, columnOf(200));
		expect(result[0].isHead).toBe(false);
	});

	it("connector coordinates: dotCx = cx(node.x), dotCy = cy(node.y), commitColorIndex = node.colorIndex", () => {
		const ref = makeRef({ short_name: "main", is_head: true });
		const nodes = [makeNode({ x: 2, y: 3, colorIndex: 5 })];
		const commits = [
			aCommit(),
			aCommit(),
			aCommit(), // filler
			aCommit({ refs: [ref], color_index: 5 }),
		];
		const result = buildRefPills(nodes, commits, columnOf(200));
		expect(result[0].dotCx).toBe(cx(2));
		expect(result[0].dotCy).toBe(cy(3));
		expect(result[0].commitColorIndex).toBe(5);
	});

	it("cuts a label too long for its pill in the middle, keeping the head and the tail", () => {
		// refColumnWidth = 68 leaves 26px of label, "longbranchname" = 14 chars * 7 = 98px
		const ref = makeRef({ short_name: "longbranchname", is_head: true });
		const nodes = [makeNode({ x: 0, y: 0 })];
		const commits = [aCommit({ refs: [ref] })];
		const result = buildRefPills(nodes, commits, columnOf(68));
		expect(result[0].truncatedLabel).toBe("l…e");
	});

	it("pill width = textWidth + PILL_PADDING_X*2 + ICON_WIDTH + ICON_GAP for branches", () => {
		const ref = makeRef({ short_name: "dev", is_head: true });
		const nodes = [makeNode({ x: 0, y: 0 })];
		const commits = [aCommit({ refs: [ref] })];
		const result = buildRefPills(nodes, commits, columnOf(200));
		// "dev" = 3*7 = 21px text + ICON_WIDTH + ICON_GAP for all ref types
		expect(result[0].width).toBe(
			21 + PILL_PADDING_X * 2 + ICON_WIDTH + ICON_GAP,
		);
	});

	it("pill width includes ICON_WIDTH + ICON_GAP for Tag refs", () => {
		const ref = makeRef({ short_name: "v1.0", ref_type: "Tag" });
		const nodes = [makeNode({ x: 0, y: 0 })];
		const commits = [aCommit({ refs: [ref] })];
		const result = buildRefPills(nodes, commits, columnOf(200));
		// "v1.0" = 4*7 = 28px text + ICON_WIDTH + ICON_GAP + PILL_PADDING_X*2
		expect(result[0].width).toBe(
			28 + ICON_WIDTH + ICON_GAP + PILL_PADDING_X * 2,
		);
	});

	it("pill width includes ICON_WIDTH + ICON_GAP for Stash refs", () => {
		const ref = makeRef({ short_name: "stash@{0}", ref_type: "Stash" });
		const nodes = [makeNode({ x: 0, y: 0 })];
		const commits = [aCommit({ refs: [ref] })];
		// Note: stash nodes are skipped (isStash=true), but a non-stash node
		// might have a stash-type ref in edge cases
		const result = buildRefPills(nodes, commits, columnOf(200));
		// "stash@{0}" = 9*7 = 63px text + ICON_WIDTH + ICON_GAP + PILL_PADDING_X*2
		expect(result[0].width).toBe(
			63 + ICON_WIDTH + ICON_GAP + PILL_PADDING_X * 2,
		);
	});

	it("indexes commits by the node's row, not by position in the array", () => {
		const ref = makeRef({ short_name: "main" });
		const nodes = [makeNode({ x: 0, y: 3 })];
		const commits = [aCommit(), aCommit(), aCommit(), aCommit({ refs: [ref] })];

		const result = buildRefPills(nodes, commits, columnOf(200));

		expect(result).toHaveLength(1);
		expect(result[0].rowIndex).toBe(3);
	});
});

describe("buildRefPills at a column with no room for a label", () => {
	// Room for the capsule and its icon, and not even for an ellipsis beside it.
	const dotInset = LANE_WIDTH / 2 - DOT_RADIUS;
	const iconOnlyColumn =
		2 * COLUMN_PADDING_X + 2 * PILL_PADDING_X + ICON_WIDTH + dotInset;

	it("draws the pill as its icon alone, capsule whole", () => {
		const commits = [aCommit({ refs: [makeRef({ short_name: "main" })] })];

		const [pill] = buildRefPills(
			[makeNode({ x: 0, y: 0 })],
			commits,
			columnOf(iconOnlyColumn),
		);

		expect({ label: pill.truncatedLabel, width: pill.width }).toEqual({
			label: "",
			width: 2 * PILL_PADDING_X + ICON_WIDTH,
		});
	});
});
