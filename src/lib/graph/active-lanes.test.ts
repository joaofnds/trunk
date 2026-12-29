import { describe, expect, it } from "vitest";
import { makeCommit, makeEdge } from "../../__tests__/helpers/factories.js";
import { linkCases } from "../../__tests__/helpers/graph/link-cases.js";
import { buildGraphData } from "./active-lanes.js";
import { withWipRow } from "./wip-row.js";

describe(buildGraphData, () => {
	describe("basic structure", () => {
		it("returns empty nodes/connections for empty input", () => {
			expect(buildGraphData([])).toEqual({ nodes: [], connections: [] });
		});

		it("produces one node for a single commit with no parents", () => {
			const commits = [makeCommit({ oid: "abc", column: 0, color_index: 1 })];
			const result = buildGraphData(commits);

			expect(result.nodes).toHaveLength(1);
			expect(result.nodes[0]).toEqual({
				x: 0,
				y: 0,
				colorIndex: 1,
				mark: "commit",
				isBranchTip: false,
			});
			expect(result.connections).toHaveLength(0);
		});
	});

	describe("node generation", () => {
		it("sets correct x=column, y=rowIndex for each commit", () => {
			const commits = [
				makeCommit({ oid: "a", column: 2, color_index: 3 }),
				makeCommit({ oid: "b", column: 1, color_index: 1 }),
				makeCommit({ oid: "c", column: 0, color_index: 0 }),
			];
			const result = buildGraphData(commits);

			expect(result.nodes).toHaveLength(3);
			expect(result.nodes[0]).toMatchObject({
				x: 2,
				y: 0,
				colorIndex: 3,
			});
			expect(result.nodes[1]).toMatchObject({
				x: 1,
				y: 1,
				colorIndex: 1,
			});
			expect(result.nodes[2]).toMatchObject({
				x: 0,
				y: 2,
				colorIndex: 0,
			});
		});

		it("marks branch tip node with isBranchTip=true", () => {
			const commits = [
				makeCommit({ oid: "tip", column: 0, is_branch_tip: true }),
			];
			const result = buildGraphData(commits);
			expect(result.nodes[0].isBranchTip).toBe(true);
		});

		it("marks a merge commit's node", () => {
			const commits = [makeCommit({ oid: "merge", column: 0, is_merge: true })];
			const result = buildGraphData(commits);
			expect(result.nodes[0].mark).toBe("merge");
		});

		it("marks a stash's node", () => {
			const commits = [
				makeCommit({ oid: "stash1", column: 1, is_stash: true }),
			];
			const result = buildGraphData(commits);
			expect(result.nodes[0].mark).toBe("stash");
		});
	});

	it.each(linkCases)("links the rows when $when", ({ rows, connections }) => {
		expect(buildGraphData(rows).connections).toEqual(connections);
	});

	describe("connections (per-parent)", () => {
		it("linear chain: one connection per parent link", () => {
			const commits = [
				makeCommit({
					oid: "A",
					column: 0,
					color_index: 0,
					parent_oids: ["B"],
					edges: [makeEdge({ edge_type: "Straight", to_column: 0 })],
				}),
				makeCommit({
					oid: "B",
					column: 0,
					color_index: 0,
					parent_oids: ["C"],
					edges: [makeEdge({ edge_type: "Straight", to_column: 0 })],
				}),
				makeCommit({ oid: "C", column: 0, color_index: 0 }),
			];
			const result = buildGraphData(commits);

			expect(result.connections).toHaveLength(2);
			expect(result.connections[0]).toEqual({
				childX: 0,
				childY: 0,
				parentX: 0,
				parentY: 1,
				colorIndex: 0,
				dashed: false,
			});
			expect(result.connections[1]).toEqual({
				childX: 0,
				childY: 1,
				parentX: 0,
				parentY: 2,
				colorIndex: 0,
				dashed: false,
			});
		});

		it("parent beyond the loaded page: the lane continues to the last loaded row", () => {
			const commits = [
				makeCommit({
					oid: "A",
					column: 0,
					parent_oids: ["not_loaded"],
					edges: [makeEdge({ edge_type: "Straight", to_column: 0 })],
				}),
				makeCommit({ oid: "B", column: 1 }),
				makeCommit({ oid: "C", column: 1 }),
			];
			const result = buildGraphData(commits);

			expect(result.connections).toContainEqual({
				childX: 0,
				childY: 0,
				parentX: 0,
				parentY: 2,
				colorIndex: 0,
				dashed: false,
			});
		});

		it("parent beyond the page: no lane when the commit holds no straight edge", () => {
			// Without a straight-through edge the commit does not hold its column
			// below itself, so there is no lane to continue.
			const commits = [
				makeCommit({
					oid: "A",
					column: 0,
					parent_oids: ["not_loaded"],
					edges: [],
				}),
				makeCommit({ oid: "B", column: 1 }),
			];
			const result = buildGraphData(commits);
			expect(result.connections).toHaveLength(0);
		});
	});

	describe("WIP handling", () => {
		it("marks the WIP row's node", () => {
			const rows = withWipRow([
				makeCommit({
					oid: "head",
					column: 0,
					is_head: true,
					in_head_chain: true,
				}),
			]);
			const result = buildGraphData(rows);

			expect(result.nodes[0]).toMatchObject({
				x: 0,
				y: 0,
				mark: "wip",
				isBranchTip: false,
			});
		});

		it("produces single dashed connection from WIP to HEAD row", () => {
			const rows = withWipRow([
				makeCommit({
					oid: "head",
					column: 0,
					color_index: 0,
					is_head: true,
					in_head_chain: true,
				}),
			]);
			const result = buildGraphData(rows);

			const wipConnections = result.connections.filter(
				(c) => c.dashed && c.childY === 0,
			);
			expect(wipConnections).toHaveLength(1);
			expect(wipConnections[0]).toEqual({
				childX: 0,
				childY: 0,
				parentX: 0,
				parentY: 1,
				colorIndex: 0,
				dashed: true,
			});
		});

		it("WIP dashed connection spans through intermediate rows to HEAD", () => {
			const rows = withWipRow([
				makeCommit({
					oid: "mid",
					column: 1,
					color_index: 1,
					is_branch_tip: true,
				}),
				makeCommit({
					oid: "head",
					column: 0,
					color_index: 0,
					is_head: true,
					in_head_chain: true,
				}),
			]);
			const result = buildGraphData(rows);

			const wipConnections = result.connections.filter(
				(c) => c.dashed && c.childY === 0,
			);
			expect(wipConnections).toHaveLength(1);
			expect(wipConnections[0].parentY).toBe(2);
		});

		it("anchors WIP on the first head-chain row when HEAD is detached", () => {
			const rows = withWipRow([
				makeCommit({ oid: "m2", column: 1, color_index: 1 }),
				makeCommit({ oid: "m1", column: 1, color_index: 1 }),
				makeCommit({
					oid: "r2",
					column: 0,
					color_index: 0,
					in_head_chain: true,
				}),
				makeCommit({
					oid: "r1",
					column: 0,
					color_index: 0,
					in_head_chain: true,
				}),
			]);
			const result = buildGraphData(rows);

			const wipConnections = result.connections.filter(
				(c) => c.dashed && c.childY === 0,
			);
			expect(wipConnections).toHaveLength(1);
			expect(wipConnections[0].parentY).toBe(3);
		});

		it("emits no WIP connection when no head-chain row is loaded", () => {
			const rows = withWipRow([
				makeCommit({ oid: "some_commit", column: 0, color_index: 0 }),
			]);
			const result = buildGraphData(rows);

			const wipConnections = result.connections.filter(
				(c) => c.dashed && c.childY === 0,
			);
			expect(wipConnections).toHaveLength(0);
		});
	});

	describe("stash splitting", () => {
		it("WIP dashed connection splits around unpulled commits in same column", () => {
			const rows = withWipRow([
				makeCommit({ oid: "up2", column: 0, color_index: 0 }),
				makeCommit({ oid: "up1", column: 0, color_index: 0 }),
				makeCommit({
					oid: "head",
					column: 0,
					color_index: 0,
					is_head: true,
					in_head_chain: true,
				}),
			]);

			const result = buildGraphData(rows);

			const wipConnections = result.connections.filter((c) => c.dashed);
			expect(wipConnections).toHaveLength(3);
			expect(wipConnections[0]).toMatchObject({ childY: 0, parentY: 1 });
			expect(wipConnections[1]).toMatchObject({ childY: 1, parentY: 2 });
			expect(wipConnections[2]).toMatchObject({ childY: 2, parentY: 3 });
		});

		it("WIP dashed connection splits around stash in same column", () => {
			const rows = withWipRow([
				makeCommit({
					oid: "stash1",
					column: 0,
					color_index: 0,
					is_stash: true,
				}),
				makeCommit({
					oid: "head",
					column: 0,
					color_index: 0,
					is_head: true,
					in_head_chain: true,
				}),
			]);
			const result = buildGraphData(rows);

			const wipConnections = result.connections.filter((c) => c.dashed);
			expect(wipConnections).toHaveLength(2);
			expect(wipConnections[0]).toMatchObject({ childY: 0, parentY: 1 });
			expect(wipConnections[1]).toMatchObject({ childY: 1, parentY: 2 });
		});

		it("splits WIP connection around stash when anchored on a detached head-chain row", () => {
			const rows = withWipRow([
				makeCommit({
					oid: "stash1",
					column: 0,
					color_index: 0,
					is_stash: true,
				}),
				makeCommit({
					oid: "r2",
					column: 0,
					color_index: 0,
					in_head_chain: true,
				}),
			]);
			const result = buildGraphData(rows);

			const wipConnections = result.connections.filter((c) => c.dashed);
			expect(wipConnections).toHaveLength(2);
			expect(wipConnections[0]).toMatchObject({ childY: 0, parentY: 1 });
			expect(wipConnections[1]).toMatchObject({ childY: 1, parentY: 2 });
		});

		it("stash in different column does not split WIP connection", () => {
			const rows = withWipRow([
				makeCommit({
					oid: "stash1",
					column: 1,
					color_index: 1,
					is_stash: true,
				}),
				makeCommit({
					oid: "head",
					column: 0,
					color_index: 0,
					is_head: true,
					in_head_chain: true,
				}),
			]);
			const result = buildGraphData(rows);

			const wipConnections = result.connections.filter(
				(c) => c.dashed && c.childY === 0,
			);
			expect(wipConnections).toHaveLength(1);
			expect(wipConnections[0].parentY).toBe(2);
		});
	});

	describe("stash node", () => {
		it("marks its dot as a stash", () => {
			const commits = [
				makeCommit({
					oid: "stash_abc",
					column: 1,
					color_index: 2,
					is_branch_tip: true,
					is_stash: true,
				}),
			];
			const result = buildGraphData(commits);
			expect(result.nodes[0].mark).toBe("stash");
		});

		it("stash connections are always dashed", () => {
			const commits = [
				makeCommit({
					oid: "stash1",
					column: 1,
					color_index: 2,
					is_branch_tip: true,
					is_stash: true,
					parent_oids: ["parent"],
					edges: [
						makeEdge({
							edge_type: "Straight",
							from_column: 1,
							to_column: 1,
							color_index: 2,
							dashed: true,
						}),
						makeEdge({
							edge_type: "Straight",
							from_column: 0,
							to_column: 0,
							color_index: 0,
						}),
					],
				}),
				makeCommit({ oid: "parent", column: 0, color_index: 0 }),
			];
			const result = buildGraphData(commits);

			const stashConnections = result.connections.filter((c) => c.childY === 0);
			expect(stashConnections).toHaveLength(1);
			expect(stashConnections[0].dashed).toBe(true);
		});
	});
});
