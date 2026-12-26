import { beforeEach, describe, expect, it } from "vitest";
import { aStopOf, LANDED } from "../../__tests__/helpers/outcomes.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { toastsShown } from "../../__tests__/helpers/shown-toasts.js";
import {
	applyStash,
	dropStash,
	isStashing,
	popStash,
	saveStash,
} from "./stash-actions.js";

const STASH = { oid: "stash-0", message: "On main: wip" };

let host: RepositoryReadHost;

beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
	host.accepts("stash_save", "stash_drop");
	host.seedResponse("stash_pop", LANDED);
	host.seedResponse("stash_apply", LANDED);
	host.dialog.confirms();
});

describe("saveStash", () => {
	it("saves the stash under its message and says so", async () => {
		const changed = await saveStash("/repo", { message: "wip" });

		expect(changed).toBe(true);
		expect(host.sent("stash_save")).toEqual([
			{
				path: "/repo",
				message: "wip",
			},
		]);
		expect(toastsShown()).toEqual([
			{ kind: "success", message: "Stash created" },
		]);
	});

	it("reports why the stash was not saved in an error toast", async () => {
		host.refuses("stash_save", {
			code: "nothing_to_stash",
			message: "Nothing to stash, stage changes first.",
		});

		const changed = await saveStash("/repo", { message: "" });

		expect(changed).toBe(false);
		expect(toastsShown()).toEqual([
			{ kind: "error", message: "Nothing to stash, stage changes first." },
		]);
	});

	it("is stashing the repository until its stash settles", async () => {
		const reply = host.holdNextReply("stash_save");

		const saving = saveStash("/repo", { message: "" });
		const during = isStashing("/repo");
		reply.release();
		await saving;

		expect(during).toBe(true);
		expect(isStashing("/repo")).toBe(false);
	});

	it("leaves a second save to the stash already being made", async () => {
		const reply = host.holdNextReply("stash_save");
		const first = saveStash("/repo", { message: "" });

		const second = await saveStash("/repo", { message: "other" });
		reply.release();
		await first;

		expect(second).toBe(false);
		expect(host.sent("stash_save")).toHaveLength(1);
		expect(toastsShown()).toEqual([
			{ kind: "success", message: "Stash created" },
		]);
	});

	it("saves a stash of another repository meanwhile", async () => {
		const reply = host.holdNextReply("stash_save");
		const first = saveStash("/repo", { message: "" });

		const second = await saveStash("/other", { message: "" });
		reply.release();
		await first;

		expect(second).toBe(true);
		expect(host.sent("stash_save")).toHaveLength(2);
	});
});

describe("popStash", () => {
	it("pops the stash and says so", async () => {
		await popStash("/repo", { oid: "stash-0" });

		expect(host.sent("stash_pop")).toEqual([
			{
				path: "/repo",
				oid: "stash-0",
			},
		]);
		expect(toastsShown()).toEqual([
			{ kind: "success", message: "Stash popped" },
		]);
	});

	it("says a stash that stopped on a conflict stays in the list", async () => {
		host.seedResponse("stash_pop", aStopOf("stash"));

		await popStash("/repo", { oid: "stash-0" });

		expect(toastsShown()).toEqual([
			{
				kind: "error",
				message:
					"Stash applied with conflicts. Resolve conflicts before continuing. Note: stash was NOT removed.",
			},
		]);
	});

	it("reports why the stash would not pop in an error toast", async () => {
		host.refuses("stash_pop", {
			code: "stash_not_found",
			message: "The stash is gone.",
		});

		await popStash("/repo", { oid: "stash-0" });

		expect(toastsShown()).toEqual([
			{ kind: "error", message: "The stash is gone." },
		]);
	});
});

describe("applyStash", () => {
	it("applies the stash and says so", async () => {
		await applyStash("/repo", { oid: "stash-0" });

		expect(host.sent("stash_apply")).toEqual([
			{
				path: "/repo",
				oid: "stash-0",
			},
		]);
		expect(toastsShown()).toEqual([
			{ kind: "success", message: "Stash applied" },
		]);
	});

	it("says a stash that stopped on a conflict has to be resolved", async () => {
		host.seedResponse("stash_apply", aStopOf("stash"));

		await applyStash("/repo", { oid: "stash-0" });

		expect(toastsShown()).toEqual([
			{
				kind: "error",
				message:
					"Stash applied with conflicts. Resolve conflicts before continuing",
			},
		]);
	});

	it("reports why the stash would not apply in an error toast", async () => {
		host.refuses("stash_apply", {
			code: "stash_not_found",
			message: "The stash is gone.",
		});

		await applyStash("/repo", { oid: "stash-0" });

		expect(toastsShown()).toEqual([
			{ kind: "error", message: "The stash is gone." },
		]);
	});
});

describe("dropStash", () => {
	it("drops the stash once the user agrees and says so", async () => {
		await dropStash("/repo", STASH);

		expect(host.dialog.questions).toEqual([
			'Drop stash "On main: wip"? This cannot be undone.',
		]);
		expect(host.dialog.confirmButtons).toEqual(["Drop"]);
		expect(host.sent("stash_drop")).toEqual([
			{
				path: "/repo",
				oid: "stash-0",
			},
		]);
		expect(toastsShown()).toEqual([
			{ kind: "success", message: "Stash dropped" },
		]);
	});

	it("keeps the stash when the user declines", async () => {
		host.dialog.dismisses();

		await dropStash("/repo", STASH);

		expect(host.sent("stash_drop")).toEqual([]);
		expect(toastsShown()).toEqual([]);
	});

	it("asks with the message flattened, so it cannot add lines to the question", async () => {
		await dropStash("/repo", { oid: "stash-0", message: "wip Yes" });

		expect(host.dialog.questions[0]).toBe(
			'Drop stash "wip�Yes"? This cannot be undone.',
		);
	});

	it("reports in an error toast when the question cannot be asked", async () => {
		host.dialog.refuses("dialog plugin unavailable");

		await dropStash("/repo", STASH);

		expect(host.sent("stash_drop")).toEqual([]);
		expect(toastsShown()).toEqual([
			{ kind: "error", message: "dialog plugin unavailable" },
		]);
	});

	it("reports why the drop failed in an error toast", async () => {
		host.refuses("stash_drop", {
			code: "stash_not_found",
			message: "The stash is gone.",
		});

		await dropStash("/repo", STASH);

		expect(toastsShown()).toEqual([
			{ kind: "error", message: "The stash is gone." },
		]);
	});
});
