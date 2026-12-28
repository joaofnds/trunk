import { beforeEach, describe, expect, it } from "vitest";
import { aBranchName } from "../../__tests__/helpers/git-names.js";
import {
	aBranchRef,
	aRemoteBranchRef,
} from "../../__tests__/helpers/refs/shown-refs.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import {
	errorsShown,
	toastsShown,
} from "../../__tests__/helpers/shown-toasts.js";
import { checkOutDetached, checkOutRef, createBranch } from "./checkout.js";

const COMMIT = { oid: "c".repeat(40), short_oid: "ccccccc" };
const DETACHING =
	"Checkout this commit in detached HEAD mode? You won't be on any branch.";

let host: RepositoryReadHost;

beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
	host.accepts("checkout_branch", "checkout_commit", "create_branch");
});

describe(checkOutRef, () => {
	it("asks nothing when every commit is on a branch or tag", async () => {
		await checkOutRef("/repo", aBranchRef("main"));

		expect(host.dialog.questions).toEqual([]);
	});

	describe("when it would leave commits behind", () => {
		it.each([
			[
				1,
				"1 commit here is on no branch or tag, and checking out 'main' leaves it behind. To keep it, create a branch here first.",
			],
			[
				2,
				"2 commits here are on no branch or tag, and checking out 'main' leaves them behind. To keep them, create a branch here first.",
			],
		])("asks, saying how many (%i)", async (left, question) => {
			host.seedResponse("commits_left_behind", left);

			await checkOutRef("/repo", aBranchRef("main"));

			expect(host.dialog.questions).toEqual([question]);
		});

		it("stays where it is when the user cancels", async () => {
			host.seedResponse("commits_left_behind", 2);

			const outcome = await checkOutRef("/repo", aBranchRef("main"));

			expect(outcome).toBe("declined");
			expect(host.count("checkout_branch")).toBe(0);
		});

		it("checks the branch out when the user goes ahead", async () => {
			host.seedResponse("commits_left_behind", 2);
			host.dialog.confirms();

			const outcome = await checkOutRef("/repo", aBranchRef("main"));

			expect(outcome).toBe("checked-out");
			expect(host.count("checkout_branch")).toBe(1);
		});

		it("asks before a remote branch too", async () => {
			host.seedResponse("commits_left_behind", 2);

			const outcome = await checkOutRef(
				"/repo",
				aRemoteBranchRef("origin/topic"),
			);

			expect(outcome).toBe("declined");
			expect(host.count("checkout_remote_branch")).toBe(0);
		});
	});

	it("asks when the commits cannot be counted", async () => {
		host.refuses("commits_left_behind", {
			code: "git_error",
			message: "object not found",
		});

		await checkOutRef("/repo", aBranchRef("main"));

		expect(host.dialog.questions).toEqual([
			"Trunk could not check whether checking out 'main' leaves commits behind that no branch or tag contains.",
		]);
		expect(errorsShown()).toEqual([]);
	});
});

