import { describe, expect, it } from "vitest";
import {
	EVERYTHING_VISIBLE,
	type GroupState,
	groupState,
	hideableNames,
	sameVisibility,
	withHidden,
} from "./ref-visibility.js";

const topic = "refs/remotes/origin/topic";
const forkTopic = "refs/remotes/origin-fork/topic";

// A group toggle is a bulk action over the rows it covers, never a flag of its own. Every
// row's own entry is the whole state, so nothing can be hidden by a rule the row does not
// show, and the group icon always agrees with the rows under it.
describe("withHidden", () => {
	it("hides every member of the group", () => {
		expect(
			withHidden([], { members: [topic, forkTopic], hidden: true }),
		).toEqual([topic, forkTopic]);
	});

	it("leaves what is already hidden where it was", () => {
		expect(
			withHidden([forkTopic], { members: [topic, forkTopic], hidden: true }),
		).toEqual([forkTopic, topic]);
	});

	it("leaves a ref outside the group alone", () => {
		expect(
			withHidden([forkTopic, topic], { members: [topic], hidden: false }),
		).toEqual([forkTopic]);
	});

	// The defect this replaced: a section flag left a row's own state invisible and
	// unreachable, so showing the section resurrected rows the user had hidden.
	it("showing a group leaves nothing hidden behind it", () => {
		const allHidden = withHidden([topic], {
			members: [topic, forkTopic],
			hidden: true,
		});

		expect(
			withHidden(allHidden, { members: [topic, forkTopic], hidden: false }),
		).toEqual([]);
	});
});

// The group icon reports what the rows under it actually are, so it can never contradict
// them.
describe("groupState", () => {
	it.each<[GroupState, string[]]>([
		["none", []],
		["some", [topic]],
		["all", [topic, forkTopic]],
	])("is %s with %j hidden", (state, hidden) => {
		expect(groupState(new Set(hidden), [topic, forkTopic])).toBe(state);
	});

	// An empty group has nothing hidden, so its toggle offers to hide.
	it("is none for an empty group", () => {
		expect(groupState(new Set([topic]), [])).toBe<GroupState>("none");
	});
});

describe("hideableNames", () => {
	it("leaves out HEAD's own branch", () => {
		const head = { refName: "refs/heads/main", isHead: true };
		const other = { refName: "refs/heads/other", isHead: false };

		expect(hideableNames([head, other])).toEqual(["refs/heads/other"]);
	});
});

describe("sameVisibility", () => {
	// A value read back from prefs is a different object with the same fields, so this
	// has to compare fields rather than identity.
	it("holds for a distinct object that hides the same", () => {
		expect(
			sameVisibility(EVERYTHING_VISIBLE, { hiddenRefs: [], hiddenStashes: [] }),
		).toBe(true);
	});

	it.each([
		["ref", { ...EVERYTHING_VISIBLE, hiddenRefs: [topic] }],
		["stash", { ...EVERYTHING_VISIBLE, hiddenStashes: ["abc"] }],
	])("fails once a %s is hidden", (_kind, hidden) => {
		expect(sameVisibility(EVERYTHING_VISIBLE, hidden)).toBe(false);
	});
});
