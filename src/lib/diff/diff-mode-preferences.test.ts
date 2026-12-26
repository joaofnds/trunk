import { beforeEach, describe, expect, it } from "vitest";
import { FakePreferences } from "../../__tests__/helpers/fake-preferences.js";
import {
	contentModePreference,
	layoutModePreference,
} from "./diff-mode-preferences.js";

let preferences: FakePreferences;
beforeEach(() => {
	preferences = FakePreferences.install();
});

describe("the content mode preference", () => {
	it("starts on hunks", async () => {
		expect(await contentModePreference.read()).toBe("hunk");
	});

	it("reads the mode saved", async () => {
		await contentModePreference.save("full");

		expect(await contentModePreference.read()).toBe("full");
	});
});

describe("the layout mode preference", () => {
	it("starts inline", async () => {
		expect(await layoutModePreference.read()).toBe("inline");
	});

	it("reads the mode saved", async () => {
		await layoutModePreference.save("split");

		expect(await layoutModePreference.read()).toBe("split");
	});
});

describe("when both modes were one setting", () => {
	it.each([
		{ together: "full", content: "full", layout: "inline" },
		{ together: "split", content: "hunk", layout: "split" },
		{ together: "hunk", content: "hunk", layout: "inline" },
	])("reads $together for both", async ({ together, content, layout }) => {
		preferences.saved.set("diff_view_mode", together);

		expect(await contentModePreference.read()).toBe(content);
		expect(await layoutModePreference.read()).toBe(layout);
	});

	it("prefers a mode saved since", async () => {
		preferences.saved.set("diff_view_mode", "split");
		preferences.saved.set("diff_layout_mode", "inline");

		expect(await layoutModePreference.read()).toBe("inline");
	});
});