describe("when edits are in the way", () => {
	const IN_THE_WAY = {
		code: "dirty_workdir",
		message:
			"Checking this out would overwrite your uncommitted changes to a.txt.",
	} as const;

	it("asks to stash them and bring them along", async () => {
		host.refusesNext("checkout_branch", IN_THE_WAY);

		await checkOutRef("/repo", aBranchRef("main"));

		expect(host.dialog.questions).toEqual([
			`${IN_THE_WAY.message}\n\nTrunk can stash all your changes, check out 'main' and put them back there. If they conflict with it, the stash is kept.`,
		]);
		expect(host.dialog.confirmButtons).toEqual(["Bring Changes Along"]);
	});

	it("leaves everything as it is when the user cancels", async () => {
		host.refusesNext("checkout_branch", IN_THE_WAY);

		const outcome = await checkOutRef("/repo", aBranchRef("main"));

		expect(outcome).toBe("declined");
		expect(host.count("checkout_branch")).toBe(1);
		expect(toastsShown()).toEqual([]);
	});

	it("brings them along to a branch when the user goes ahead", async () => {
		host.refusesNext("checkout_branch", IN_THE_WAY);
		host.dialog.confirms();

		const outcome = await checkOutRef("/repo", aBranchRef("main"));

		expect(outcome).toBe("checked-out");
		expect(host.sent("checkout_branch").at(-1)).toEqual({
			path: "/repo",
			branchName: "main",
			editsInTheWay: "autostash",
		});
	});

	it("brings them along to a remote branch", async () => {
		host.seedResponse("checkout_remote_branch", aBranchName("topic"));
		host.refusesNext("checkout_remote_branch", IN_THE_WAY);
		host.dialog.confirms();

		await checkOutRef("/repo", aRemoteBranchRef("origin/topic"));

		expect(toastsShown()).toEqual([
			{ message: "Checked out topic", kind: "success" },
		]);
		expect(host.sent("checkout_remote_branch").at(-1)).toMatchObject({
			editsInTheWay: "autostash",
		});
	});

	it("brings them along to a commit", async () => {
		host.refusesNext("checkout_commit", IN_THE_WAY);
		host.dialog.confirms();

		await checkOutDetached("/repo", COMMIT);

		expect(host.sent("checkout_commit").at(-1)).toMatchObject({
			editsInTheWay: "autostash",
		});
	});

	it("brings them along to a new branch", async () => {
		host.refusesNext("create_branch", IN_THE_WAY);
		host.dialog.confirms();

		const outcome = await createBranch("/repo", {
			name: "fresh",
			fromOid: COMMIT.oid,
		});

		expect(outcome).toBe("checked-out");
		expect(host.sent("create_branch").at(-1)).toMatchObject({
			editsInTheWay: "autostash",
		});
	});

	it("keeps the form of a new branch open when the user cancels", async () => {
		host.refusesNext("create_branch", IN_THE_WAY);

		const outcome = await createBranch("/repo", {
			name: "fresh",
			fromOid: COMMIT.oid,
		});

		expect(outcome).toBe("declined");
	});

	it("says so when they conflict once the branch is checked out", async () => {
		const message =
			"Checked out, but putting your changes back conflicted. Resolve the conflicts before continuing.";
		host.refuses("checkout_branch", { code: "autostash_conflict", message });

		const outcome = await checkOutRef("/repo", aBranchRef("main"));

		expect(outcome).toBe("checked-out");
		expect(errorsShown()).toEqual([message]);
	});
});

describe(checkOutDetached, () => {
	it("says the user ends up on no branch", async () => {
		await checkOutDetached("/repo", COMMIT);

		expect(host.dialog.questions).toEqual([
			`${DETACHING} Create a branch afterward to save your work.`,
		]);
	});

	it("counts what is left once HEAD is on that commit", async () => {
		await checkOutDetached("/repo", COMMIT);

		expect(host.sent("commits_left_behind")).toEqual([
			{ path: "/repo", to: COMMIT.oid },
		]);
	});

	it("names the commits it leaves behind in the same question", async () => {
		host.seedResponse("commits_left_behind", 1);

		await checkOutDetached("/repo", COMMIT);

		expect(host.dialog.questions).toEqual([
			`1 commit here is on no branch or tag, and checking out 'ccccccc' leaves it behind. To keep it, create a branch here first.\n\n${DETACHING}`,
		]);
	});
});

describe(createBranch, () => {
	it("asks before a branch at another commit leaves commits behind", async () => {
		host.seedResponse("commits_left_behind", 1);

		const outcome = await createBranch("/repo", {
			name: "fresh",
			fromOid: COMMIT.oid,
		});

		expect(outcome).toBe("declined");
		expect(host.count("create_branch")).toBe(0);
	});

	it("asks nothing for a branch where HEAD is, which keeps them", async () => {
		host.seedResponse("commits_left_behind", 1);

		await createBranch("/repo", { name: "fresh", fromOid: null });

		expect(host.dialog.questions).toEqual([]);
		expect(host.count("create_branch")).toBe(1);
	});

	it.each(["branch_exists", "invalid_branch_name"] as const)(
		"leaves a name refused as %s to the form that asked for it",
		async (code) => {
			host.refuses("create_branch", { code, message: "no such name" });

			const outcome = await createBranch("/repo", {
				name: "fresh",
				fromOid: null,
			});

			expect(outcome).toEqual({ field: "name", reason: "no such name" });
			expect(errorsShown()).toEqual([]);
		},
	);
});
