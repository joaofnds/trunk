import { beforeEach, describe, expect, it } from "vitest";
import {
	aDeletedBranch,
	aRedoEntry,
	emptyUndoHistory,
	TO_UNDO,
} from "../../__tests__/helpers/undo-history.js";
import {
	deletionToUndo,
	pendingRedo,
	pushRedo,
	recordDeletion,
	reofferDeletion,
	takeDeletion,
	takeRedo,
} from "./undo-redo.svelte.js";

beforeEach(() => {
	for (const repoPath of ["/repo", "/a", "/b", "/other"]) {
		emptyUndoHistory(repoPath);
	}
});

describe("deletions", () => {
	it("hands back the latest deletion first", () => {
		recordDeletion("/repo", aDeletedBranch("first"));
		recordDeletion("/repo", aDeletedBranch("second"));

		expect(takeDeletion("/repo")).toEqual(aDeletedBranch("second"));
		expect(takeDeletion("/repo")).toEqual(aDeletedBranch("first"));
	});

	it("keeps each repository's deletions to itself", () => {
		recordDeletion("/a", aDeletedBranch("topic"));

		expect(takeDeletion("/b")).toBeNull();
	});

	it("ends what Redo could take again once the user deletes a branch", () => {
		pushRedo("/repo", aRedoEntry("c2"));

		recordDeletion("/repo", aDeletedBranch("topic"));

		expect(pendingRedo("/repo")).toBeNull();
	});

	it("leaves another repository's redo alone", () => {
		pushRedo("/other", aRedoEntry("c2"));

		recordDeletion("/repo", aDeletedBranch("topic"));

		expect(pendingRedo("/other")).toEqual(aRedoEntry("c2"));
	});

	it("keeps the redo when a delete is offered to Undo again", () => {
		pushRedo("/repo", aRedoEntry("c2"));

		reofferDeletion("/repo", aDeletedBranch("topic"));

		expect(pendingRedo("/repo")).toEqual(aRedoEntry("c2"));
	});
});

describe(deletionToUndo, () => {
	it("puts back the latest delete while HEAD has not moved since it", () => {
		recordDeletion("/repo", aDeletedBranch("topic", "head"));

		const chosen = deletionToUndo("/repo", {
			headOid: "head",
			commitToUndo: TO_UNDO,
		});

		expect(chosen).toEqual(aDeletedBranch("topic", "head"));
	});

	it("leaves the delete for later once a commit Undo can take back has moved HEAD", () => {
		recordDeletion("/repo", aDeletedBranch("topic", "before-the-commit"));

		const chosen = deletionToUndo("/repo", {
			headOid: "the-commit",
			commitToUndo: TO_UNDO,
		});

		expect(chosen).toBeNull();
	});

	it("puts back the delete once what moved HEAD since cannot be undone", () => {
		recordDeletion("/repo", aDeletedBranch("topic", "before-the-pull"));

		const chosen = deletionToUndo("/repo", {
			headOid: "after-the-pull",
			commitToUndo: null,
		});

		expect(chosen).toEqual(aDeletedBranch("topic", "before-the-pull"));
	});

	it("puts back a delete made while HEAD had no commit while it still has none", () => {
		recordDeletion("/repo", aDeletedBranch("topic", null));

		const chosen = deletionToUndo("/repo", {
			headOid: null,
			commitToUndo: null,
		});

		expect(chosen).toEqual(aDeletedBranch("topic", null));
	});

	it("has nothing to put back in a repository with no delete", () => {
		recordDeletion("/a", aDeletedBranch("topic"));

		const chosen = deletionToUndo("/b", {
			headOid: "head",
			commitToUndo: null,
		});

		expect(chosen).toBeNull();
	});
});

describe("redo", () => {
	it("hands back the latest step first", () => {
		pushRedo("/repo", aRedoEntry("first"));
		pushRedo("/repo", aRedoEntry("second"));

		expect(takeRedo("/repo")).toEqual(aRedoEntry("second"));
		expect(pendingRedo("/repo")).toEqual(aRedoEntry("first"));
	});

	it("has nothing for a repository that never undid anything", () => {
		pushRedo("/a", aRedoEntry("c2"));

		expect(pendingRedo("/b")).toBeNull();
		expect(takeRedo("/b")).toBeNull();
	});
});
