import { describe, expect, it } from "vitest";
import type { LaneColor } from "../lane-color.js";
import { closeGroup, forgetGroup } from "./closed-groups.js";
import {
	gatherMachines,
	type MachineMemory,
	machinePlacement,
	NO_MACHINES,
	noteArranged,
	noteUngrouped,
	type Placement,
	placeOnMachine,
	rememberedColors,
} from "./machine-groups.js";
import {
	addToNewGroup,
	recolorGroup,
	toggleFold,
	ungroup,
} from "./tab-groups.js";
import type { TabGroup, TabStrip } from "./tab-strip.js";

interface Tab {
	readonly id: string;
	readonly repoPath: string | null;
}

const on = (machine: string, repository: string) =>
	`tailnet://${machine}/home/me/${repository}`;

function stripOf(tabs: Record<string, string | null>): TabStrip<Tab> {
	return {
		tabs: Object.entries(tabs).map(([id, repoPath]) => ({ id, repoPath })),
		groups: [],
		closed: [],
	};
}

function group(
	id: string,
	members: readonly string[],
	color: LaneColor = 0,
): TabGroup {
	return { id, name: id, color, folded: false, members };
}

function withGroups(
	strip: TabStrip<Tab>,
	...groups: readonly TabGroup[]
): TabStrip<Tab> {
	return { ...strip, groups };
}

function remembering(
	machines: Record<string, { group: string; color: LaneColor }>,
	more: Partial<MachineMemory> = {},
): MachineMemory {
	return {
		...NO_MACHINES,
		groups: Object.entries(machines).map(([machine, { group, color }]) => ({
			machine,
			group,
			color,
		})),
		...more,
	};
}

const order = (strip: TabStrip<Tab>) => strip.tabs.map(({ id }) => id);

describe("machinePlacement", () => {
	const delta = remembering({ delta: { group: "delta-tabs", color: 3 } });

	it("makes a group for a machine that has none", () => {
		const strip = stripOf({ a: on("delta", "atlas") });

		const placement = machinePlacement({ strip, memory: NO_MACHINES }, "a", {
			path: on("delta", "atlas"),
			grouping: true,
		});

		expect(placement).toEqual<Placement>({ kind: "make", machine: "delta" });
	});

	it("joins the machine's open group", () => {
		const strip = withGroups(
			stripOf({ a: on("delta", "atlas"), b: on("delta", "web") }),
			group("delta-tabs", ["a"]),
		);

		const placement = machinePlacement({ strip, memory: delta }, "b", {
			path: on("delta", "web"),
			grouping: true,
		});

		expect(placement).toEqual<Placement>({ kind: "join", group: "delta-tabs" });
	});

	it("reopens the machine's closed group", () => {
		const open = withGroups(
			stripOf({ a: on("delta", "atlas"), b: on("delta", "web") }),
			group("delta-tabs", ["a"]),
		);
		const strip = closeGroup(open, "delta-tabs");

		const placement = machinePlacement({ strip, memory: delta }, "b", {
			path: on("delta", "web"),
			grouping: true,
		});

		expect(placement).toEqual<Placement>({
			kind: "reopen",
			group: "delta-tabs",
		});
	});

	it("makes a group again once the machine's group is forgotten", () => {
		const open = withGroups(
			stripOf({ a: on("delta", "atlas"), b: on("delta", "web") }),
			group("delta-tabs", ["a"]),
		);
		const strip = forgetGroup(closeGroup(open, "delta-tabs"), "delta-tabs");

		const placement = machinePlacement({ strip, memory: delta }, "b", {
			path: on("delta", "web"),
			grouping: true,
		});

		expect(placement).toEqual<Placement>({ kind: "make", machine: "delta" });
	});

	it("keeps a tab in its machine's group", () => {
		const strip = withGroups(
			stripOf({ a: on("delta", "atlas") }),
			group("delta-tabs", ["a"]),
		);

		const placement = machinePlacement({ strip, memory: delta }, "a", {
			path: on("delta", "web"),
			grouping: true,
		});

		expect(placement).toEqual<Placement>({ kind: "stay" });
	});

	it("leaves a repository on this machine where it opened", () => {
		const strip = stripOf({ a: "/home/me/atlas" });

		const placement = machinePlacement({ strip, memory: delta }, "a", {
			path: "/home/me/atlas",
			grouping: true,
		});

		expect(placement).toEqual<Placement>({ kind: "stay" });
	});

	it("keeps a tab in a group the user made", () => {
		const strip = withGroups(
			stripOf({ a: "/home/me/atlas" }),
			group("project", ["a"]),
		);

		const placement = machinePlacement({ strip, memory: delta }, "a", {
			path: on("delta", "atlas"),
			grouping: true,
		});

		expect(placement).toEqual<Placement>({ kind: "stay" });
	});

	describe("when a machine's group holds a tab that opens another repository", () => {
		const strip = withGroups(
			stripOf({ a: on("delta", "atlas") }),
			group("delta-tabs", ["a"]),
		);

		it("takes a repository on this machine out of the group", () => {
			const placement = machinePlacement({ strip, memory: delta }, "a", {
				path: "/home/me/atlas",
				grouping: true,
			});

			expect(placement).toEqual<Placement>({ kind: "leave" });
		});

		it("moves a repository on another machine to that machine's group", () => {
			const placement = machinePlacement({ strip, memory: delta }, "a", {
				path: on("echo", "atlas"),
				grouping: true,
			});

			expect(placement).toEqual<Placement>({ kind: "make", machine: "echo" });
		});

		it("takes it out of the group with grouping off", () => {
			const placement = machinePlacement({ strip, memory: delta }, "a", {
				path: on("echo", "atlas"),
				grouping: false,
			});

			expect(placement).toEqual<Placement>({ kind: "leave" });
		});
	});

	describe("when the user's arrangement wins", () => {
		const strip = stripOf({ a: on("delta", "atlas") });

		it("leaves the tab where it opened with grouping off", () => {
			const placement = machinePlacement({ strip, memory: NO_MACHINES }, "a", {
				path: on("delta", "atlas"),
				grouping: false,
			});

			expect(placement).toEqual<Placement>({ kind: "stay" });
		});

		it("leaves the tab where it opened for a machine the user ungrouped", () => {
			const memory = { ...delta, ungrouped: ["delta"] };

			const placement = machinePlacement({ strip, memory }, "a", {
				path: on("delta", "atlas"),
				grouping: true,
			});

			expect(placement).toEqual<Placement>({ kind: "stay" });
		});

		it("leaves a repository the user placed outside its machine's group", () => {
			const memory = { ...delta, placed: [on("delta", "atlas")] };

			const placement = machinePlacement({ strip, memory }, "a", {
				path: on("delta", "atlas"),
				grouping: true,
			});

			expect(placement).toEqual<Placement>({ kind: "stay" });
		});
	});
});

