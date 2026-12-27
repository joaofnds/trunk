import { describe, expect, test } from "vitest";
import { isAccepted } from "./accepted-baselines.js";

describe(isAccepted, () => {
	test("refuses every baseline when the run accepts none", () => {
		const accepted = isAccepted("catalog", { accepting: undefined });

		expect(accepted).toBe(false);
	});

	test("takes any baseline when the run accepts all", () => {
		const accepted = isAccepted("staging-footer__rebase", { accepting: "all" });

		expect(accepted).toBe(true);
	});

	describe("when the run accepts the catalog", () => {
		test("takes the catalog's baseline", () => {
			const accepted = isAccepted("catalog", { accepting: "catalog" });

			expect(accepted).toBe(true);
		});

		test("refuses another baseline", () => {
			const accepted = isAccepted("staging-footer__rebase", {
				accepting: "catalog",
			});

			expect(accepted).toBe(false);
		});
	});
});
