import { describe, expect, it } from "vitest";
import { failedForNoConnection } from "./no-connection.js";

describe(failedForNoConnection, () => {
	it.each([
		{
			code: "machine_not_connected",
			message: "Not connected to delta.",
		},
		{
			code: "connection_ended",
			message: "The connection to delta ended before it answered.",
		},
	])("is true of a command rejected as $code", (rejection) => {
		expect(failedForNoConnection(rejection)).toBe(true);
	});

	it("is false of a command its machine rejected", () => {
		const rejection = { code: "git_bare_repo", message: "bare repository" };

		expect(failedForNoConnection(rejection)).toBe(false);
	});

	it("is false of a rejection that carries no code", () => {
		expect(failedForNoConnection("Not connected to delta.")).toBe(false);
	});
});
