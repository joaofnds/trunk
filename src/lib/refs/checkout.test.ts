import { beforeEach, describe, expect, it } from "vitest";
import {
	aBranchRef,
	aRemoteBranchRef,
} from "../../__tests__/helpers/refs/shown-refs.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { errorsShown } from "../../__tests__/helpers/shown-toasts.js";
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
