import type { MovableSlot, Slot } from "./strip-slots.js";
import { groupForTabDrop, type TrailingTabDrop } from "./tab-drops.js";
import type { TabGroup } from "./tab-strip.js";

const SCROLL_EDGE = 36;
const FASTEST_SCROLL = 960;

export interface Point {
	readonly x: number;
	readonly y: number;
}

interface SlotBounds {
	readonly left: number;
	readonly right: number;
	/** Where the slot is drawn while it still slides to `left`. */
	readonly paintedLeft: number;
}

/** Where the strip and its slots stand on screen, one place for each slot. */
export interface StripGeometry {
	readonly bounds: DOMRect;
	readonly places: readonly SlotBounds[];
	readonly scrollLeft: number;
	/** The space after the last slot, which each other's place already holds. */
	readonly trailingMargin: number;
}

/** What the pointer drags, and where it is. */
export interface Held {
	readonly source: MovableSlot;
	readonly at: Point;
	/** How far into the slot the pointer pressed. */
	readonly grabOffset: number;
}

interface StripScene {
	readonly slots: readonly Slot[];
	readonly groups: readonly TabGroup[];
	readonly geometry: StripGeometry;
}

/** The slots a drag carries, both ends included. */
interface DragRun {
	readonly start: number;
	readonly end: number;
	readonly width: number;
	/** Where the run's leading edge is while the pointer holds it. */
	readonly left: number;
}

interface Landing {
	readonly index: number;
	readonly previous: Slot | null;
	readonly next: Slot | null;
	readonly moved: boolean;
}

interface GroupRail {
	readonly left: number;
	readonly width: number;
	readonly moving: boolean;
}

/** What letting go would do, and how the strip shows it until then. */
export interface Drop {
	readonly landing: Landing | null;
	/** How far each slot that makes way moves, by its key. */
	readonly offsets: ReadonlyMap<string, number>;
	/** The group the dragged slot would be in. */
	readonly group: TabGroup | undefined;
	readonly rail: GroupRail | undefined;
	readonly trailing: TrailingTabDrop;
}

export function projectDrop(scene: StripScene, held: Held): Drop {
	const { slots, groups } = scene;
	const { source } = held;
	const run = dragRun(scene, held);
	const landing = landingOf(scene, held, run);
	const offsets = previewOffsets(scene, landing, run);
	if (source.kind !== "tab" || landing === null) {
		return {
			landing,
			offsets,
			group: source.group,
			rail: undefined,
			trailing: "outside",
		};
	}

	const trailing = joinsGroupBefore(scene, held, { run, landing, offsets })
		? "join-group"
		: "outside";
	const group = groupForTabDrop(groups, { ...landing, trailing });
	const place = scene.geometry.places[slots.indexOf(source)];
	const rail =
		group &&
		projectedRail(scene, group, offsets, {
			key: source.key,
			left: run.left,
			right: run.left + place.right - place.left,
		});

	return { landing, offsets, group, rail, trailing };
}

export function partOfDrag(slot: Slot, source: MovableSlot): boolean {
	return (
		slot.key === source.key ||
		(source.kind === "chip" && slot.group?.id === source.group.id)
	);
}

/** Moves the geometry as a scroll by `distance` moves what is drawn. */
export function scrolledBy(
	geometry: StripGeometry,
	distance: number,
): StripGeometry {
	if (distance === 0) return geometry;

	return {
		...geometry,
		scrollLeft: geometry.scrollLeft + distance,
		places: geometry.places.map(({ left, right, paintedLeft }) => ({
			left: left - distance,
			right: right - distance,
			paintedLeft: paintedLeft - distance,
		})),
	};
}

/** The speed an edge of the strip scrolls it at while a drag is held there, in
 *  pixels a second. */
export function edgeScroll(at: Point, bounds: DOMRect): number {
	if (!inStrip(at, bounds)) return 0;

	const { left, right } = bounds;
	const { x } = at;
	const depth =
		x < (left + right) / 2
			? Math.min(0, x - left - SCROLL_EDGE)
			: Math.max(0, x - right + SCROLL_EDGE);
	return Math.sign(depth) * Math.min(Math.abs(depth) * 20, FASTEST_SCROLL);
}

function inStrip(
	{ x, y }: Point,
	{ left, right, top, bottom }: DOMRect,
): boolean {
	return x >= left && x <= right && y >= top && y <= bottom;
}

