import { describe, expect, it } from "vitest";
import {
	type DetailPane,
	historyPlacement,
	NARROWEST_BESIDE,
} from "./file-history-placement.js";

const COMMIT: DetailPane = {
	holds: "commit",
	open: true,
	width: 360,
	resolvingConflict: false,
};

describe("historyPlacement", () => {
	it("opens the history beside the code, in the pane a commit's details hold", () => {
		expect(historyPlacement(COMMIT)).toBe("beside");
	});

	it("opens it beside a comparison too", () => {
		expect(historyPlacement({ ...COMMIT, holds: "comparison" })).toBe("beside");
	});

	it.each<[string, Partial<DetailPane>]>([
		["holds the draft and staging controls", { holds: "draft" }],
		["is closed", { open: false }],
		["is too narrow to read a change in", { width: NARROWEST_BESIDE - 1 }],
		["sits beside a conflict being resolved", { resolvingConflict: true }],
	])("opens it below the code where the pane %s", (_, pane) => {
		expect(historyPlacement({ ...COMMIT, ...pane })).toBe("below");
	});
});
