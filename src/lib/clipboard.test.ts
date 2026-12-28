import { beforeEach, describe, expect, it } from "vitest";
import { RepositoryReadHost } from "../__tests__/helpers/repository-read-host.js";
import { toastsShown } from "../__tests__/helpers/shown-toasts.js";
import { copySha, copyText } from "./clipboard.js";

let host: RepositoryReadHost;
beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
});

describe(copySha, () => {
	it("copies the full oid to the clipboard", async () => {
		await copySha("abc1234567890");

		expect(host.clipboard.text).toBe("abc1234567890");
	});

	it("confirms the copy with a success toast of the short oid", async () => {
		await copySha("abc1234567890");

		expect(toastsShown()).toEqual([
			{ message: "Copied abc1234", kind: "success" },
		]);
	});
});

describe(copyText, () => {
	it("copies the name to the clipboard", async () => {
		await copyText("feature/login");

		expect(host.clipboard.text).toBe("feature/login");
	});

	it("confirms the copy with a success toast of the whole name", async () => {
		await copyText("feature/login");

		expect(toastsShown()).toEqual([
			{ message: "Copied feature/login", kind: "success" },
		]);
	});
});

describe.each([
	["copySha", () => copySha("abc1234567890")],
	["copyText", () => copyText("feature/login")],
])("%s when the clipboard write fails", (_name, copy) => {
	beforeEach(() => {
		host.clipboard.refuseWrites("plugin disabled");
	});

	it("shows an error toast with the failure message", async () => {
		await copy();

		expect(toastsShown()).toEqual([
			{ message: "Could not copy: plugin disabled", kind: "error" },
		]);
	});

	it("never rejects", async () => {
		await expect(copy()).resolves.toBeUndefined();
	});
});
