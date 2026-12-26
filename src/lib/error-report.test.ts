import { describe, expect, it } from "vitest";
import { messagesShown } from "../__tests__/helpers/shown-toasts.js";
import { errorMessage, reportErrorToast } from "./error-report.js";
import { toasts } from "./toast.svelte.js";
import { TrunkError } from "./trunk-error.js";

describe("errorMessage", () => {
	it("returns a native Error's message", () => {
		expect(errorMessage(new Error("plugin disabled"), "fallback")).toBe(
			"plugin disabled",
		);
	});

	it("returns a TrunkError's message", () => {
		const thrown = new TrunkError({
			code: "dirty_workdir",
			message: "uncommitted changes",
		});

		expect(errorMessage(thrown, "fallback")).toBe("uncommitted changes");
	});

	it("returns a raw string rejection unchanged", () => {
		expect(errorMessage("clipboard unavailable", "fallback")).toBe(
			"clipboard unavailable",
		);
	});

	it("returns the fallback for a value carrying no message", () => {
		expect(errorMessage({ code: "no_message_here" }, "fallback")).toBe(
			"fallback",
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
		expect(errorMessage(rejection, "read failed")).toBe("read failed");
	});
});

describe("reportErrorToast", () => {
	it("raises an error toast carrying the message", () => {
		reportErrorToast(
			new TrunkError({ code: "git_conflict", message: "merge conflict" }),
			"Merge failed",
		);

		expect(toasts.items.map((t) => [t.message, t.kind])).toEqual([
			["merge conflict", "error"],
		]);
	});

	it("raises the fallback when the value carries no message", () => {
		reportErrorToast({ code: "git_conflict" }, "Merge failed");

		expect(messagesShown()).toEqual(["Merge failed"]);
	});
});
