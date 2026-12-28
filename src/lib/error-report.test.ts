import { describe, expect, it } from "vitest";
import { messagesShown } from "../__tests__/helpers/shown-toasts.js";
import {
	errorMessage,
	failureReport,
	reportErrorToast,
} from "./error-report.js";
import { toasts } from "./toast.svelte.js";
import { TrunkError } from "./trunk-error.js";

describe(errorMessage, () => {
	it("returns a native Error's message", () => {
		expect(errorMessage(new Error("plugin disabled"), "Could not read")).toBe(
			"plugin disabled",
		);
	});

	it("returns a TrunkError's message", () => {
		const thrown = new TrunkError({
			code: "dirty_workdir",
			message: "uncommitted changes",
		});

		expect(errorMessage(thrown, "Could not read")).toBe("uncommitted changes");
	});

	it("says what failed before the one line git printed", () => {
		const refused = new TrunkError({
			code: "commit_error",
			message: "fatal: unable to auto-detect email address",
		});

		expect(errorMessage(refused, "Could not commit")).toBe(
			"Could not commit: unable to auto-detect email address",
		);
	});

	it("starts the several lines git printed under what failed", () => {
		const refused = new TrunkError({
			code: "commit_error",
			message: "lint failed: 2 problems\nrun the formatter first",
		});

		expect(errorMessage(refused, "Could not commit")).toBe(
			"Could not commit:\nlint failed: 2 problems\nrun the formatter first",
		);
	});

	it("returns a raw string rejection unchanged", () => {
		expect(errorMessage("clipboard unavailable", "Could not read")).toBe(
			"clipboard unavailable",
		);
	});

	it("returns the fallback for a value carrying no message", () => {
		expect(errorMessage({ code: "no_message_here" }, "Could not read")).toBe(
			"Could not read",
		);
	});

	it.each([
		{ kind: "native error", rejection: new Error() },
		{
			kind: "Trunk error",
			rejection: new TrunkError({ code: "git_error", message: "" }),
		},
		{ kind: "raw string", rejection: "" },
		{ kind: "whitespace", rejection: "  \n" },
	])("uses the fallback for a blank $kind", ({ rejection }) => {
		expect(errorMessage(rejection, "Could not read")).toBe("Could not read");
	});
});

describe(failureReport, () => {
	it("says what failed and then why", () => {
		expect(failureReport("Could not open api", "it is not a folder")).toBe(
			"Could not open api: it is not a folder",
		);
	});

	it("leaves a reason that says what failed to stand alone", () => {
		expect(
			failureReport(
				"Could not open api",
				"Could not connect to delta: it did not answer in time",
			),
		).toBe("Could not connect to delta: it did not answer in time");
	});
});

describe(reportErrorToast, () => {
	it("raises an error toast carrying the message", () => {
		reportErrorToast(
			new TrunkError({ code: "git_conflict", message: "merge conflict" }),
			"Could not merge",
		);

		expect(toasts.items.map((t) => [t.message, t.kind])).toEqual([
			["Could not merge: merge conflict", "error"],
		]);
	});

	it("raises the fallback when the value carries no message", () => {
		reportErrorToast({ code: "git_conflict" }, "Could not merge");

		expect(messagesShown()).toEqual(["Could not merge"]);
	});
});
