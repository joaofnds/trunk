import { describe, expect, it } from "vitest";
import { makeRef } from "../../__tests__/helpers/factories.js";
import {
	cx,
	cy,
	makeNode,
} from "../../__tests__/helpers/graph/overlay-fixture.js";
import {
	aCommit,
	pillColumnOf,
} from "../../__tests__/helpers/graph/pill-column.js";
import { measureGlyphs } from "../../__tests__/helpers/graph/pill-labels.js";
import { DETACHED_HEAD } from "../../__tests__/helpers/graph-commits.js";
import type { RefLabel } from "../command-replies.js";
import { refContentWidth } from "./column-content.js";
import {
	COLUMN_PADDING_X,
	DOT_RADIUS,
	ICON_GAP,
	ICON_WIDTH,
	LANE_WIDTH,
	PILL_GAP,
	PILL_PADDING_X,
} from "./graph-constants.js";
import REF_ORDER_CASES from "./ref-order-cases.json";
import {
	buildRefPills,
	overflowBadgeWidth,
	sortRefs,
} from "./ref-pill-data.js";
import { withWipRow } from "./wip-row.js";

describe(sortRefs, () => {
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

describe(buildRefPills, () => {
	const dotInset = LANE_WIDTH / 2 - DOT_RADIUS;
	const iconOnlyColumn =
		2 * COLUMN_PADDING_X + 2 * PILL_PADDING_X + ICON_WIDTH + dotInset;

	it("returns empty array for nodes with no refs", () => {
		const nodes = [makeNode({ x: 0, y: 0 })];
		const commits = [aCommit({ refs: [] })];
		const result = buildRefPills(nodes, commits, pillColumnOf(200));
		expect(result).toEqual([]);
	});

	it("skips WIP nodes", () => {
		const nodes = [makeNode({ x: 0, y: 0, mark: "wip" })];
		const result = buildRefPills(nodes, withWipRow([]), pillColumnOf(200));
		expect(result).toEqual([]);
	});

	it("skips stash nodes", () => {
		const nodes = [makeNode({ x: 0, y: 0, mark: "stash" })];
		const commits = [
			aCommit({
				is_stash: true,
				refs: [makeRef({ short_name: "stash@{0}", ref_type: "Stash" })],
			}),
		];
		const result = buildRefPills(nodes, commits, pillColumnOf(200));
		expect(result).toEqual([]);
	});

	it("single ref produces pill with correct x, y and width", () => {
		const ref = makeRef({ short_name: "main", is_head: true });
		const nodes = [makeNode({ x: 1, y: 0, colorIndex: 2 })];
		const commits = [aCommit({ refs: [ref], color_index: 2 })];
		const result = buildRefPills(nodes, commits, pillColumnOf(200));
		expect(result).toHaveLength(1);

		const pill = result[0];
		expect(pill.x).toBe(COLUMN_PADDING_X);
		expect(pill.centerY).toBe(cy(0));
		expect(pill.width).toBe(28 + PILL_PADDING_X * 2 + ICON_WIDTH + ICON_GAP);
	});

	it("names HEAD's branch ahead of the row's other refs", () => {
		const head = makeRef({ short_name: "main", is_head: true });
		const nodes = [makeNode({ x: 0, y: 0 })];
		const commits = [aCommit({ refs: [makeRef({ short_name: "a" }), head] })];

		const [pill] = buildRefPills(nodes, commits, pillColumnOf(200));

		expect(pill.primary).toEqual(head);
	});

	it("overflowCount = refs.length - 1 for commits with multiple refs", () => {
		const refs = [
			makeRef({ short_name: "main", is_head: true }),
			makeRef({ short_name: "develop" }),
			makeRef({ short_name: "v1.0", ref_type: "Tag" }),
		];
		const nodes = [makeNode({ x: 0, y: 0 })];
		const commits = [aCommit({ refs })];
		const result = buildRefPills(nodes, commits, pillColumnOf(200));

		expect(result[0].overflowCount).toBe(2);
	});

	it("allRefs contains all sorted refs for hover expansion", () => {
		const refs = [
			makeRef({ short_name: "origin/main", ref_type: "RemoteBranch" }),
			makeRef({ short_name: "main", is_head: true }),
		];
		const nodes = [makeNode({ x: 0, y: 0 })];
		const commits = [aCommit({ refs })];
		const result = buildRefPills(nodes, commits, pillColumnOf(200));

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
		const result = buildRefPills(nodes, commits, pillColumnOf(200));

		expect(result[0].isRemoteOnly).toBe(true);
	});

	it("isRemoteOnly=false when remote branch has a matching local branch on same commit", () => {
		const refs = [
			makeRef({ short_name: "main", ref_type: "LocalBranch" }),
			makeRef({ short_name: "origin/main", ref_type: "RemoteBranch" }),
		];
		const nodes = [makeNode({ x: 0, y: 0 })];
		const commits = [aCommit({ refs })];
		const result = buildRefPills(nodes, commits, pillColumnOf(200));

		expect(result[0].isRemoteOnly).toBe(false);
	});

	it("connector coordinates: dotCx = cx(node.x), dotCy = cy(node.y), commitColorIndex = node.colorIndex", () => {
		const ref = makeRef({ short_name: "main", is_head: true });
		const nodes = [makeNode({ x: 2, y: 3, colorIndex: 5 })];
		const commits = [
			aCommit(),
			aCommit(),
			aCommit(),
			aCommit({ refs: [ref], color_index: 5 }),
		];
		const result = buildRefPills(nodes, commits, pillColumnOf(200));

		expect(result[0].dotCx).toBe(cx(2));
		expect(result[0].dotCy).toBe(cy(3));
		expect(result[0].commitColorIndex).toBe(5);
	});

	it("cuts a label too long for its pill in the middle, keeping the head and the tail", () => {
		const ref = makeRef({ short_name: "longbranchname", is_head: true });
		const nodes = [makeNode({ x: 0, y: 0 })];
		const commits = [aCommit({ refs: [ref] })];
		const result = buildRefPills(nodes, commits, pillColumnOf(68));

		expect(result[0].truncatedLabel).toBe("l…e");
	});

	it("draws a name and its count whole in a column sized for them, at any fraction of a pixel", () => {
		const measure = (text: string) => text.length * 7.0005;
		const commits = [
			aCommit({
				refs: [
					makeRef({ short_name: "main" }),
					makeRef({ short_name: "origin/main", ref_type: "RemoteBranch" }),
				],
			}),
		];

		const [pill] = buildRefPills([makeNode({ x: 0, y: 0 })], commits, {
			...pillColumnOf(refContentWidth(commits, measure)),
			measure,
		});

		expect({
			label: pill.truncatedLabel,
			count: pill.overflowCount,
		}).toEqual({ label: "main", count: 1 });
	});

	it("pill width = textWidth + PILL_PADDING_X*2 + ICON_WIDTH + ICON_GAP for branches", () => {
		const ref = makeRef({ short_name: "dev", is_head: true });
		const nodes = [makeNode({ x: 0, y: 0 })];
		const commits = [aCommit({ refs: [ref] })];
		const result = buildRefPills(nodes, commits, pillColumnOf(200));

		expect(result[0].width).toBe(
			21 + PILL_PADDING_X * 2 + ICON_WIDTH + ICON_GAP,
		);
	});

	it("pill width includes ICON_WIDTH + ICON_GAP for Tag refs", () => {
		const ref = makeRef({ short_name: "v1.0", ref_type: "Tag" });
		const nodes = [makeNode({ x: 0, y: 0 })];
		const commits = [aCommit({ refs: [ref] })];
		const result = buildRefPills(nodes, commits, pillColumnOf(200));

		expect(result[0].width).toBe(
			28 + ICON_WIDTH + ICON_GAP + PILL_PADDING_X * 2,
		);
	});

	it("pill width includes ICON_WIDTH + ICON_GAP for Stash refs", () => {
		const ref = makeRef({ short_name: "stash@{0}", ref_type: "Stash" });
		const nodes = [makeNode({ x: 0, y: 0 })];
		const commits = [aCommit({ refs: [ref] })];
		const result = buildRefPills(nodes, commits, pillColumnOf(200));

		expect(result[0].width).toBe(
			63 + ICON_WIDTH + ICON_GAP + PILL_PADDING_X * 2,
		);
	});

	it("indexes commits by the node's row, not by position in the array", () => {
		const ref = makeRef({ short_name: "main" });
		const nodes = [makeNode({ x: 0, y: 3 })];
		const commits = [aCommit(), aCommit(), aCommit(), aCommit({ refs: [ref] })];

		const result = buildRefPills(nodes, commits, pillColumnOf(200));

		expect(result).toHaveLength(1);
		expect(result[0].rowIndex).toBe(3);
	});

	describe("at a column with no room for a name beside a count", () => {
		const refs = [
			makeRef({ short_name: "main", is_head: true }),
			makeRef({ short_name: "origin/main", ref_type: "RemoteBranch" }),
		];
		const nameAlone = iconOnlyColumn + ICON_GAP + 28;

		it("keeps the name whole and leaves the count out", () => {
			const [pill] = buildRefPills(
				[makeNode({ x: 0, y: 0 })],
				[aCommit({ refs })],
				pillColumnOf(nameAlone),
			);

			expect({
				label: pill.truncatedLabel,
				count: pill.overflowCount,
			}).toEqual({ label: "main", count: 0 });
		});

		it("cuts a longer name before it leaves the count out", () => {
			const long = makeRef({ short_name: "longbranchname", is_head: true });
			const badge = overflowBadgeWidth(1) + PILL_GAP;

			const [pill] = buildRefPills(
				[makeNode({ x: 0, y: 0 })],
				[aCommit({ refs: [long, ...refs.slice(1)] })],
				pillColumnOf(nameAlone + badge),
			);

			expect({
				label: pill.truncatedLabel,
				count: pill.overflowCount,
			}).toEqual({ label: "l…me", count: 1 });
		});

		it("keeps `HEAD` whole and leaves the count out", () => {
			const badge = overflowBadgeWidth(1) + PILL_GAP;
			const width =
				iconOnlyColumn + ICON_GAP + measureGlyphs("HEAD") + badge - 1;

			const [pill] = buildRefPills(
				[makeNode({ x: 0, y: 0 })],
				[aCommit({ refs: [DETACHED_HEAD, ...refs.slice(1)] })],
				{ ...pillColumnOf(width), measure: measureGlyphs },
			);

			expect({
				label: pill.truncatedLabel,
				count: pill.overflowCount,
			}).toEqual({ label: "HEAD", count: 0 });
		});
	});

	describe("at a column with no room for a label", () => {
		it("draws the pill as its icon alone, capsule whole", () => {
			const commits = [aCommit({ refs: [makeRef({ short_name: "main" })] })];

			const [pill] = buildRefPills(
				[makeNode({ x: 0, y: 0 })],
				commits,
				pillColumnOf(iconOnlyColumn),
			);

			expect({ label: pill.truncatedLabel, width: pill.width }).toEqual({
				label: "",
				width: 2 * PILL_PADDING_X + ICON_WIDTH,
			});
		});
	});
});