describe("placeOnMachine", () => {
	it("makes a group named after the machine and remembers it", () => {
		const strip = stripOf({ x: "/home/me/x", a: on("delta", "atlas") });

		const placed = placeOnMachine(
			{ strip, memory: NO_MACHINES },
			"a",
			{ kind: "make", machine: "delta" },
			() => "g1",
		);

		expect(placed.strip.groups).toEqual([
			{ id: "g1", name: "delta", color: 0, folded: false, members: ["a"] },
		]);
		expect(placed.memory.groups).toEqual([
			{ machine: "delta", group: "g1", color: 0 },
		]);
	});

	it("gives a new machine a color no group, closed group or machine holds", () => {
		const strip = withGroups(
			stripOf({ p: "/home/me/p", a: on("delta", "atlas") }),
			group("project", ["p"], 0),
		);
		const memory = remembering({ echo: { group: "gone", color: 1 } });

		const placed = placeOnMachine(
			{ strip, memory },
			"a",
			{ kind: "make", machine: "delta" },
			() => "g1",
		);

		expect(placed.strip.groups.at(-1)?.color).toBe(2);
	});

	it("gives a machine back the color it keeps", () => {
		const strip = stripOf({ a: on("delta", "atlas") });
		const memory = remembering({ delta: { group: "gone", color: 5 } });

		const placed = placeOnMachine(
			{ strip, memory },
			"a",
			{ kind: "make", machine: "delta" },
			() => "g1",
		);

		expect(placed.strip.groups[0].color).toBe(5);
		expect(placed.memory.groups).toEqual([
			{ machine: "delta", group: "g1", color: 5 },
		]);
	});

	it("puts a joining tab at the group's end and unfolds the group", () => {
		const strip = toggleFold(
			withGroups(
				stripOf({
					b: on("delta", "web"),
					a: on("delta", "atlas"),
					c: on("delta", "api"),
				}),
				group("delta-tabs", ["a", "c"]),
			),
			"delta-tabs",
		);

		const placed = placeOnMachine(
			{ strip, memory: NO_MACHINES },
			"b",
			{ kind: "join", group: "delta-tabs" },
			() => "unused",
		);

		expect(order(placed.strip)).toEqual(["a", "c", "b"]);
		expect(placed.strip.groups).toEqual([
			{ ...group("delta-tabs", ["a", "c", "b"]), folded: false },
		]);
	});

	it("takes a leaving tab out of its group", () => {
		const strip = withGroups(
			stripOf({ a: on("delta", "atlas"), b: "/home/me/b" }),
			group("delta-tabs", ["a", "b"]),
		);

		const placed = placeOnMachine(
			{ strip, memory: NO_MACHINES },
			"b",
			{ kind: "leave" },
			() => "unused",
		);

		expect(placed.strip.groups).toEqual([group("delta-tabs", ["a"])]);
	});
});

