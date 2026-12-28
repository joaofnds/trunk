import { beforeEach, describe, expect, it } from "vitest";
import { messagesShown } from "../../__tests__/helpers/shown-toasts.js";
import { toasts } from "../toast.svelte.js";
import { TrunkError } from "../trunk-error.js";
import {
	COMMIT,
	reportWriteFailure,
	STAGING,
	UnconfirmedWrites,
} from "./unconfirmed-writes.svelte.js";

describe(reportWriteFailure, () => {
	let unconfirmed: UnconfirmedWrites;

	beforeEach(() => {
		unconfirmed = new UnconfirmedWrites();
	});

	const ATLAS = "tailnet://delta/home/me/atlas";
	const ENDED = new TrunkError({
		code: "connection_ended",
		message: "The connection to delta ended before it answered.",
	});
	const LOST_COMMIT = {
		repoPath: ATLAS,
		write: COMMIT,
		rejection: ENDED,
		fallback: "Could not commit" as const,
	};
	const LOST_STAGE = {
		repoPath: ATLAS,
		write: STAGING,
		rejection: ENDED,
		fallback: "Could not stage the files" as const,
	};

	it("holds a write whose connection ended as unconfirmed in its repository, with no toast", () => {
		reportWriteFailure(unconfirmed, LOST_COMMIT);

		expect(unconfirmed.of(ATLAS)).toBe(COMMIT);
		expect(toasts.items).toEqual([]);
	});

	it("holds it for that repository alone", () => {
		reportWriteFailure(unconfirmed, LOST_COMMIT);

		expect(unconfirmed.of("tailnet://delta/home/me/beacon")).toBeNull();
	});

	it("keeps a commit's note when a later stage's connection ends too", () => {
		reportWriteFailure(unconfirmed, LOST_COMMIT);

		reportWriteFailure(unconfirmed, LOST_STAGE);

		expect(unconfirmed.of(ATLAS)).toBe(COMMIT);
	});

	it("names the commit over a stage's earlier note", () => {
		reportWriteFailure(unconfirmed, LOST_STAGE);

		reportWriteFailure(unconfirmed, LOST_COMMIT);

		expect(unconfirmed.of(ATLAS)).toBe(COMMIT);
	});

	it("lets it go once dismissed", () => {
		reportWriteFailure(unconfirmed, LOST_COMMIT);

		unconfirmed.dismiss(ATLAS);

		expect(unconfirmed.of(ATLAS)).toBeNull();
	});

	it("shows any other failure as a toast", () => {
		const refused = new TrunkError({
			code: "git_error",
			message: "nothing to commit",
		});

		reportWriteFailure(unconfirmed, { ...LOST_COMMIT, rejection: refused });

		expect(messagesShown()).toEqual(["Could not commit: nothing to commit"]);
		expect(unconfirmed.of(ATLAS)).toBeNull();
	});

	it("shows the toast where no connections are provided", () => {
		reportWriteFailure(undefined, LOST_COMMIT);

		expect(messagesShown()).toEqual([
			"The connection to delta ended before it answered.",
		]);
	});
});
