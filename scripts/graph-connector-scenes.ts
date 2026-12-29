import type {
	OverlayConnection,
	OverlayNode,
} from "../src/lib/graph/active-lanes.js";

export interface Scene {
	readonly title: string;
	readonly nodes: readonly OverlayNode[];
	readonly connections: readonly OverlayConnection[];
}

function node(
	overrides: Partial<OverlayNode> & { x: number; y: number },
): OverlayNode {
	return {
		colorIndex: 0,
		mark: "commit",
		isBranchTip: false,
		...overrides,
	};
}

export const SCENES: readonly Scene[] = [
	{
		title: "Stash inline, clean worktree",
		nodes: [
			node({ x: 0, y: 0, isBranchTip: true }),
			node({ x: 0, y: 1, mark: "stash", isBranchTip: true }),
			node({ x: 0, y: 2 }),
			node({ x: 0, y: 3 }),
		],
		connections: [
			{
				childX: 0,
				childY: 1,
				parentX: 0,
				parentY: 2,
				colorIndex: 0,
				dashed: true,
			},
			{
				childX: 0,
				childY: 2,
				parentX: 0,
				parentY: 3,
				colorIndex: 0,
				dashed: false,
			},
		],
	},
	{
		title: "Stash branched right, dirty worktree",
		nodes: [
			node({ x: 0, y: 0, isBranchTip: true }),
			node({ x: 1, y: 1, mark: "stash", isBranchTip: true, colorIndex: 1 }),
			node({ x: 0, y: 2 }),
			node({ x: 0, y: 3 }),
		],
		connections: [
			{
				childX: 1,
				childY: 1,
				parentX: 0,
				parentY: 2,
				colorIndex: 1,
				dashed: true,
			},
			{
				childX: 0,
				childY: 0,
				parentX: 0,
				parentY: 2,
				colorIndex: 0,
				dashed: false,
			},
			{
				childX: 0,
				childY: 2,
				parentX: 0,
				parentY: 3,
				colorIndex: 0,
				dashed: false,
			},
		],
	},
	{
		title: "Merge commit joining a branch below",
		nodes: [
			node({ x: 0, y: 0, mark: "merge", isBranchTip: true }),
			node({ x: 1, y: 1, colorIndex: 2 }),
			node({ x: 0, y: 3 }),
			node({ x: 1, y: 2, colorIndex: 2 }),
		],
		connections: [
			{
				childX: 0,
				childY: 0,
				parentX: 1,
				parentY: 2,
				colorIndex: 2,
				dashed: false,
			},
			{
				childX: 0,
				childY: 0,
				parentX: 0,
				parentY: 3,
				colorIndex: 0,
				dashed: false,
			},
			{
				childX: 1,
				childY: 2,
				parentX: 0,
				parentY: 3,
				colorIndex: 2,
				dashed: false,
			},
		],
	},
	{
		title: "WIP row above the head chain",
		nodes: [
			node({ x: 0, y: 0, mark: "wip" }),
			node({ x: 0, y: 1, isBranchTip: true }),
			node({ x: 0, y: 2 }),
		],
		connections: [
			{
				childX: 0,
				childY: 0,
				parentX: 0,
				parentY: 1,
				colorIndex: 0,
				dashed: true,
			},
			{
				childX: 0,
				childY: 1,
				parentX: 0,
				parentY: 2,
				colorIndex: 0,
				dashed: false,
			},
		],
	},
	{
		title: "Backdated stash, parent above, fork",
		nodes: [
			node({ x: 0, y: 0, isBranchTip: true }),
			node({ x: 0, y: 1 }),
			node({ x: 1, y: 2, mark: "stash", isBranchTip: true, colorIndex: 1 }),
		],
		connections: [
			{
				childX: 1,
				childY: 2,
				parentX: 0,
				parentY: 0,
				colorIndex: 1,
				dashed: true,
			},
			{
				childX: 0,
				childY: 0,
				parentX: 0,
				parentY: 1,
				colorIndex: 0,
				dashed: false,
			},
		],
	},
	{
		title: "Backdated stash, parent above, same column",
		nodes: [
			node({ x: 0, y: 0, mark: "merge", isBranchTip: true }),
			node({ x: 0, y: 2, mark: "stash", isBranchTip: true }),
		],
		connections: [
			{
				childX: 0,
				childY: 2,
				parentX: 0,
				parentY: 0,
				colorIndex: 0,
				dashed: true,
			},
		],
	},
];
