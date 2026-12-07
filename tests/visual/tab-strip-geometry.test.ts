import { afterAll, beforeAll, expect, test } from "vitest";
import type { TabGroup } from "../../src/lib/tab-groups.js";
import type { RepoSpec } from "../app/harness/host-client.js";
import {
	RESTORED_TAB_ID,
	SuiteHarness,
	type VisualHarness,
} from "./harness.js";

const REPO: RepoSpec = {
	steps: [
		{ step: "file", path: "readme.md", content: "readme" },
		{ step: "commit", message: "Add readme" },
	],
};

const suite = new SuiteHarness();
let harness: VisualHarness;
beforeAll(async () => {
	harness = await suite.start({ cases: [], pages: 1 });
});
afterAll(() => suite.teardown());

test("leaves no room beside a short group chip before the group's first tab", async (context) => {
	const unnamed: TabGroup = {
		id: "unnamed",
		name: "",
		color: 0,
		folded: false,
		members: [RESTORED_TAB_ID],
	};

	const room = await harness.inspectTabStrip(REPO, [unnamed], context, (page) =>
		page.locator(".strip-slot.head").evaluate((slot) => {
			const chip = slot.firstElementChild;
			if (!chip) throw new Error("the group's slot holds no chip");
			const style = getComputedStyle(slot);
			const padding =
				Number.parseFloat(style.paddingLeft) +
				Number.parseFloat(style.paddingRight);
			return (
				slot.getBoundingClientRect().width -
				chip.getBoundingClientRect().width -
				padding
			);
		}),
	);

	expect(room).toBeCloseTo(0, 0);
});
