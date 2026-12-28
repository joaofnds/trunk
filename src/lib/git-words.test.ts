import { describe, expect, it } from "vitest";
import { isInGitsWords, reasonInGitsWords } from "./git-words.js";
import { TrunkError } from "./trunk-error.js";

describe(isInGitsWords, () => {
	it.each(["commit_error", "remote_error", "git_locked"] as const)(
		"holds for what git printed, passed on as %s",
		(code) => {
			expect(isInGitsWords(new TrunkError({ code, message: "raw" }))).toBe(
				true,
			);
		},
	);

	it("does not hold for a sentence of Trunk's own", () => {
		const own = new TrunkError({
			code: "branch_exists",
			message: "A branch named 'topic' already exists",
		});

		expect(isInGitsWords(own)).toBe(false);
	});
});

describe(reasonInGitsWords, () => {
	it("drops the word that marks a line as a failure", () => {
		expect(
			reasonInGitsWords(
				"error: your local changes would be overwritten by cherry-pick.\nfatal: cherry-pick failed",
			),
		).toBe(
			"your local changes would be overwritten by cherry-pick.\ncherry-pick failed",
		);
	});

	it("leaves out what git suggests typing", () => {
		expect(
			reasonInGitsWords(
				"hint: You have divergent branches and need to specify how to reconcile them.\nhint:\nhint:   git config pull.rebase false  # merge\nfatal: Need to specify how to reconcile divergent branches.",
			),
		).toBe("Need to specify how to reconcile divergent branches.");
	});

	describe("when git ends on having pushed nothing", () => {
		const PUSHED_NOTHING =
			"error: failed to push some refs to 'git@git.example:repo.git'";

		it("leaves that out beside what a hook said", () => {
			expect(
				reasonInGitsWords(`${PUSHED_NOTHING}\nlint failed: 2 problems`),
			).toBe("lint failed: 2 problems");
		});

		it("gives it where git said nothing else", () => {
			expect(reasonInGitsWords(PUSHED_NOTHING)).toBe(
				"failed to push some refs to 'git@git.example:repo.git'",
			);
		});
	});
});
