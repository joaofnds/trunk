import { afterAll, beforeAll, expect, test } from "vitest";
import { SuiteHarness, type VisualHarness } from "./harness.js";
import { isCutShort } from "./measure-element.js";
import { unpublishedPush } from "./push-banner-driver.js";

const LONG_BRANCH =
	"feature/extract_the_review_storage_behind_one_boundary_and_move_every_reader_to_it";

const suite = new SuiteHarness(process.stderr);
let harness: VisualHarness;
beforeAll(async () => {
	harness = await suite.start({ cases: [], pages: 1 });
});
afterAll(() => suite.teardown());

test("keeps a push banner's words clear of its buttons for a long branch name", (context) =>
	harness.open(context, unpublishedPush(LONG_BRANCH), async (banner) => {
		expect(await isCutShort(banner.words)).toBe(false);
		expect(await banner.actions()).toEqual([
			{ name: "Push and Track", whole: true },
			{ name: "Cancel", whole: true },
		]);
	}));