describe("noteArranged", () => {
	const delta = remembering({ delta: { group: "delta-tabs", color: 3 } });
	const atlas = on("delta", "atlas");
	const inGroup = withGroups(
		stripOf({ a: atlas, b: on("delta", "web") }),
		group("delta-tabs", ["a", "b"], 3),
	);
	const outside = withGroups(
		stripOf({ b: on("delta", "web"), a: atlas }),
		group("delta-tabs", ["b"], 3),
	);

	it("remembers a repository moved out of its machine's group", () => {
		const memory = noteArranged(delta, inGroup, outside);

		expect(memory.placed).toEqual([atlas]);
	});

	it("forgets the choice once the repository moves back", () => {
		const memory = noteArranged(
			{ ...delta, placed: [atlas] },
			outside,
			inGroup,
		);

		expect(memory.placed).toEqual([]);
	});

	it("keeps the color the user gave a machine's group", () => {
		const memory = noteArranged(
			delta,
			inGroup,
			recolorGroup(inGroup, "delta-tabs", 6),
		);

		expect(memory.groups).toEqual([
			{ machine: "delta", group: "delta-tabs", color: 6 },
		]);
	});

	it("remembers nothing for a move inside one group", () => {
		const swapped = withGroups(
			stripOf({ b: on("delta", "web"), a: atlas }),
			group("delta-tabs", ["b", "a"], 3),
		);

		const memory = noteArranged(delta, inGroup, swapped);

		expect(memory).toBe(delta);
	});

	it("remembers nothing for a repository on this machine", () => {
		const before = stripOf({ a: "/home/me/a" });
		const after = addToNewGroup(before, { tabId: "a", groupId: "project" }, []);

		const memory = noteArranged(delta, before, after);

		expect(memory).toBe(delta);
	});

	it("remembers nothing for a machine the user ungrouped", () => {
		const ungrouped = { ...delta, ungrouped: ["delta"] };

		const memory = noteArranged(
			ungrouped,
			inGroup,
			ungroup(inGroup, "delta-tabs"),
		);

		expect(memory).toBe(ungrouped);
	});

	it("remembers nothing for the tabs of a group that closes", () => {
		const closed = closeGroup(inGroup, "delta-tabs");

		const memory = noteArranged(delta, inGroup, closed);

		expect(memory).toBe(delta);
	});

	it("remembers nothing for the color of a group the user made", () => {
		const project = withGroups(stripOf({ a: atlas }), group("project", ["a"]));

		const memory = noteArranged(
			delta,
			project,
			recolorGroup(project, "project", 6),
		);

		expect(memory).toBe(delta);
	});
});

describe("noteUngrouped", () => {
	const delta = remembering({ delta: { group: "delta-tabs", color: 3 } });

	it("stops Trunk making a group for a machine whose group the user ungrouped", () => {
		expect(noteUngrouped(delta, "delta-tabs").ungrouped).toEqual(["delta"]);
	});

	it("remembers nothing for a group the user made", () => {
		expect(noteUngrouped(delta, "project")).toBe(delta);
	});
});

describe("rememberedColors", () => {
	it("lists the color each machine keeps", () => {
		const memory = remembering({
			delta: { group: "d", color: 3 },
			echo: { group: "e", color: 1 },
		});

		expect(rememberedColors(memory)).toEqual([3, 1]);
	});
});

describe("gatherMachines", () => {
	const ids = () => {
		let next = 0;
		return () => `g${++next}`;
	};

	it("gathers each machine's tabs into its group at the machine's first tab", () => {
		const strip = stripOf({
			l: "/home/me/local",
			d1: on("delta", "atlas"),
			e1: on("echo", "web"),
			d2: on("delta", "api"),
		});

		const gathered = gatherMachines(
			{ strip, memory: NO_MACHINES },
			true,
			ids(),
		);

		expect(order(gathered.strip)).toEqual(["l", "d1", "d2", "e1"]);
		expect(gathered.strip.groups).toEqual([
			{
				id: "g1",
				name: "delta",
				color: 0,
				folded: false,
				members: ["d1", "d2"],
			},
			{ id: "g2", name: "echo", color: 1, folded: false, members: ["e1"] },
		]);
		expect(gathered.memory.groups).toEqual([
			{ machine: "delta", group: "g1", color: 0 },
			{ machine: "echo", group: "g2", color: 1 },
		]);
	});

	it("leaves a tab the user grouped where it is", () => {
		const strip = withGroups(
			stripOf({ d1: on("delta", "atlas"), d2: on("delta", "api") }),
			group("project", ["d1"], 4),
		);

		const gathered = gatherMachines(
			{ strip, memory: NO_MACHINES },
			true,
			ids(),
		);

		expect(gathered.strip.groups).toEqual([
			group("project", ["d1"], 4),
			{ id: "g1", name: "delta", color: 0, folded: false, members: ["d2"] },
		]);
	});

	it("gathers nothing with grouping off", () => {
		const strip = stripOf({ d1: on("delta", "atlas") });

		const gathered = gatherMachines(
			{ strip, memory: NO_MACHINES },
			false,
			ids(),
		);

		expect(gathered).toEqual({ strip, memory: NO_MACHINES });
	});
});