function dragRun(
	{ slots, geometry: { bounds, places, trailingMargin } }: StripScene,
	{ source, at, grabOffset }: Held,
): DragRun {
	const start = slots.indexOf(source);
	const end = runEnd(slots, start);
	const right = places[end + 1]?.left ?? places[end].right + trailingMargin;
	const pointer = Math.max(bounds.left, Math.min(at.x, bounds.right));

	return {
		start,
		end,
		width: right - places[start].left,
		left: pointer - grabOffset,
	};
}

/** The last slot that moves with the one at `start`. */
function runEnd(slots: readonly Slot[], start: number): number {
	const first = slots[start];
	if (first.kind === "closed") return start;

	let end = start;
	while (end + 1 < slots.length && partOfDrag(slots[end + 1], first)) end++;
	return end;
}

function landingOf(
	{ slots, geometry: { bounds, places } }: StripScene,
	{ source, at }: Held,
	run: DragRun,
): Landing | null {
	if (!inStrip(at, bounds)) return null;

	let index = slots.length;
	let previous: Slot | null = null;
	let next: Slot | null = null;
	const lastMember = lastMemberElsewhere(slots, source);
	for (let first = 0; first < slots.length; first++) {
		const slot = slots[first];
		if (partOfDrag(slot, source)) continue;

		const last = source.kind === "chip" ? runEnd(slots, first) : first;
		const movesLeft = run.end < first && first <= lastMember;
		const x = movesLeft ? run.left + run.width : at.x;
		if (x < (places[first].left + places[last].right) / 2) {
			next = slot;
			index = first;
			break;
		}

		previous = slots[last];
		first = last;
	}

	const moved =
		previous !== (slots[run.start - 1] ?? null) ||
		next !== (slots[run.end + 1] ?? null);

	return { index, previous, next, moved };
}

/** The last tab that belongs to another group than a dragged tab's own. */
function lastMemberElsewhere(
	slots: readonly Slot[],
	source: MovableSlot,
): number {
	if (source.kind === "chip") return -1;

	return slots.findLastIndex(
		(slot) =>
			slot.kind === "tab" &&
			slot.group !== undefined &&
			slot.group.id !== source.group?.id,
	);
}

/** Whether a tab dropped after a group's last tab joins the group, which it
 *  does while it still overlaps that tab. */
function joinsGroupBefore(
	{ slots, geometry: { places } }: StripScene,
	{ source, at }: Held,
	{
		run,
		landing: { previous },
		offsets,
	}: {
		run: DragRun;
		landing: Landing;
		offsets: ReadonlyMap<string, number>;
	},
): boolean {
	if (previous?.kind !== "tab" || previous.group === undefined) return false;

	const place = places[slots.indexOf(source)];
	const edge = places[slots.indexOf(previous)].right;
	const offset = offsets.get(previous.key) ?? 0;
	const stays = source.group?.id === previous.group.id;
	const probe = stays || offset < 0 ? run.left : at.x;
	const slack = stays ? (place.right - place.left) / 4 : 0;

	return probe <= edge + offset + slack;
}

/** Runs the rail from the group's first slot as drawn to its last, the dragged
 *  tab among them. */
function projectedRail(
	{ slots, geometry: { bounds, places, scrollLeft } }: StripScene,
	group: TabGroup,
	offsets: ReadonlyMap<string, number>,
	held: { key: string; left: number; right: number },
): GroupRail {
	let { left, right } = held;
	let moving = false;
	for (const [index, slot] of slots.entries()) {
		if (slot.key === held.key || slot.group?.id !== group.id) continue;

		const place = places[index];
		const destination = place.left + (offsets.get(slot.key) ?? 0);
		moving ||= Math.abs(place.paintedLeft - destination) > 1;
		left = Math.min(left, place.paintedLeft);
		right = Math.max(right, place.paintedLeft + place.right - place.left);
	}

	const start = Math.max(bounds.left, left);
	return {
		left: start - bounds.left + scrollLeft,
		width: Math.min(bounds.right, right) - start,
		moving,
	};
}

/** Carries the run under the pointer, and slides what it passed into the space
 *  it left. */
function previewOffsets(
	{ slots, geometry: { places } }: StripScene,
	landing: Landing | null,
	{ start, end, width, left }: DragRun,
): ReadonlyMap<string, number> {
	const offsets = new Map<string, number>();
	const shift = (run: { from: number; to: number }, offset: number) => {
		for (const { key } of slots.slice(run.from, run.to)) {
			offsets.set(key, offset);
		}
	};

	shift({ from: start, to: end + 1 }, left - places[start].left);
	if (!landing?.moved) return offsets;

	if (landing.index < start) shift({ from: landing.index, to: start }, width);
	else shift({ from: end + 1, to: landing.index }, -width);

	return offsets;
}
