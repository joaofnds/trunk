import { screen, within } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import {
	aTab,
	ShownTabStrip,
	tabNamed,
	tabTexts,
} from "../../__tests__/helpers/shown-tab-strip.js";
import type { TabInfo } from "../../lib/tabs/tab-types.js";
import TabBar from "./TabBar.svelte";

/** A tab named `name` for each of the checkouts at `paths`. */
function checkoutsOf(name: string, paths: readonly string[]): TabInfo[] {
	return paths.map((repoPath) => aTab(repoPath, { repoName: name, repoPath }));
}

describe(TabBar, () => {
	describe("with checkouts of one name", () => {
		it("tells each apart by the shortest part of its folder that does", async () => {
			await ShownTabStrip.show({
				tabs: checkoutsOf("api", [
					"/services/api",
					"/work/services/api",
					"/personal/services/api",
					"/build/api",
				]),
			});

			expect(tabTexts()).toEqual([
				"api /services",
				"api work/services",
				"api personal/services",
				"api build",
			]);
		});

		it("names each by its whole path", async () => {
			await ShownTabStrip.show({
				tabs: checkoutsOf("api", ["/services/api", "/work/services/api"]),
			});

			expect(screen.getAllByRole("tab")[1]).toHaveAccessibleName(
				"api, /work/services/api",
			);
		});

		it("draws the name alone once no other tab shares it", async () => {
			const [first, second] = checkoutsOf("api", ["/one/api", "/two/api"]);
			const strip = await ShownTabStrip.show({ tabs: [first, second] });

			await strip.given({ tabs: [first] });

			expect(tabTexts()).toEqual(["api"]);
		});

		it("tells Windows checkouts apart by the drive or shared folder", async () => {
			await ShownTabStrip.show({
				tabs: checkoutsOf("api", [
					"C:\\src\\api",
					"D:\\src\\api",
					"\\\\build\\team\\api",
				]),
			});

			expect(tabTexts()).toEqual(["api C:\\src", "api D:\\src", "api team"]);
		});

		it("tells checkouts on one machine apart by their folders there", async () => {
			await ShownTabStrip.show({
				tabs: checkoutsOf("atlas on delta", [
					"tailnet://delta/atlas",
					"tailnet://delta/charts/atlas",
				]),
			});

			expect(tabTexts()).toEqual(["atlas delta /", "atlas delta charts"]);
		});

		it.each(["production", "prototype"])(
			"keeps %s in view at the end of a long folder's name",
			async (environment) => {
				const name = "server-components-development";
				const pathIn = (last: string) =>
					`/continuous-integration-environment-${last}/shared-organization-services/${name}`;
				await ShownTabStrip.show({
					tabs: checkoutsOf(name, [pathIn("production"), pathIn("prototype")]),
				});

				const tab = tabNamed(`${name}, ${pathIn(environment)}`);

				expect(within(tab).getByText(`…${environment}`)).toBeVisible();
			},
		);

		it.each(["X", "Y"])(
			"cuts a long folder's name down around the %s that tells it apart",
			async (letter) => {
				const pathWith = (middle: string) =>
					`/${"a".repeat(160)}${middle}${"z".repeat(30)}/api`;
				await ShownTabStrip.show({
					tabs: checkoutsOf("api", [pathWith("X"), pathWith("Y")]),
				});

				const folder = within(tabNamed(`api, ${pathWith(letter)}`)).getByText(
					new RegExp(letter),
				);

				expect(folder.textContent?.length).toBeLessThanOrEqual(18);
			},
		);

		it("keeps four long folders distinct when the same endings recur", async () => {
			await ShownTabStrip.show({
				tabs: checkoutsOf("api", [
					"/aaaaaaaaaaSharedDirectoryWithSuffixX/api",
					"/aaaaaaaaaaSharedDirectoryWithSuffixY/api",
					"/bbbbbbbbbbSharedDirectoryWithSuffixX/api",
					"/bbbbbbbbbbSharedDirectoryWithSuffixY/api",
				]),
			});

			expect(new Set(tabTexts()).size).toBe(4);
		});
	});

	it("keeps a long name's ending in view under its full accessible name", async () => {
		const name = "repository-synchronization-worker";
		await ShownTabStrip.show({ tabs: [aTab(name)] });

		expect(within(tabNamed(name)).getByText("-worker")).toBeVisible();
	});
});
